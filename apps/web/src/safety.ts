const SECRET_PATTERNS: RegExp[] = [
  /SECRET_SHOULD_NOT_APPEAR/gi,
  /sk-[A-Za-z0-9_-]{8,}/g,
  /ghp_[A-Za-z0-9]{8,}/g,
  /AIza[0-9A-Za-z\-_]{12,}/g,
];

const DEFAULT_MAX_TEXT = 220;

export function escapeHtml(input: string): string {
  return input
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}

export function redactSecretLikeText(input: string): string {
  let redacted = input;
  for (const pattern of SECRET_PATTERNS) {
    redacted = redacted.replace(pattern, "[REDACTED]");
  }
  return redacted;
}

export function capText(input: string, max = DEFAULT_MAX_TEXT): string {
  if (max <= 0) {
    return "";
  }
  if (input.length <= max) {
    return input;
  }
  return `${input.slice(0, max)}...`;
}

export function sanitizeForHtml(input: unknown, max = DEFAULT_MAX_TEXT): string {
  const text = String(input ?? "");
  return escapeHtml(capText(redactSecretLikeText(text), max));
}

export function formatStatus(value: boolean | string | null | undefined): string {
  if (typeof value === "boolean") {
    return value ? "yes" : "no";
  }
  if (value == null || value === "") {
    return "unknown";
  }
  return String(value);
}

export async function copyText(value: string): Promise<boolean> {
  if (typeof navigator === "undefined" || !navigator.clipboard) {
    return false;
  }
  try {
    await navigator.clipboard.writeText(value);
    return true;
  } catch {
    return false;
  }
}
