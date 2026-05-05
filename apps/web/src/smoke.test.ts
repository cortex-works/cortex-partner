import { describe, expect, it } from "vitest";

describe("web dashboard test harness", () => {
  it("runs vitest in jsdom", () => {
    const el = document.createElement("div");
    el.textContent = "ok";
    expect(el.textContent).toBe("ok");
  });
});
