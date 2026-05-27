import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdir, readFile, readdir, stat, unlink, writeFile } from "node:fs/promises";
import { join, relative } from "node:path";
import { chromium, devices } from "@playwright/test";

import { openDashboardWorkspace, waitForDashboardReady, type DashboardWorkspace } from "./dashboard_helpers.ts";

type ScreenshotConfig = {
  name: string;
  workspace: DashboardWorkspace;
  selector: string;
  markerText: string;
  viewport: "desktop" | "mobile";
  capture: "locator" | "page";
};

type ScreenshotManifestEntry = {
  name: string;
  path: string;
  size_bytes: number;
  sha256: string;
  section_selector: string;
  marker_text: string;
  viewport: "desktop" | "mobile";
};

const screenshotConfigs: ScreenshotConfig[] = [
  { name: "01-home.png", workspace: "overview", selector: "#home-summary", markerText: "Dashboard mode", viewport: "desktop", capture: "locator" },
  { name: "02-settings-hub.png", workspace: "settings", selector: "#config", markerText: "Settings Hub", viewport: "desktop", capture: "locator" },
  { name: "03-provider-models.png", workspace: "settings", selector: "#provider-models", markerText: "Provider Models", viewport: "desktop", capture: "locator" },
  { name: "04-dynamic-tools.png", workspace: "settings", selector: "#dynamic-tools-panel", markerText: "Dynamic Tools", viewport: "desktop", capture: "locator" },
  { name: "05-partner-routing.png", workspace: "partner", selector: "#partner-routing", markerText: "Partner Routing", viewport: "desktop", capture: "locator" },
  { name: "06-provider-parity.png", workspace: "partner", selector: "#provider-parity", markerText: "Provider Tool Parity", viewport: "desktop", capture: "locator" },
  { name: "07-safety.png", workspace: "operations", selector: "#safety", markerText: "Safety", viewport: "desktop", capture: "locator" },
  { name: "08-mobile-settings.png", workspace: "settings", selector: "[data-testid='settings-shortcuts']", markerText: "Settings Hub", viewport: "mobile", capture: "page" },
];

const apiKeyPattern = /(sk-[A-Za-z0-9]{20,}|AIza[0-9A-Za-z_-]{20,}|gsk_[A-Za-z0-9]{20,}|csk_[A-Za-z0-9]{20,}|ghp_[A-Za-z0-9]{20,})/;

function getRepoRoot(): string {
  return process.cwd().endsWith("apps/web") ? process.cwd().slice(0, -"apps/web".length) : process.cwd();
}

function getGitSha(repoRoot: string): string {
  return execFileSync("git", ["rev-parse", "HEAD"], { cwd: repoRoot, encoding: "utf8" }).trim();
}

async function main(): Promise<void> {
  const dashboardUrl = process.env.CORTEX_DASHBOARD_TEST_URL || "http://127.0.0.1:8792";
  const repoRoot = getRepoRoot();
  const artifactDir = join(repoRoot, "artifacts", "ui-overview");
  const manifestPath = join(artifactDir, "screenshot-manifest.json");

  await mkdir(artifactDir, { recursive: true });

  for (const entry of await readdir(artifactDir)) {
    if (entry.endsWith(".png")) {
      await unlink(join(artifactDir, entry));
    }
  }

  const browser = await chromium.launch({ headless: true });

  try {
    const entries: ScreenshotManifestEntry[] = [];
    const seen = new Set<string>();

    for (const config of screenshotConfigs) {
      const context = config.viewport === "mobile"
        ? await browser.newContext({ ...devices["Pixel 7"] })
        : await browser.newContext({ viewport: { width: 1440, height: 1100 } });
      const page = await context.newPage();

      await page.goto(dashboardUrl, { waitUntil: "networkidle" });
      await waitForDashboardReady(page);

      const bodyText = await page.locator("body").innerText();
      if (bodyText.includes("SECRET_SHOULD_NOT_APPEAR")) {
        throw new Error("secret marker leaked in page body");
      }
      if (apiKeyPattern.test(bodyText)) {
        throw new Error("API key-like value leaked in page body");
      }

      await openDashboardWorkspace(page, config.workspace);
      const locator = page.locator(config.selector);
      await locator.waitFor({ state: "visible" });
      await page.locator(config.selector).filter({ hasText: config.markerText }).waitFor({ state: "visible", timeout: 15000 });
      await locator.scrollIntoViewIfNeeded();

      const outputPath = join(artifactDir, config.name);
      if (config.capture === "page") {
        await page.screenshot({ path: outputPath });
      } else {
        try {
          await locator.screenshot({ path: outputPath });
        } catch {
          const box = await locator.boundingBox();
          if (!box) {
            throw new Error(`unable to determine bounds for ${config.selector}`);
          }
          await page.screenshot({
            path: outputPath,
            clip: {
              x: box.x,
              y: box.y,
              width: Math.max(box.width, 1),
              height: Math.max(box.height, 1),
            },
          });
        }
      }

      const fileBuffer = await readFile(outputPath);
      const fileStat = await stat(outputPath);
      if (fileStat.size <= 0) {
        throw new Error(`empty screenshot: ${outputPath}`);
      }

      const sha256 = createHash("sha256").update(fileBuffer).digest("hex");
      if (seen.has(sha256)) {
        throw new Error(`duplicate screenshot sha256 detected for ${config.name}: ${sha256}`);
      }
      seen.add(sha256);

      entries.push({
        name: config.name,
        path: relative(repoRoot, outputPath),
        size_bytes: fileStat.size,
        sha256,
        section_selector: config.selector,
        marker_text: config.markerText,
        viewport: config.viewport,
      });

      await context.close();
    }

    await writeFile(
      manifestPath,
      `${JSON.stringify(
        {
          generated_at: new Date().toISOString(),
          git_sha: getGitSha(repoRoot),
          dashboard_url: dashboardUrl,
          screenshots: entries,
        },
        null,
        2,
      )}\n`,
      "utf8",
    );
  } finally {
    await browser.close();
  }
}

void main().catch((error) => {
  const message = error instanceof Error ? error.stack || error.message : String(error);
  console.error(message);
  process.exit(1);
});