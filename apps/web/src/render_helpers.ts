import { capText, redactSecretLikeText } from "./safety";

function sanitizeText(value: unknown, max = 220): string {
  return capText(redactSecretLikeText(String(value ?? "")), max);
}

export function createText(
  tag: keyof HTMLElementTagNameMap,
  value: unknown,
  className?: string,
): HTMLElement {
  const el = document.createElement(tag);
  if (className) {
    el.className = className;
  }
  el.textContent = sanitizeText(value);
  return el;
}

export function appendText(
  parent: HTMLElement,
  tag: keyof HTMLElementTagNameMap,
  value: unknown,
  className?: string,
): HTMLElement {
  const child = createText(tag, value, className);
  parent.appendChild(child);
  return child;
}

export function safeSetText(target: HTMLElement, value: unknown, max = 220): void {
  target.textContent = sanitizeText(value, max);
}

export function clearAndAppend(parent: HTMLElement, ...children: Node[]): void {
  parent.replaceChildren(...children);
}

export function renderList(
  items: unknown[],
  options?: { emptyText?: string; mapItem?: (item: unknown) => string },
): HTMLUListElement {
  const ul = document.createElement("ul");
  const toText = options?.mapItem ?? ((item: unknown) => String(item ?? ""));
  if (items.length === 0) {
    ul.appendChild(createText("li", options?.emptyText ?? "None"));
    return ul;
  }

  for (const item of items) {
    ul.appendChild(createText("li", toText(item)));
  }

  return ul;
}

export function renderKeyValue(key: string, value: unknown): HTMLParagraphElement {
  const p = document.createElement("p");
  const strong = document.createElement("strong");
  strong.textContent = `${sanitizeText(key)}:`;
  p.appendChild(strong);
  p.append(" ");
  p.appendChild(document.createTextNode(sanitizeText(value)));
  return p;
}

export function renderCard(
  title: string,
  content: Node[],
  className = "item-card",
): HTMLElement {
  const article = document.createElement("article");
  article.className = className;
  article.appendChild(createText("h3", title));
  for (const node of content) {
    article.appendChild(node);
  }
  return article;
}

export { capText, redactSecretLikeText };
