import type { HighlightedHunk, HighlightedLine } from "@/lib/highlight-diff";
import { isWhitespaceOnly, pairSplitRows, type SplitRow } from "@/components/repo/diff-lines";

const bg = (k: HighlightedLine["kind"]) =>
  k === "addition" ? "diff-add" : k === "deletion" ? "diff-del" : "";

function Cell({
  line,
  side,
  query,
}: {
  line: HighlightedLine | null;
  side: "old" | "new";
  query: string;
}) {
  if (!line) return <div className="flex flex-1 bg-surface-secondary/30" />;
  const matched = query && line.content.toLowerCase().includes(query.toLowerCase());
  return (
    <div className={`flex flex-1 ${bg(line.kind)}`}>
      <span className="w-10 shrink-0 select-none px-1 text-right text-muted">
        {side === "old" ? (line.old_lineno ?? "") : (line.new_lineno ?? "")}
      </span>
      <span className="whitespace-pre px-1 shiki-tokens">
        {matched ? line.content : <span dangerouslySetInnerHTML={{ __html: line.html }} />}
      </span>
    </div>
  );
}

export function SplitDiff({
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
      {hunks.map((h, hi) => {
        const lines = h.lines
          .filter((l) => !(hideWhitespace && isWhitespaceOnly(l)))
          .filter((l) => !query || l.content.toLowerCase().includes(query.toLowerCase()));
        const rows: SplitRow[] = pairSplitRows(lines);
        return (
          <div key={hi}>
            <div className="bg-surface-secondary px-2 py-1 text-xs text-muted">{h.header}</div>
            {rows.map((r, ri) => (
              <div key={ri} className="flex divide-x divide-border">
                <Cell line={r.left} side="old" query={query} />
                <Cell line={r.right} side="new" query={query} />
              </div>
            ))}
          </div>
        );
      })}
    </div>
  );
}
