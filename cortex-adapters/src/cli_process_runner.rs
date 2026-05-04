use std::{
    collections::HashMap,
    env,
    io::{Read, Write},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use cortex_core::{
    types::{
        CliEngineConfig, CliEngineProbe, CliEngineRequest, CliEngineResponse,
        CliEngineResponseStatus, CliWorkingDirPolicy, cap_cli_output_preview,
    },
    valve::hash_input,
};

use crate::traits::AdapterError;

const POLL_INTERVAL_MS: u64 = 10;
const BLOCKED_SHELL_EXECUTABLES: &[&str] =
    &["sh", "bash", "zsh", "fish", "cmd", "pwsh", "powershell"];

pub struct CliProcessRunner;

impl CliProcessRunner {
    pub fn probe(config: &CliEngineConfig) -> CliEngineProbe {
        let started = Instant::now();

        if is_blocked_shell_executable(&config.executable) {
            return CliEngineProbe {
                engine_id: config.engine_id.clone(),
                available: false,
                version: None,
                path: None,
                reason: Some("shell executable is not allowed".to_string()),
                latency_ms: started.elapsed().as_millis() as u64,
            };
        }

        match resolve_executable_path(&config.executable) {
            Some(path) => CliEngineProbe {
                engine_id: config.engine_id.clone(),
                available: true,
                version: None,
                path: Some(path),
                reason: None,
                latency_ms: started.elapsed().as_millis() as u64,
            },
            None => CliEngineProbe {
                engine_id: config.engine_id.clone(),
                available: false,
                version: None,
                path: None,
                reason: Some("executable not found".to_string()),
                latency_ms: started.elapsed().as_millis() as u64,
            },
        }
    }

    pub fn run(
        config: &CliEngineConfig,
        request: &CliEngineRequest,
    ) -> Result<CliEngineResponse, AdapterError> {
        run_cli_engine_process(config, request)
    }
}

pub fn run_cli_engine_process(
    config: &CliEngineConfig,
    request: &CliEngineRequest,
) -> Result<CliEngineResponse, AdapterError> {
    let start = Instant::now();

    if is_blocked_shell_executable(&config.executable) {
        return Ok(CliEngineResponse {
            request_id: request.request_id.clone(),
            engine_id: config.engine_id.clone(),
            status: CliEngineResponseStatus::Error,
            output_hash: None,
            output_preview: String::new(),
            output_text: None,
            stderr_preview: "shell executable is not allowed".to_string(),
            latency_ms: start.elapsed().as_millis() as u64,
            exit_code: None,
            metadata_json: HashMap::new(),
        });
    }

    let mut command = Command::new(&config.executable);
    command
        .args(&config.args_template)
        .stdin(if config.supports_stdin {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    apply_allowlisted_env(&mut command, &config.env_var_names);
    apply_working_dir_policy(&mut command, config, request)?;

    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(err) => {
            return Ok(CliEngineResponse {
                request_id: request.request_id.clone(),
                engine_id: config.engine_id.clone(),
                status: CliEngineResponseStatus::Unavailable,
                output_hash: None,
                output_preview: String::new(),
                output_text: None,
                stderr_preview: format!("spawn failed: {err}"),
                latency_ms: start.elapsed().as_millis() as u64,
                exit_code: None,
                metadata_json: HashMap::new(),
            });
        }
    };

    if config.supports_stdin
        && let Some(mut stdin) = child.stdin.take()
    {
        stdin
            .write_all(request.prompt.as_bytes())
            .map_err(|err| AdapterError::ProviderError(format!("stdin write failed: {err}")))?;
    }

    let timeout_ms = request.timeout_ms.max(CliEngineConfig::MIN_TIMEOUT_MS);
    let timeout = Duration::from_millis(timeout_ms);
    let (status, timed_out) = wait_for_child(&mut child, timeout)
        .map_err(|err| AdapterError::ProviderError(format!("process wait failed: {err}")))?;
    let (stdout_raw, stderr_raw) = read_piped_output(&mut child);

    let max_output_chars = request.max_output_chars.min(config.max_output_chars);
    let stdout_text = String::from_utf8_lossy(&stdout_raw).to_string();
    let stderr_text = String::from_utf8_lossy(&stderr_raw).to_string();

    let output_preview = cap_cli_output_preview(&stdout_text, max_output_chars);
    let stderr_preview = cap_cli_output_preview(&stderr_text, max_output_chars);
    let output_hash = if output_preview.is_empty() {
        None
    } else {
        Some(hash_input(&output_preview))
    };

    let response_status = if timed_out {
        CliEngineResponseStatus::Timeout
    } else if status.success() {
        CliEngineResponseStatus::Ok
    } else {
        CliEngineResponseStatus::Error
    };

    Ok(CliEngineResponse {
        request_id: request.request_id.clone(),
        engine_id: config.engine_id.clone(),
        status: response_status,
        output_hash,
        output_preview: output_preview.clone(),
        output_text: Some(output_preview),
        stderr_preview,
        latency_ms: start.elapsed().as_millis() as u64,
        exit_code: status.code(),
        metadata_json: HashMap::new(),
    })
}

fn apply_allowlisted_env(command: &mut Command, allowlist: &[String]) {
    command.env_clear();
    for var_name in allowlist {
        if let Ok(value) = env::var(var_name) {
            command.env(var_name, value);
        }
    }
}

fn apply_working_dir_policy(
    command: &mut Command,
    config: &CliEngineConfig,
    request: &CliEngineRequest,
) -> Result<(), AdapterError> {
    match config.working_dir_policy {
        CliWorkingDirPolicy::ProjectRootOnly => {
            let Some(root) = request.project_root.as_ref() else {
                return Err(AdapterError::ProviderError(
                    "project_root is required by working_dir_policy".to_string(),
                ));
            };
            command.current_dir(root);
        }
        CliWorkingDirPolicy::SafeCurrentDir => {
            if let Some(root) = request.project_root.as_ref() {
                command.current_dir(root);
            }
        }
    }
    Ok(())
}

fn is_blocked_shell_executable(executable: &str) -> bool {
    let lowered = executable
        .rsplit('/')
        .next()
        .unwrap_or(executable)
        .to_ascii_lowercase();
    BLOCKED_SHELL_EXECUTABLES
        .iter()
        .any(|blocked| lowered == *blocked)
}

fn resolve_executable_path(executable: &str) -> Option<String> {
    let executable_path = std::path::Path::new(executable);
    if executable_path.components().count() > 1 {
        return executable_path.exists().then(|| executable.to_string());
    }

    let path_value = env::var("PATH").ok()?;
    for path in env::split_paths(&path_value) {
        let candidate = path.join(executable);
        if candidate.exists() {
            return Some(candidate.to_string_lossy().to_string());
        }
    }
    None
}

fn wait_for_child(
    child: &mut Child,
    timeout: Duration,
) -> Result<(std::process::ExitStatus, bool), std::io::Error> {
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok((status, false));
        }
        if started.elapsed() >= timeout {
            let _ = child.kill();
            let status = child.wait()?;
            return Ok((status, true));
        }
        thread::sleep(Duration::from_millis(POLL_INTERVAL_MS));
    }
}

fn read_piped_output(child: &mut Child) -> (Vec<u8>, Vec<u8>) {
    let mut stdout_raw = Vec::new();
    let mut stderr_raw = Vec::new();

    if let Some(mut stdout) = child.stdout.take() {
        let _ = stdout.read_to_end(&mut stdout_raw);
    }
    if let Some(mut stderr) = child.stderr.take() {
        let _ = stderr.read_to_end(&mut stderr_raw);
    }

    (stdout_raw, stderr_raw)
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        os::unix::fs::PermissionsExt,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    use super::*;
    use cortex_core::types::{CliEngineKind, CliWorkingDirPolicy};

    fn base_config(executable: &str) -> CliEngineConfig {
        CliEngineConfig {
            engine_id: "test_cli".to_string(),
            kind: CliEngineKind::Custom,
            display_name: "Test CLI".to_string(),
            executable: executable.to_string(),
            args_template: vec![],
            env_var_names: vec!["PATH".to_string(), "CORTEX_TEST_ALLOWED".to_string()],
            working_dir_policy: CliWorkingDirPolicy::SafeCurrentDir,
            timeout_ms: 5_000,
            max_input_chars: 2_000,
            max_output_chars: 100,
            supports_stdin: false,
            supports_json_output: false,
            enabled: true,
            metadata_json: HashMap::new(),
        }
    }

    fn base_request() -> CliEngineRequest {
        CliEngineRequest {
            request_id: "req-1".to_string(),
            engine_id: "test_cli".to_string(),
            prompt: "hello".to_string(),
            project_root: None,
            context_files: vec![],
            max_output_chars: 40,
            timeout_ms: 1_000,
        }
    }

    fn create_temp_script(contents: &str) -> PathBuf {
        let mut path = std::env::temp_dir();
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        path.push(format!("cortex-process-runner-{ts}.sh"));
        fs::write(&path, contents).unwrap();
        let mut perms = fs::metadata(&path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&path, perms).unwrap();
        path
    }

    #[test]
    fn test_shell_executable_is_blocked() {
        let config = base_config("sh");
        let request = base_request();
        let response = CliProcessRunner::run(&config, &request).unwrap();
        assert_eq!(response.status, CliEngineResponseStatus::Error);
        assert!(response.stderr_preview.contains("not allowed"));
    }

    #[test]
    fn test_allowlisted_env_passes_only_selected_values() {
        let mut command = Command::new("env");
        apply_allowlisted_env(&mut command, &["PATH".to_string()]);
        let output = command.output().unwrap();
        let text = String::from_utf8_lossy(&output.stdout);

        assert!(text.contains("PATH="));
        assert!(!text.contains("HOME="));
    }

    #[test]
    fn test_missing_binary_returns_unavailable() {
        let config = base_config("definitely-not-installed-cli");
        let request = base_request();
        let response = CliProcessRunner::run(&config, &request).unwrap();
        assert_eq!(response.status, CliEngineResponseStatus::Unavailable);
        assert!(response.stderr_preview.contains("spawn failed"));
    }

    #[test]
    fn test_probe_missing_executable_returns_unavailable() {
        let config = base_config("definitely-not-installed-cli");
        let probe = CliProcessRunner::probe(&config);
        assert!(!probe.available);
        assert_eq!(probe.reason.as_deref(), Some("executable not found"));
    }

    #[test]
    fn test_run_fake_executable_returns_capped_output() {
        let script = create_temp_script("#!/bin/sh\nprintf 'abcdefghijklmnopqrstuvwxyz'\n");
        let mut config = base_config(script.to_str().unwrap());
        config.max_output_chars = 5;
        let mut request = base_request();
        request.max_output_chars = 5;

        let response = CliProcessRunner::run(&config, &request).unwrap();
        assert_eq!(response.status, CliEngineResponseStatus::Ok);
        assert_eq!(response.output_preview, "abcde");
        let _ = fs::remove_file(script);
    }

    #[test]
    fn test_timeout_kills_process() {
        let script = create_temp_script("#!/bin/sh\nsleep 2\necho never\n");
        let config = base_config(script.to_str().unwrap());
        let mut request = base_request();
        request.timeout_ms = 50;

        let response = CliProcessRunner::run(&config, &request).unwrap();
        assert_eq!(response.status, CliEngineResponseStatus::Timeout);
        let _ = fs::remove_file(script);
    }

    #[test]
    fn test_stderr_is_capped() {
        let script = create_temp_script("#!/bin/sh\nprintf '0123456789' 1>&2\nexit 2\n");
        let mut config = base_config(script.to_str().unwrap());
        config.max_output_chars = 4;
        let mut request = base_request();
        request.max_output_chars = 4;

        let response = CliProcessRunner::run(&config, &request).unwrap();
        assert_eq!(response.status, CliEngineResponseStatus::Error);
        assert_eq!(response.stderr_preview, "0123");
        let _ = fs::remove_file(script);
    }

    #[test]
    fn test_no_shell_metacharacter_expansion() {
        let mut config = base_config("/bin/echo");
        config.args_template = vec!["$HOME;echo hacked".to_string()];
        let request = base_request();

        let response = CliProcessRunner::run(&config, &request).unwrap();
        assert_eq!(response.status, CliEngineResponseStatus::Ok);
        assert!(response.output_preview.contains("$HOME;echo hacked"));
    }
}
