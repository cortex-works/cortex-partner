#!/usr/bin/env node

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

import {
  REPORT_OUTPUT_PATH,
  analyzeElection,
  buildMarkdownReport,
} from "./election-analysis.mjs";

const args = new Set(process.argv.slice(2));
const here = path.dirname(fileURLToPath(import.meta.url));
const benchmarkRoot = path.resolve(here, "..");
const dataPath = path.join(benchmarkRoot, "data", "feb-2026-simulated-results.json");
const outputPath = path.join(benchmarkRoot, REPORT_OUTPUT_PATH);

const data = JSON.parse(fs.readFileSync(dataPath, "utf8"));
const analysis = analyzeElection(data);
const report = `${buildMarkdownReport(data).trimEnd()}\n`;

if (args.has("--check")) {
  if (analysis.leadingParty.name !== "Renewal Movement") {
    throw new Error("expected Renewal Movement to lead the simulation");
  }
  if (analysis.leadingParty.total_seats !== 219) {
    throw new Error("expected Renewal Movement to hold 219 seats");
  }
  if (analysis.topTurnoutProvince.province !== "Chiang Mai") {
    throw new Error("expected Chiang Mai to lead the sampled turnout table");
  }
  if (!report.includes("Majority threshold: 251 of 500 seats.")) {
    throw new Error("expected the markdown report to include the majority threshold");
  }
}

if (args.has("--stdout") || args.has("--check")) {
  process.stdout.write(report);
}

if (args.has("--write") || (!args.has("--stdout") && !args.has("--check"))) {
  fs.mkdirSync(path.dirname(outputPath), { recursive: true });
  fs.writeFileSync(outputPath, report);
  process.stdout.write(`${outputPath}\n`);
}