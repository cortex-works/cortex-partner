# Write Readiness Status

The current release keeps all repository write execution disabled.

## Current decision

- Final decision: stop at planning and visibility
- Repo mutation: disabled
- Execute Real: disabled
- MCP write tools: none
- Safe output mode: dry-run plan and status metadata only

## Why the boundary stays in place

The product still treats write execution as out of scope for normal use. Recovery, approval, signing, audit, and patch execution remain non-operational by design, so user workflows stay predictable and reversible.

## What users should do

1. Use the desktop app, browser dashboard, CLI, or MCP server for planning and read-only analysis.
2. Review dry-run output before making manual changes.
3. Keep provider setup and client configuration aligned with the guides below.

## Related guides

- [Install](install.md)
- [Configuration](configuration.md)
- [MCP Server Setup](mcp-server-setup.md)
- [Write Safety Boundary](write-tool-safety-model.md)
- [Alpha User Guide](alpha-user-guide.md)
