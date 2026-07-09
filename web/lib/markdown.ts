import { marked } from "marked";
import sanitizeHtml from "sanitize-html";

// READMEs come from any pushed repo, so their HTML is untrusted. marked passes
// raw tags through; sanitize strips scripts, event handlers, and dangerous URLs
// while keeping the markup a README actually needs.
const allowedTags = [
  ...sanitizeHtml.defaults.allowedTags,
  "img",
  "h1",
  "h2",
  "del",
  "input",
];

export async function renderMarkdown(source: string): Promise<string> {
  const rendered = await marked.parse(source, { async: true });
  return sanitizeHtml(rendered, {
    allowedTags,
    allowedAttributes: {
      a: ["href", "name", "target", "rel"],
      img: ["src", "alt", "title"],
      // task-list checkboxes render disabled
      input: ["type", "checked", "disabled"],
      "*": ["id"],
      code: ["class"],
      span: ["class"],
    },
    allowedSchemes: ["http", "https", "mailto"],
    transformTags: {
      a: sanitizeHtml.simpleTransform("a", { rel: "nofollow noopener noreferrer" }),
    },
  });
}
