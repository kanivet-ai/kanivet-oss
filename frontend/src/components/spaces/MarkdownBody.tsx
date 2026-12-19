import { createElement, memo, type ReactNode } from 'react';
import { marked } from 'marked';

const formatting = new Set(
  'h1 h2 h3 h4 h5 h6 p strong em b i s del code pre blockquote ol ul li table thead tbody tr th td kbd sup sub span div'.split(
    ' ',
  ),
);

// Parse into an inert template. Recreate only static formatting as React
// elements. Never mount repository HTML, attributes, links or remote images.
function children(node: Node, depth = 0): ReactNode {
  if (depth > 32) return node.textContent;
  return Array.from(node.childNodes, (item, key): ReactNode => {
    if (item.nodeType === Node.TEXT_NODE) return item.textContent;
    if (item.nodeType !== Node.ELEMENT_NODE) return null;
    const element = item as Element;
    const tag = element.localName;
    if (tag === 'img') return element.getAttribute('alt') || null;
    if (tag === 'br' || tag === 'hr') return createElement(tag, { key });
    if (tag === 'input' && element.getAttribute('type') === 'checkbox')
      return element.hasAttribute('checked') ? '☑ ' : '☐ ';
    if (tag === 'a')
      return (
        <span key={key} className="kf-link">
          {children(item, depth + 1)}
        </span>
      );
    if (!formatting.has(tag)) return null;
    if (
      tag === 'p' &&
      !item.textContent?.trim() &&
      !element.querySelector('img[alt]:not([alt=""])')
    )
      return null;
    const className =
      element.getAttribute('align') === 'center' ? 'kf-centered' : undefined;
    return createElement(tag, { key, className }, children(item, depth + 1));
  });
}

export const MarkdownBody = memo(function MarkdownBody({ md }: { md: string }) {
  const template = document.createElement('template');
  try {
    template.innerHTML = marked.parse(md, { async: false });
    return <div className="kf-doc-body">{children(template.content)}</div>;
  } catch {
    return <pre>{md}</pre>;
  }
});
