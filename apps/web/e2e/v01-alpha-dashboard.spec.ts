import { expect, test } from "@playwright/test";

test.describe("v0.1 Local Alpha Dashboard", () => {
  test("TC1: dashboard loads with v0.1 title", async ({ page }) => {
    await page.goto("/");
    await expect(page.locator("h1")).toContainText("Local Alpha");
  });

  test("TC2: local-first wording visible", async ({ page }) => {
    await page.goto("/");
    await expect(page.locator("body")).toContainText("local-first", {
      ignoreCase: true,
    });
  });

  test("TC3: Run Safe Demo button visible", async ({ page }) => {
    await page.goto("/");
    const btn = page.getByRole("button", { name: /Run Safe Demo/i });
    await expect(btn.first()).toBeVisible();
  });

  test("TC4: Provider section renders", async ({ page }) => {
    await page.goto("/");
    await expect(page.locator("#providers")).toBeVisible();
  });

  test("TC9: no API key values in DOM", async ({ page }) => {
    await page.goto("/");
    await expect(page.locator("#providers")).not.toContainText("sk-");
    await expect(page.locator("#providers")).not.toContainText("ghp_");
    const bodyText = await page.locator("body").textContent();
    expect(bodyText).not.toMatch(/sk-[a-zA-Z0-9]{20,}/);
  });

  test("TC5: Local Data section visible", async ({ page }) => {
    await page.goto("/");
    await expect(page.locator("#local-data")).toBeVisible();
    await expect(page.locator("#local-data")).toContainText("Local Data");
  });

  test("TC6: no Execute Real button anywhere", async ({ page }) => {
    await page.goto("/");
    const buttons = page.getByRole("button");
    const count = await buttons.count();
    for (let i = 0; i < count; i++) {
      const text = await buttons.nth(i).textContent();
      expect(text).not.toMatch(/execute real|start real/i);
    }
  });

  test("TC7: no production-ready claim", async ({ page }) => {
    await page.goto("/");
    await expect(page.locator("body")).not.toContainText(
      "production ready",
      { ignoreCase: true },
    );
  });

  test("TC8: no enterprise or SaaS claims", async ({ page }) => {
    await page.goto("/");
    await expect(page.locator("body")).not.toContainText("SaaS", {
      ignoreCase: false,
    });
  });

  test("TC9: env var names visible, no key values", async ({ page }) => {
    await page.goto("/");
    await expect(page.locator("#providers")).toContainText("GROQ_API_KEY");
    await expect(page.locator("#providers")).not.toContainText("sk-");
    await expect(page.locator("#providers")).not.toContainText("ghp_");
  });

  test("TC10: Safety section visible", async ({ page }) => {
    await page.goto("/");
    await expect(page.locator("#safety")).toBeVisible();
  });

  test("TC11: Getting Started section visible", async ({ page }) => {
    await page.goto("/");
    await expect(page.locator("#getting-started")).toBeVisible();
  });

  test("TC12: no secret marker in page text", async ({ page }) => {
    await page.goto("/");
    await expect(page.locator("body")).not.toContainText(
      "SECRET_SHOULD_NOT_APPEAR",
    );
  });
});

test.describe("v0.1 Alpha Demo Flow", () => {
  test("TC13: click Run Safe Demo and verify progress", async ({ page }) => {
    await page.goto("/");
    const btn = page.getByRole("button", { name: /Run Safe Demo/i }).first();
    await btn.click();

    await page.waitForTimeout(4000);

    await expect(page.locator("#alpha-demo")).toContainText("done", {
      timeout: 10000,
    });
  });

  test("TC14: timeline has events after demo", async ({ page }) => {
    await page.goto("/");
    const btn = page.getByRole("button", { name: /Run Safe Demo/i }).first();
    await btn.click();
    await page.waitForTimeout(4000);

    await expect(page.locator("#timeline")).toContainText("seed", {
      timeout: 10000,
      ignoreCase: true,
    });
  });

  test("TC15: readiness updates after demo", async ({ page }) => {
    await page.goto("/");
    const btn = page.getByRole("button", { name: /Run Safe Demo/i }).first();
    await btn.click();
    await page.waitForTimeout(4000);

    await expect(page.locator("#readiness")).toContainText("yes", {
      timeout: 10000,
    });
  });
});

test.describe("v0.1 Security Checks", () => {
  test("TC16: localStorage keys are namespaced", async ({ page }) => {
    await page.goto("/");
    const keys = await page.evaluate(() => Object.keys(localStorage));
    for (const key of keys) {
      expect(key).toMatch(/^cortex\./);
    }
  });

  test("TC17: localStorage does not contain secret marker", async ({ page }) => {
    await page.goto("/");
    const vals = await page.evaluate(() =>
      Object.values(localStorage).join(""),
    );
    expect(vals).not.toContain("SECRET_SHOULD_NOT_APPEAR");
    expect(vals).not.toMatch(/sk-[a-zA-Z0-9]{8,}/);
  });
});

test.describe("v0.2 Dashboard Panels", () => {
  test("Provider Models panel visible", async ({ page }) => {
    await page.goto("/");
    await expect(page.locator("#provider-models")).toBeVisible();
    await expect(page.locator("#provider-models")).toContainText("Ollama");
    await expect(page.locator("#provider-models")).toContainText("Groq");
  });

  test("Dynamic Tools panel visible", async ({ page }) => {
    await page.goto("/");
    await expect(page.locator("#dynamic-tools-panel")).toBeVisible();
    await expect(page.locator("#dynamic-tools-panel")).toContainText("project.git.status");
    await expect(page.locator("#dynamic-tools-panel")).toContainText("read-only");
  });

  test("Partner Routing panel visible", async ({ page }) => {
    await page.goto("/");
    await expect(page.locator("#partner-routing")).toBeVisible();
    await expect(page.locator("#partner-routing")).toContainText("AUTO");
  });

  test("Token Reduction panel visible", async ({ page }) => {
    await page.goto("/");
    await expect(page.locator("#token-reduction")).toBeVisible();
    await expect(page.locator("#token-reduction")).toContainText("reduction");
  });

  test("Provider Parity panel visible", async ({ page }) => {
    await page.goto("/");
    await expect(page.locator("#provider-parity")).toBeVisible();
    await expect(page.locator("#provider-parity")).toContainText("Ollama");
  });

  test("no API key values in new panels", async ({ page }) => {
    await page.goto("/");
    for (const id of ["provider-models", "dynamic-tools-panel", "partner-routing", "token-reduction", "provider-parity"]) {
      const section = page.locator(`#${id}`);
      await expect(section).not.toContainText(/sk-[a-zA-Z0-9]{20,}/);
    }
  });
});
