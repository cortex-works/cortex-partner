# Write Safety Boundary

cortex-partner does not allow live repository writes in the current product build.

## What this means in practice

- CLI and MCP write-related surfaces return planning or status metadata only.
- Dry-run write planning can describe a proposed change, but it does not edit files.
- Repo-root execution, patch application, recovery restore, approval signing, and production audit writes all stay disabled.
- Real provider use is still gated by environment variables, but provider access does not override the no-write boundary.

## What you can use today

- Read-only partner workflows
- Desktop and browser dashboard visibility
- MCP metadata and planning responses
- Provider configuration and health checks
- Safe local alpha commands

## What to use instead of live writes

1. Generate a dry-run plan.
2. Review the plan output in the dashboard, CLI, or MCP client.
3. Apply approved changes manually in your own editor or workflow.

## Related guides

- [Install](install.md)
- [Configuration](configuration.md)
- [MCP Server Setup](mcp-server-setup.md)
- [Write Readiness Status](write-readiness-decision-packet.md)
- [Troubleshooting](troubleshooting.md)
