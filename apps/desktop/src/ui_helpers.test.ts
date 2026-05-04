import { describe, expect, it } from "vitest";
import {
  SECRET_LITERAL,
  envVarHint,
  escapeHtml,
  jsonPreview,
  sanitizeDisplayText,
  sanitizeSnippetRaw,
} from "./ui_helpers";

describe("ui helper safety", () => {
  it("escapeHtml escapes script payloads", () => {
    const input = "<script>alert(1)</script>";
    const escaped = escapeHtml(input);
    expect(escaped).toContain("&lt;script&gt;alert(1)&lt;/script&gt;");
    expect(escaped).not.toContain("<script>");
  });

  it("sanitizeDisplayText redacts literal and token-like secrets", () => {
    const payload = [
      SECRET_LITERAL,
      "sk-test_secret_should_not_render",
      "ghp_secret_should_not_render",
    ].join(" ");
    const redacted = sanitizeDisplayText(payload, 500);

    expect(redacted).not.toContain(SECRET_LITERAL);
    expect(redacted).not.toContain("sk-test_secret_should_not_render");
    expect(redacted).not.toContain("ghp_secret_should_not_render");
    expect(redacted).toContain("[REDACTED");
  });

  it("jsonPreview escapes unsafe html payloads", () => {
    const payload = { danger: "<img src=x onerror=alert(1)>" };
    const html = jsonPreview(payload);
    expect(html).toContain("&lt;img src=x onerror=alert(1)&gt;");
    expect(html).not.toContain("<img src=x onerror=alert(1)>");
  });

  it("env var hint always uses placeholder only", () => {
    const html = envVarHint("OPENROUTER_API_KEY", "Set key in shell");
    expect(html).toContain("export OPENROUTER_API_KEY=your_key_here");
    expect(html).not.toContain("sk-test_secret_should_not_render");
  });

  it("snippet sanitization removes secret literal and token values", () => {
    const raw = JSON.stringify({
      token: SECRET_LITERAL,
      api_key: "sk-test_secret_should_not_render",
      gh: "ghp_secret_should_not_render",
    });
    const sanitized = sanitizeSnippetRaw(raw);
    expect(sanitized).not.toContain(SECRET_LITERAL);
    expect(sanitized).not.toContain("sk-test_secret_should_not_render");
    expect(sanitized).not.toContain("ghp_secret_should_not_render");
  });
});
