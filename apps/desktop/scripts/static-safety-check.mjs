import fs from "node:fs";
import path from "node:path";

const root = process.cwd();
const srcDir = path.join(root, "src");
const distDir = path.join(root, "dist");

const forbiddenSamples = [
  "sk-test_secret_should_not_render",
  "ghp_secret_should_not_render",
];

const violations = [];

function readFilesRecursive(dir, exts) {
  const out = [];
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      out.push(...readFilesRecursive(full, exts));
      continue;
    }
    if (exts.some((ext) => entry.name.endsWith(ext))) {
      out.push(full);
    }
  }
  return out;
}

function rel(file) {
  return path.relative(root, file);
}

const sourceFiles = readFilesRecursive(srcDir, [".ts", ".tsx", ".js", ".css", ".html"])
  .filter((file) => !file.endsWith(".test.ts"));

for (const file of sourceFiles) {
  const text = fs.readFileSync(file, "utf8");
  const lines = text.split(/\r?\n/);

  for (const sample of forbiddenSamples) {
    if (text.includes(sample)) {
      violations.push(`${rel(file)} contains forbidden sample token: ${sample}`);
    }
  }

  if (text.includes("localStorage")) {
    violations.push(`${rel(file)} uses localStorage`);
  }

  lines.forEach((line, idx) => {
    if (!line.includes("innerHTML =")) return;
    const prev = lines[idx - 1] ?? "";
    const hasAllowlist = line.includes("allowlist") || prev.includes("allowlist");
    if (!hasAllowlist) {
      violations.push(`${rel(file)}:${idx + 1} has innerHTML assignment without allowlist note`);
    }
  });
}

if (fs.existsSync(distDir)) {
  const distFiles = readFilesRecursive(distDir, [".js", ".css", ".html"]);
  for (const file of distFiles) {
    const text = fs.readFileSync(file, "utf8");
    if (text.includes("SECRET_SHOULD_NOT_APPEAR")) {
      violations.push(`${rel(file)} leaks SECRET_SHOULD_NOT_APPEAR`);
    }
    for (const sample of forbiddenSamples) {
      if (text.includes(sample)) {
        violations.push(`${rel(file)} leaks forbidden sample token: ${sample}`);
      }
    }
  }
}

if (violations.length > 0) {
  console.error("static safety check failed");
  for (const violation of violations) {
    console.error("- " + violation);
  }
  process.exit(1);
}

console.log("static safety check passed");
