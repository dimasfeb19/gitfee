import { codeToHast } from "shiki";
import { toHtml } from "hast-util-to-html";
import type { DiffHunk, DiffLine, FileDiff } from "@/lib/api";
import { langFromName } from "@/lib/utils";

export type HighlightedLine = DiffLine & { html: string };
export type HighlightedHunk = { header: string; lines: HighlightedLine[] };
export type HighlightedFile = Omit<FileDiff, "hunks"> & { hunks: HighlightedHunk[] };

const MAX_HIGHLIGHT_LINES = 2000;

function escapeHtml(s: string): string {
  return s
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;");
}

/** Highlight each line's content with shiki, returning one HTML string per line
 *  (aligned 1:1 with the input). Falls back to escaped plain text if the
 *  language is unknown or shiki throws. */
async function highlightLines(lines: string[], lang: string): Promise<string[]> {
  if (lines.length === 0) return [];
  let hast: unknown;
  try {
    hast = await codeToHast(lines.join("\n"), {
      lang,
      themes: { light: "light-plus", dark: "dark-plus" },
      defaultColor: false,
    });
  } catch {
    return lines.map(escapeHtml);
  }
  // hast root > <pre> > <code> > (line <span> nodes separated by "\n" text)
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  const root = hast as any;
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  const pre = root.children?.find((n: any) => n.type === "element");
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  const code = pre?.children?.find((n: any) => n.type === "element");
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  const lineNodes = (code?.children ?? []).filter((n: any) => n.type === "element");
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  const out: string[] = lineNodes.map((n: any) => toHtml(n.children ?? []));
  if (out.length !== lines.length) {
    return lines.map((l, i) => out[i] ?? escapeHtml(l));
  }
  return out;
}

export async function highlightDiffFile(file: FileDiff): Promise<HighlightedFile> {
  const flat: DiffLine[] = file.hunks.flatMap((h: DiffHunk) => h.lines);
  if (flat.length > MAX_HIGHLIGHT_LINES) {
    const hunks: HighlightedHunk[] = file.hunks.map((h) => ({
      header: h.header,
      lines: h.lines.map((l) => ({ ...l, html: escapeHtml(l.content) })),
    }));
    return { ...file, hunks };
  }
  const htmls = await highlightLines(
    flat.map((l) => l.content),
    langFromName(file.path),
  );
  let i = 0;
  const hunks: HighlightedHunk[] = file.hunks.map((h) => ({
    header: h.header,
    lines: h.lines.map((l) => ({ ...l, html: htmls[i++] ?? escapeHtml(l.content) })),
  }));
  return { ...file, hunks };
}
