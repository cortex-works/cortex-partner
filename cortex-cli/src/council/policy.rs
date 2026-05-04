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

    if let Some(tools) = object.get("allowed_tools") {
        let Some(array) = tools.as_array() else {
            anyhow::bail!("allowed_tools must be an array when present");
        };
        for tool in array {
            let Some(tool_id) = tool.as_str() else {
                anyhow::bail!("allowed_tools entries must be string tool ids");
            };
            if !tool_id.starts_with("local.readonly.") {
                anyhow::bail!("tool id '{}' is not read-only local namespace", tool_id);
            }
        }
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
            "allowed_tools": ["worker.answer_simple"]
        });
        assert!(validate_council_assignment_job_packet(&packet).is_err());
    }

    #[test]
    fn accepts_strict_packet() {
        let packet = serde_json::json!({
            "return_mode": "compact_json",
            "forbidden_actions": ["shell", "write_files", "delete_files"],
            "allowed_tools": ["local.readonly.fs.read", "local.readonly.git.diff"]
        });
        assert!(validate_council_assignment_job_packet(&packet).is_ok());
    }
}
