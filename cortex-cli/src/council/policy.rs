pub(crate) fn validate_council_assignment_job_packet(
    packet: &serde_json::Value,
) -> anyhow::Result<()> {
    let object = packet
        .as_object()
        .ok_or_else(|| anyhow::anyhow!("council assignment packet must be a JSON object"))?;

    let return_mode = object
        .get("return_mode")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    if return_mode != "compact_json" {
        anyhow::bail!("council assignment packet requires return_mode=compact_json");
    }

    let forbidden_actions = object
        .get("forbidden_actions")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| {
            anyhow::anyhow!("council assignment packet requires forbidden_actions array")
        })?;
    let mut has_shell = false;
    let mut has_write = false;
    let mut has_delete = false;
    for entry in forbidden_actions {
        if let Some(action) = entry.as_str() {
            has_shell |= action == "shell";
            has_write |= action == "write_files";
            has_delete |= action == "delete_files";
        }
    }
    if !(has_shell && has_write && has_delete) {
        anyhow::bail!("council assignment packet must forbid shell, write_files, and delete_files");
    }

    let allowed_tools_value = object
        .get("allowed_tools")
        .ok_or_else(|| anyhow::anyhow!("council assignment packet requires allowed_tools array"))?;
    let allowed_tools = allowed_tools_value
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("allowed_tools must be an array"))?;
    let known_tool_ids = [
        "project.list_files",
        "project.read_file_excerpt",
        "project.search_text",
        "git.diff_summary",
        "log.extract_errors",
    ];
    for tool in allowed_tools {
        let Some(tool_id) = tool.as_str() else {
            anyhow::bail!("allowed_tools entries must be string tool ids");
        };
        if !known_tool_ids.contains(&tool_id) {
            anyhow::bail!(
                "tool id '{}' is not an allowed local read-only tool",
                tool_id
            );
        }
    }

    let tool_policy = object
        .get("tool_policy")
        .and_then(serde_json::Value::as_object)
        .ok_or_else(|| anyhow::anyhow!("council assignment packet requires tool_policy object"))?;
    let max_tool_calls = tool_policy
        .get("max_tool_calls")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| anyhow::anyhow!("tool_policy.max_tool_calls must be an integer"))?;
    if max_tool_calls == 0 && !allowed_tools.is_empty() {
        anyhow::bail!("max_tool_calls=0 requires allowed_tools to be empty");
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::validate_council_assignment_job_packet;

    #[test]
    fn rejects_non_compact_return_mode() {
        let packet = serde_json::json!({
            "return_mode": "text",
            "forbidden_actions": ["shell", "write_files", "delete_files"]
        });
        assert!(validate_council_assignment_job_packet(&packet).is_err());
    }

    #[test]
    fn rejects_non_readonly_allowed_tool() {
        let packet = serde_json::json!({
            "return_mode": "compact_json",
            "forbidden_actions": ["shell", "write_files", "delete_files"],
            "allowed_tools": ["worker.answer_simple"],
            "tool_policy": {"max_tool_calls": 1}
        });
        assert!(validate_council_assignment_job_packet(&packet).is_err());
    }

    #[test]
    fn accepts_strict_packet() {
        let packet = serde_json::json!({
            "return_mode": "compact_json",
            "forbidden_actions": ["shell", "write_files", "delete_files"],
            "allowed_tools": ["project.read_file_excerpt"],
            "tool_policy": {"max_tool_calls": 1}
        });
        assert!(validate_council_assignment_job_packet(&packet).is_ok());
    }

    #[test]
    fn rejects_allowed_tools_when_max_tool_calls_zero() {
        let packet = serde_json::json!({
            "return_mode": "compact_json",
            "forbidden_actions": ["shell", "write_files", "delete_files"],
            "allowed_tools": ["project.read_file_excerpt"],
            "tool_policy": {"max_tool_calls": 0}
        });
        assert!(validate_council_assignment_job_packet(&packet).is_err());
    }
}
