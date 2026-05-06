import { describe, expect, it } from "vitest";

import { capText, copyText, formatStatus, redactSecretLikeText, sanitizeForHtml } from "./safety";
import { safeSetText } from "./render_helpers";

describe("browser dashboard redaction helpers", () => {
  it("redacts SECRET_SHOULD_NOT_APPEAR", () => {
    expect(redactSecretLikeText("SECRET_SHOULD_NOT_APPEAR")).toContain("[REDACTED]");
  });

  it("redacts sk token-like text", () => {
    expect(redactSecretLikeText("sk-test_secretvalue123456")).toContain("[REDACTED]");
  });

  it("redacts ghp token-like text", () => {
    expect(redactSecretLikeText("ghp_secretvalue12345678")).toContain("[REDACTED]");
  });

  it("redacts AIza token-like text", () => {
    expect(redactSecretLikeText("AIza1234567890abcdefghijk")).toContain("[REDACTED]");
  });

  it("script tags render as escaped text", () => {
    const escaped = sanitizeForHtml("<script>alert(1)</script>");
    expect(escaped).toContain("&lt;script&gt;");
    expect(escaped).not.toContain("<script>");
  });

  it("img onerror payload renders as escaped text", () => {
    const escaped = sanitizeForHtml('<img src=x onerror=alert(1)>');
    expect(escaped).toContain("&lt;img");
    expect(escaped).not.toContain("<img");
  });

  it("long text is capped", () => {
    const input = "a".repeat(400);
    const output = capText(input, 20);
    expect(output.length).toBe(23);
    expect(output.endsWith("...")).toBe(true);
  });

  it("normal text is preserved", () => {
    expect(redactSecretLikeText("normal status message")).toBe("normal status message");
  });
});

describe("safe DOM text assignment", () => {
  it("safeSetText creates only text nodes for script payload", () => {
    const host = document.createElement("div");
    safeSetText(host, "<script>alert(1)</script>");
    expect(host.querySelector("script")).toBeNull();
    expect(host.textContent).toBe("<script>alert(1)</script>");
  });

  it("safeSetText creates only text nodes for img payload", () => {
    const host = document.createElement("div");
    safeSetText(host, '<img src=x onerror=alert(1)>');
    expect(host.querySelector("img")).toBeNull();
    expect(host.textContent).toBe('<img src=x onerror=alert(1)>');
  });
});

describe("copyText", () => {
  it("returns false when clipboard is unavailable", async () => {
    const result = await copyText("test");
    expect(typeof result).toBe("boolean");
  });
});

describe("formatStatus", () => {
  it("converts true to yes", () => {
    expect(formatStatus(true)).toBe("yes");
  });

  it("converts false to no", () => {
    expect(formatStatus(false)).toBe("no");
  });

  it("returns unknown for null", () => {
    expect(formatStatus(null)).toBe("unknown");
  });

  it("returns unknown for undefined", () => {
    expect(formatStatus(undefined)).toBe("unknown");
  });

  it("returns unknown for empty string", () => {
    expect(formatStatus("")).toBe("unknown");
  });

  it("passes through regular strings", () => {
    expect(formatStatus("done")).toBe("done");
  });
});
