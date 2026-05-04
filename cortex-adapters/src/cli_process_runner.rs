use std::{
    collections::HashMap,
    env,
    io::{self, Read, Write},
    path::PathBuf,
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use cortex_core::types::{
    CliEngineCommandMode, CliEngineConfig, CliEngineProbe, CliEngineRequest, CliEngineResponse,
    CliEngineResponseStatus, CliEngineStdinMode, CliWorkingDirPolicy, cap_cli_output_preview,
};
use sha2::{Digest, Sha256};

use crate::traits::AdapterError;

const POLL_INTERVAL_MS: u64 = 10;
const BLOCKED_SHELL_EXECUTABLES: &[&str] =
    &["sh", "bash", "zsh", "fish", "cmd", "pwsh", "powershell"];

pub struct CliProcessRunner;

impl CliProcessRunner {
    pub fn probe(config: &CliEngineConfig) -> CliEngineProbe {
        let started = Instant::now();
        let mut warnings = Vec::new();

        if is_blocked_shell_executable(&config.executable) {
            return CliEngineProbe {
                engine_id: config.engine_id.clone(),
                available: false,
                version: None,
                path: None,
                safety_status: "blocked".to_string(),
                warnings,
                reason: Some("shell executable is not allowed".to_string()),
                latency_ms: started.elapsed().as_millis() as u64,
            };
        }

        match resolve_executable_path(&config.executable) {
            Some(path) => {
                let version_profile = config.profile_for_mode(CliEngineCommandMode::Version);
                let (version, reason, safety_status) = if let Some(profile) = version_profile {
                    let timeout = Duration::from_millis(
                        profile.timeout_ms.max(CliEngineConfig::MIN_TIMEOUT_MS),
                    );
                    match run_profile_capture_output(profile, timeout) {
                        Ok(profile_result) => {
                            if !profile_result.timed_out
                                && profile
                                    .expected_exit_codes
                                    .iter()
                                    .any(|code| Some(*code) == profile_result.exit_code)
                            {
                                match extract_version(
                                    &profile_result.stdout,
                                    &profile_result.stderr,
                                ) {
                                    Some(version) => (
                                        Some(version),
                                        None,
                                        if profile.safe_mode_required {
                                            "safe"
                                        } else {
                                            "warning"
                                        }
                                        .to_string(),
                                    ),
                                    None => {
                                        warnings.push(
                                            "version output format was not recognized".to_string(),
                                        );
                                        (
                                            None,
                                            Some("unknown version output".to_string()),
                                            "unknown_version".to_string(),
                                        )
                                    }
                                }
                            } else if profile_result.timed_out {
                                (
                                    None,
                                    Some("version probe timed out".to_string()),
                                    "timeout".to_string(),
                                )
                            } else {
                                (
                                    None,
                                    Some("version probe failed".to_string()),
                                    "warning".to_string(),
                                )
                            }
                        }
                        Err(err) => (
                            None,
                            Some(format!("version probe error: {err}")),
                            "warning".to_string(),
                        ),
                    }
                } else {
                    warnings.push("version command profile missing".to_string());
                    (
                        None,
                        Some("version profile unavailable".to_string()),
                        "warning".to_string(),
                    )
                };

                CliEngineProbe {
                    engine_id: config.engine_id.clone(),
                    available: true,
                    version,
                    path: Some(path),
                    safety_status,
                    warnings,
                    reason,
                    latency_ms: started.elapsed().as_millis() as u64,
                }
            }
            None => CliEngineProbe {
                engine_id: config.engine_id.clone(),
                available: false,
                version: None,
                path: None,
                safety_status: "unavailable".to_string(),
                warnings,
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
    let complete_profile = config.profile_for_mode(CliEngineCommandMode::Complete);
    let executable = complete_profile
        .map(|profile| profile.executable.as_str())
        .unwrap_or(config.executable.as_str());
    let args = complete_profile
        .map(|profile| profile.args.clone())
        .unwrap_or_else(|| config.args_template.clone());
    let supports_stdin = complete_profile
        .map(|profile| matches!(profile.stdin_mode, CliEngineStdinMode::Prompt))
        .unwrap_or(config.supports_stdin);

    if is_blocked_shell_executable(executable) {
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

    let mut command = Command::new(executable);
    command
        .args(&args)
        .stdin(if supports_stdin {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    apply_allowlisted_env(&mut command, &config.env_var_names);
    let working_dir_resolution = apply_working_dir_policy(&mut command, config, request)?;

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

    if supports_stdin && let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(request.prompt.as_bytes())
            .map_err(|err| AdapterError::ProviderError(format!("stdin write failed: {err}")))?;
    }

    let timeout_ms = request.timeout_ms.max(CliEngineConfig::MIN_TIMEOUT_MS);
    let timeout = Duration::from_millis(timeout_ms);
    let max_output_chars = request.max_output_chars.min(config.max_output_chars);

    let stdout_handle = child
        .stdout
        .take()
        .map(|stdout| spawn_stream_drain(stdout, max_output_chars));
    let stderr_handle = child
        .stderr
        .take()
        .map(|stderr| spawn_stream_drain(stderr, max_output_chars));

    let (status, timed_out) = wait_for_child(&mut child, timeout)
        .map_err(|err| AdapterError::ProviderError(format!("process wait failed: {err}")))?;

    let stdout_result = join_drain(stdout_handle)?;
    let stderr_result = join_drain(stderr_handle)?;

    let output_preview = cap_cli_output_preview(&stdout_result.preview, max_output_chars);
    let stderr_preview = cap_cli_output_preview(&stderr_result.preview, max_output_chars);
    let output_hash = stdout_result.full_output_hash;

    let response_status = if timed_out {
        CliEngineResponseStatus::Timeout
    } else if status.success() {
        CliEngineResponseStatus::Ok
    } else {
        CliEngineResponseStatus::Error
    };

    let mut metadata_json = HashMap::new();
    metadata_json.insert(
        "output_hash_kind".to_string(),
        serde_json::Value::String("full_stream_sha256".to_string()),
    );
    metadata_json.insert(
        "working_dir_source".to_string(),
        serde_json::Value::String(working_dir_resolution.source.to_string()),
    );
    metadata_json.insert(
        "working_dir".to_string(),
        serde_json::Value::String(working_dir_resolution.path),
    );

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
        metadata_json,
    })
}

struct StreamDrainResult {
    preview: String,
    full_output_hash: Option<String>,
}

struct WorkingDirResolution {
    source: &'static str,
    path: String,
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
) -> Result<WorkingDirResolution, AdapterError> {
    match config.working_dir_policy {
        CliWorkingDirPolicy::ProjectRootOnly => {
            let Some(root) = request.project_root.as_ref() else {
                return Err(AdapterError::ProviderError(
                    "project_root is required by working_dir_policy".to_string(),
                ));
            };
            let canonical = canonicalize_dir(root)?;
            command.current_dir(&canonical);
            Ok(WorkingDirResolution {
                source: "project_root",
                path: canonical.to_string_lossy().to_string(),
            })
        }
        CliWorkingDirPolicy::SafeCurrentDir => {
            if let Some(root) = request.project_root.as_ref() {
                let canonical = canonicalize_dir(root)?;
                command.current_dir(&canonical);
                return Ok(WorkingDirResolution {
                    source: "project_root",
                    path: canonical.to_string_lossy().to_string(),
                });
            }

            let cwd = env::current_dir().map_err(|err| {
                AdapterError::ProviderError(format!("failed to read current directory: {err}"))
            })?;
            command.current_dir(&cwd);
            Ok(WorkingDirResolution {
                source: "process_current_dir",
                path: cwd.to_string_lossy().to_string(),
            })
        }
    }
}

fn canonicalize_dir(path: &str) -> Result<PathBuf, AdapterError> {
    let canonical = std::fs::canonicalize(path).map_err(|err| {
        AdapterError::ProviderError(format!("invalid project_root '{path}': {err}"))
    })?;
    let metadata = std::fs::metadata(&canonical).map_err(|err| {
        AdapterError::ProviderError(format!("failed to inspect project_root '{path}': {err}"))
    })?;
    if !metadata.is_dir() {
        return Err(AdapterError::ProviderError(format!(
            "project_root must be a directory: {path}"
        )));
    }
    Ok(canonical)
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

fn spawn_stream_drain<R: Read + Send + 'static>(
    mut reader: R,
    preview_cap: usize,
) -> thread::JoinHandle<Result<StreamDrainResult, io::Error>> {
    thread::spawn(move || {
        let mut hasher = Sha256::new();
        let mut preview = String::new();
        let mut preview_chars = 0usize;
        let mut saw_output = false;
        let mut buffer = [0u8; 4096];

        loop {
            let read = reader.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            saw_output = true;
            hasher.update(&buffer[..read]);

            if preview_chars < preview_cap {
                let chunk = String::from_utf8_lossy(&buffer[..read]);
                for ch in chunk.chars() {
                    if preview_chars >= preview_cap {
                        break;
                    }
                    preview.push(ch);
                    preview_chars += 1;
                }
            }
        }

        let full_output_hash = if saw_output {
            Some(format!("{:x}", hasher.finalize()))
        } else {
            None
        };

        Ok(StreamDrainResult {
            preview,
            full_output_hash,
        })
    })
}

fn join_drain(
    handle: Option<thread::JoinHandle<Result<StreamDrainResult, io::Error>>>,
) -> Result<StreamDrainResult, AdapterError> {
    match handle {
        Some(handle) => handle
            .join()
            .map_err(|_| AdapterError::ProviderError("stream drain thread panicked".to_string()))?
            .map_err(|err| AdapterError::ProviderError(format!("stream read failed: {err}"))),
        None => Ok(StreamDrainResult {
            preview: String::new(),
            full_output_hash: None,
        }),
    }
}

struct ProfileRunResult {
    stdout: String,
    stderr: String,
    exit_code: Option<i32>,
    timed_out: bool,
}

fn run_profile_capture_output(
    profile: &cortex_core::types::CliEngineCommandProfile,
    timeout: Duration,
) -> Result<ProfileRunResult, AdapterError> {
    let mut command = Command::new(&profile.executable);
    command
        .args(&profile.args)
        .stdin(match profile.stdin_mode {
            CliEngineStdinMode::Disabled => Stdio::null(),
            CliEngineStdinMode::Prompt => Stdio::piped(),
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = command
        .spawn()
        .map_err(|err| AdapterError::ProviderError(format!("spawn failed: {err}")))?;

    let stdout_handle = child
        .stdout
        .take()
        .map(|stdout| spawn_stream_drain(stdout, 256));
    let stderr_handle = child
        .stderr
        .take()
        .map(|stderr| spawn_stream_drain(stderr, 256));
    let (status, timed_out) = wait_for_child(&mut child, timeout)
        .map_err(|err| AdapterError::ProviderError(format!("process wait failed: {err}")))?;
    let stdout_result = join_drain(stdout_handle)?;
    let stderr_result = join_drain(stderr_handle)?;

    Ok(ProfileRunResult {
        stdout: stdout_result.preview,
        stderr: stderr_result.preview,
        exit_code: status.code(),
        timed_out,
    })
}

fn extract_version(stdout: &str, stderr: &str) -> Option<String> {
    let merged = format!("{} {}", stdout, stderr);
    merged.split_whitespace().find_map(|token| {
        let cleaned =
            token.trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != '.' && ch != '-');
        if cleaned.chars().any(|ch| ch.is_ascii_digit()) && cleaned.contains('.') {
            Some(cleaned.to_string())
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        os::unix::fs::PermissionsExt,
        os::unix::fs::symlink,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    use super::*;
    use cortex_core::types::{
        CliEngineCommandMode, CliEngineCommandProfile, CliEngineKind, CliEngineOutputMode,
        CliEngineStdinMode, CliWorkingDirPolicy,
    };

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
            command_profiles: vec![],
            mutation_guard: true,
            allow_mutation: false,
            enabled: true,
            metadata_json: HashMap::new(),
        }
    }

    fn version_profile(
        executable: &str,
        args: Vec<String>,
        timeout_ms: u64,
    ) -> CliEngineCommandProfile {
        CliEngineCommandProfile {
            profile_id: "version".to_string(),
            engine_kind: CliEngineKind::Custom,
            mode: CliEngineCommandMode::Version,
            executable: executable.to_string(),
            args,
            stdin_mode: CliEngineStdinMode::Disabled,
            output_mode: CliEngineOutputMode::Text,
            safe_mode_required: true,
            expected_exit_codes: vec![0],
            timeout_ms,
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

    fn create_temp_dir(prefix: &str) -> PathBuf {
        let mut path = std::env::temp_dir();
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        path.push(format!("{prefix}-{ts}"));
        fs::create_dir_all(&path).unwrap();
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
    fn test_probe_parses_version_output() {
        let mut config = base_config("/bin/echo");
        config.command_profiles = vec![version_profile(
            "/bin/echo",
            vec!["gemini-cli 1.2.3".to_string()],
            2_000,
        )];
        let probe = CliProcessRunner::probe(&config);
        assert!(probe.available);
        assert_eq!(probe.version.as_deref(), Some("1.2.3"));
        assert_eq!(probe.safety_status, "safe");
    }

    #[test]
    fn test_probe_unknown_version_when_output_unexpected() {
        let mut config = base_config("/bin/echo");
        config.command_profiles = vec![version_profile(
            "/bin/echo",
            vec!["no-version-token".to_string()],
            2_000,
        )];
        let probe = CliProcessRunner::probe(&config);
        assert!(probe.available);
        assert_eq!(probe.version, None);
        assert_eq!(probe.safety_status, "unknown_version");
    }

    #[test]
    fn test_probe_timeout_is_reported_cleanly() {
        let mut config = base_config("/bin/sleep");
        config.command_profiles = vec![version_profile("/bin/sleep", vec!["2".to_string()], 50)];
        let probe = CliProcessRunner::probe(&config);
        assert!(probe.available);
        assert_eq!(probe.safety_status, "timeout");
        assert_eq!(probe.reason.as_deref(), Some("version probe timed out"));
    }

    #[test]
    fn test_run_fake_executable_returns_capped_output() {
        let mut config = base_config("/bin/echo");
        config.args_template = vec!["abcdefghijklmnopqrstuvwxyz".to_string()];
        config.supports_stdin = false;
        config.max_output_chars = 5;
        let mut request = base_request();
        request.max_output_chars = 5;

        let response = CliProcessRunner::run(&config, &request).unwrap();
        assert_eq!(response.status, CliEngineResponseStatus::Ok);
        assert_eq!(response.output_preview, "abcde");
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
        let mut config = base_config("/bin/sh");
        config.executable = "/usr/bin/perl".to_string();
        config.args_template = vec![
            "-e".to_string(),
            "print STDERR '0123456789'; exit 2;".to_string(),
        ];
        config.supports_stdin = false;
        config.max_output_chars = 4;
        let mut request = base_request();
        request.max_output_chars = 4;

        let response = CliProcessRunner::run(&config, &request).unwrap();
        assert_eq!(response.status, CliEngineResponseStatus::Error);
        assert_eq!(response.stderr_preview, "0123");
    }

    #[test]
    fn test_large_stdout_does_not_deadlock_and_is_capped() {
        let script = create_temp_script(
            "#!/bin/sh\ni=0\nwhile [ $i -lt 20000 ]; do printf 'x'; i=$((i+1)); done\n",
        );
        let mut config = base_config(script.to_str().unwrap());
        config.max_output_chars = 64;
        let mut request = base_request();
        request.max_output_chars = 64;
        request.timeout_ms = 2_000;

        let response = CliProcessRunner::run(&config, &request).unwrap();
        assert_eq!(response.status, CliEngineResponseStatus::Ok);
        assert_eq!(response.output_preview.len(), 64);
        assert!(response.output_hash.is_some());
        let _ = fs::remove_file(script);
    }

    #[test]
    fn test_large_stderr_does_not_deadlock_and_is_capped() {
        let script = create_temp_script(
            "#!/bin/sh\ni=0\nwhile [ $i -lt 20000 ]; do printf 'e' 1>&2; i=$((i+1)); done\n",
        );
        let mut config = base_config(script.to_str().unwrap());
        config.max_output_chars = 32;
        let mut request = base_request();
        request.max_output_chars = 32;
        request.timeout_ms = 2_000;

        let response = CliProcessRunner::run(&config, &request).unwrap();
        assert_eq!(response.status, CliEngineResponseStatus::Ok);
        assert!(!response.stderr_preview.is_empty());
        assert!(response.stderr_preview.len() <= 32);
        assert!(response.stderr_preview.chars().all(|ch| ch == 'e'));
        let _ = fs::remove_file(script);
    }

    #[test]
    fn test_output_hash_uses_full_stream_not_capped_preview() {
        let mut config = base_config("/bin/cat");
        config.supports_stdin = true;
        config.max_output_chars = 5;

        let mut request_a = base_request();
        request_a.prompt = "abcde11111".to_string();
        request_a.max_output_chars = 5;

        let mut request_b = base_request();
        request_b.prompt = "abcde22222".to_string();
        request_b.max_output_chars = 5;

        let response_a = CliProcessRunner::run(&config, &request_a).unwrap();
        let response_b = CliProcessRunner::run(&config, &request_b).unwrap();

        assert_eq!(response_a.output_preview, "abcde");
        assert_eq!(response_b.output_preview, "abcde");
        assert_ne!(response_a.output_hash, response_b.output_hash);
    }

    #[test]
    fn test_project_root_only_without_root_errors() {
        let mut config = base_config("/bin/echo");
        config.working_dir_policy = CliWorkingDirPolicy::ProjectRootOnly;
        let request = base_request();

        let err = CliProcessRunner::run(&config, &request).unwrap_err();
        assert!(format!("{err}").contains("project_root is required"));
    }

    #[test]
    fn test_project_root_file_path_errors() {
        let mut config = base_config("/bin/echo");
        config.working_dir_policy = CliWorkingDirPolicy::ProjectRootOnly;

        let mut file_path = std::env::temp_dir();
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        file_path.push(format!("cortex-root-file-{ts}"));
        fs::write(&file_path, "not a directory").unwrap();

        let mut request = base_request();
        request.project_root = Some(file_path.to_string_lossy().to_string());

        let err = CliProcessRunner::run(&config, &request).unwrap_err();
        assert!(format!("{err}").contains("must be a directory"));
        let _ = fs::remove_file(file_path);
    }

    #[test]
    fn test_project_root_non_existent_errors() {
        let mut config = base_config("/bin/echo");
        config.working_dir_policy = CliWorkingDirPolicy::ProjectRootOnly;

        let mut request = base_request();
        request.project_root = Some("/definitely/not/a/real/path".to_string());

        let err = CliProcessRunner::run(&config, &request).unwrap_err();
        assert!(format!("{err}").contains("invalid project_root"));
    }

    #[test]
    fn test_project_root_valid_temp_dir_allowed() {
        let mut config = base_config("/bin/pwd");
        config.supports_stdin = false;
        config.working_dir_policy = CliWorkingDirPolicy::ProjectRootOnly;
        config.max_output_chars = 512;

        let dir = create_temp_dir("cortex-project-root");
        let mut request = base_request();
        request.project_root = Some(dir.to_string_lossy().to_string());
        request.max_output_chars = 512;

        let response = CliProcessRunner::run(&config, &request).unwrap();
        assert_eq!(response.status, CliEngineResponseStatus::Ok);
        assert!(
            response
                .output_preview
                .contains(&dir.to_string_lossy().to_string())
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn test_project_root_symlink_is_canonicalized() {
        let mut config = base_config("/bin/pwd");
        config.supports_stdin = false;
        config.working_dir_policy = CliWorkingDirPolicy::SafeCurrentDir;
        config.max_output_chars = 512;

        let dir = create_temp_dir("cortex-project-root-link");
        let target = dir.join("target");
        fs::create_dir_all(&target).unwrap();
        let link = dir.join("link");
        symlink(&target, &link).unwrap();

        let mut request = base_request();
        request.project_root = Some(link.to_string_lossy().to_string());
        request.max_output_chars = 512;

        let response = CliProcessRunner::run(&config, &request).unwrap();
        assert_eq!(response.status, CliEngineResponseStatus::Ok);
        assert!(
            response
                .output_preview
                .contains(&target.to_string_lossy().to_string())
        );
        assert_eq!(
            response
                .metadata_json
                .get("working_dir_source")
                .and_then(serde_json::Value::as_str),
            Some("project_root")
        );
        let _ = fs::remove_file(link);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn test_safe_current_dir_without_root_marks_metadata() {
        let mut config = base_config("/bin/echo");
        config.supports_stdin = false;
        let request = base_request();

        let response = CliProcessRunner::run(&config, &request).unwrap();
        assert_eq!(
            response
                .metadata_json
                .get("working_dir_source")
                .and_then(serde_json::Value::as_str),
            Some("process_current_dir")
        );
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
