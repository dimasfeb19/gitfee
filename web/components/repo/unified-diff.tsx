import type { HighlightedHunk, HighlightedLine } from "@/lib/highlight-diff";
import { isWhitespaceOnly } from "@/components/repo/diff-lines";

const bg = (k: HighlightedLine["kind"]) =>
  k === "addition" ? "diff-add" : k === "deletion" ? "diff-del" : "";
const sign = (k: HighlightedLine["kind"]) => (k === "addition" ? "+" : k === "deletion" ? "−" : " ");

/** Render one line's content: highlighted HTML, or a <mark>-ed plain match when searching. */
function LineContent({ line, query }: { line: HighlightedLine; query: string }) {
  if (query && line.content.toLowerCase().includes(query.toLowerCase())) {
    const idx = line.content.toLowerCase().indexOf(query.toLowerCase());
    return (
      <>
        {line.content.slice(0, idx)}
        <mark className="bg-[var(--diff-add-bg)] text-foreground">
          {line.content.slice(idx, idx + query.length)}
        </mark>
        {line.content.slice(idx + query.length)}
      </>
    );
  }
  return <span dangerouslySetInnerHTML={{ __html: line.html }} />;
}

export function UnifiedDiff({
  hunks,
  query,
  hideWhitespace,
  compact,
}: {
  hunks: HighlightedHunk[];
  query: string;
  hideWhitespace: boolean;
  compact: boolean;
}) {
  return (
    <div className={`overflow-x-auto font-mono text-[0.8125rem] ${compact ? "diff-compact" : ""}`}>
      {hunks.map((h, hi) => (
        <div key={hi}>
          <div className="bg-surface-secondary px-2 py-1 text-xs text-muted">{h.header}</div>
          {h.lines
            .filter((l) => !(hideWhitespace && isWhitespaceOnly(l)))
            .filter((l) => !query || l.content.toLowerCase().includes(query.toLowerCase()))
            .map((l, li) => (
              <div key={li} className={`flex ${bg(l.kind)}`}>
                <span className="w-10 shrink-0 select-none px-1 text-right text-muted">
                  {l.old_lineno ?? ""}
                </span>
                <span className="w-10 shrink-0 select-none px-1 text-right text-muted">
                  {l.new_lineno ?? ""}
                </span>
                <span className="w-4 shrink-0 select-none text-center text-muted">{sign(l.kind)}</span>
                <span className="whitespace-pre shiki-tokens">
                  <LineContent line={l} query={query} />
                </span>
              </div>
            ))}
        </div>
      ))}
    </div>
  );
}
