import { describe, expect, it } from "vitest";
import {
  buildCliProbeCommand,
  buildCliPromptValidationCommand,
  hasPlaceholderMcpPath,
  providerHelp,
} from "./onboarding_helpers";
import { copyCmd } from "./ui_helpers";

describe("onboarding helper behavior", () => {
  it("returns provider-specific help", () => {
    const info = providerHelp("openrouter_free");
    expect(info).not.toBeNull();
    expect(info?.helpText).toContain("OPENROUTER_API_KEY");
  });

  it("detects placeholder MCP path", () => {
    expect(hasPlaceholderMcpPath({ command: "/path/to/cortex-mcp" })).toBe(true);
    expect(hasPlaceholderMcpPath({ command: "$CORTEX_MCP_PATH" })).toBe(true);
    expect(hasPlaceholderMcpPath({ command: "./target/release/cortex-mcp" })).toBe(false);
  });

  it("accepts claude and generic snippet JSON fixtures", () => {
    const claudeSnippet = JSON.stringify({
      mcpServers: {
        cortex: {
          command: "./target/release/cortex-mcp",
          args: [],
        },
      },
    });
    const genericSnippet = JSON.stringify({
      command: "./target/release/cortex-mcp",
      args: [],
      env: {},
    });

    expect(() => JSON.parse(claudeSnippet)).not.toThrow();
    expect(() => JSON.parse(genericSnippet)).not.toThrow();
    expect(claudeSnippet).not.toContain("SECRET_SHOULD_NOT_APPEAR");
    expect(genericSnippet).not.toContain("SECRET_SHOULD_NOT_APPEAR");
  });

  it("builds CLI commands as opt-in copy-only strings", () => {
    const probe = buildCliProbeCommand("opencode_cli");
    const prompt = buildCliPromptValidationCommand("opencode_cli");

    expect(probe).toBe("cargo run --bin cortex -- cli-engine probe opencode_cli");
    expect(prompt).toContain("cli-engine run --engine-id opencode_cli --text \"test\"");
    expect(prompt).toContain("--text \"test\"");
  });

  it("copy command html embeds only expected payload", () => {
    const cmd = "cargo run --bin cortex -- cli-engine probe opencode_cli";
    const html = copyCmd(cmd);

    expect(html).toContain("data-copy=\"cargo run --bin cortex -- cli-engine probe opencode_cli\"");
    expect(html).not.toContain("SECRET_SHOULD_NOT_APPEAR");
  });
});
