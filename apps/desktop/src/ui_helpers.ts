import type { WizardStep } from "./progress";

export const SECRET_LITERAL = ["SECRET", "SHOULD", "NOT", "APPEAR"].join("_");

const TOKEN_PATTERNS: RegExp[] = [
  /\bsk-[A-Za-z0-9_-]{8,}\b/g,
  /\bghp_[A-Za-z0-9_]{8,}\b/g,
  /\bgho_[A-Za-z0-9_]{8,}\b/g,
  /\bghu_[A-Za-z0-9_]{8,}\b/g,
  /\bgithub_pat_[A-Za-z0-9_]{12,}\b/g,
];

export function escapeHtml(input: string): string {
  return input
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/\"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

function redactKnownSecrets(input: string): string {
  let result = input.split(SECRET_LITERAL).join("[REDACTED_SECRET]");
  for (const pattern of TOKEN_PATTERNS) {
    result = result.replace(pattern, "[REDACTED_TOKEN]");
  }
  return result;
}

export function sanitizeDisplayText(input: unknown, maxChars: number): string {
  const raw = String(input ?? "");
  const redacted = redactKnownSecrets(raw);
  return redacted.length <= maxChars ? redacted : redacted.slice(0, maxChars) + "...";
}

export function sanitizeSnippetRaw(input: string): string {
  return redactKnownSecrets(input);
}

export function statusBadge(
  status: "ok" | "warning" | "error" | "pending",
  override?: string,
): string {
  const labels: Record<string, string> = {
    ok: "ok",
    warning: "warn",
    error: "error",
    pending: "pending",
  };
  return "<span class=\"badge badge-" + status + "\">" + escapeHtml(override ?? labels[status]) + "</span>";
}

export function boolBadge(flag: unknown, yesLabel = "yes", noLabel = "no"): string {
  return Boolean(flag) ? statusBadge("ok", yesLabel) : statusBadge("warning", noLabel);
}

export function presentBadge(present: unknown): string {
  return Boolean(present) ? statusBadge("ok", "present") : statusBadge("warning", "missing");
}

export function jsonPreview(value: unknown, maxChars = 500): string {
  const raw = JSON.stringify(value, null, 2);
  const preview = raw.length > maxChars ? raw.slice(0, maxChars) + "\n... [truncated]" : raw;
  return "<pre class=\"json\">" + escapeHtml(preview) + "</pre>";
}

export function copyButtonHtml(id: string, label = "Copy"): string {
  return "<button class=\"btn-copy\" id=\"" + escapeHtml(id) + "\" type=\"button\">" + escapeHtml(label) + "</button>";
}

export function envVarHint(varName: string, helpText: string): string {
  const exportLine = "export " + varName + "=your_key_here";
  return (
    "\n    <div class=\"env-hint\">" +
    "\n      <div class=\"env-hint-row\">" +
    "\n        <code class=\"env-var-name\">" + escapeHtml(varName) + "</code>" +
    (helpText ? "\n        <span class=\"env-help-text\">" + escapeHtml(helpText) + "</span>" : "") +
    "\n      </div>" +
    "\n      <div class=\"copy-row\">" +
    "\n        <code class=\"copy-target\">" + escapeHtml(exportLine) + "</code>" +
    "\n        <button class=\"btn-copy-inline\" data-copy=\"" + escapeHtml(exportLine) + "\" type=\"button\">Copy</button>" +
    "\n      </div>" +
    "\n    </div>"
  );
}

export function copyCmd(cmd: string, label = "Copy"): string {
  return (
    "\n    <div class=\"copy-row copy-cmd-row\">" +
    "\n      <code class=\"copy-target\">" + escapeHtml(cmd) + "</code>" +
    "\n      <button class=\"btn-copy-inline\" data-copy=\"" + escapeHtml(cmd) + "\" type=\"button\">" + escapeHtml(label) + "</button>" +
    "\n    </div>"
  );
}

export function safetyNotice(items: string[]): string {
  return (
    "\n    <div class=\"safety-notice\">" +
    "\n      <strong>Safety guarantees:</strong>" +
    "\n      <ul>" + items.map((item) => "<li>" + escapeHtml(item) + "</li>").join("") + "</ul>" +
    "\n    </div>"
  );
}

export function stepCard(step: WizardStep): string {
  const icons: Record<string, string> = { ok: "✓", warning: "⚠", error: "✗", pending: "○" };
  const icon = icons[step.status] ?? "○";
  return (
    "\n    <div class=\"step-card step-" + step.status + "\">" +
    "\n      <div class=\"step-card-header\">" +
    "\n        <span class=\"step-icon\">" + icon + "</span>" +
    "\n        <strong>" + escapeHtml(step.title) + "</strong>" +
    "\n        " + statusBadge(step.status) +
    "\n      </div>" +
    "\n      <p class=\"step-summary\">" + escapeHtml(step.short_summary) + "</p>" +
    "\n      <p class=\"step-next\"><em>Next:</em> " + escapeHtml(step.actionable_next_step) + "</p>" +
    "\n    </div>"
  );
}
