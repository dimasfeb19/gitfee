import type { HighlightedLine } from "@/lib/highlight-diff";

export type SplitRow = { left: HighlightedLine | null; right: HighlightedLine | null };

/** Pair a hunk's lines into split rows: context on both sides; runs of
 *  deletions (left) align row-by-row with the following run of additions
 *  (right); leftovers get a blank cell on the opposite side. */
export function pairSplitRows(lines: HighlightedLine[]): SplitRow[] {
  const rows: SplitRow[] = [];
  let i = 0;
  while (i < lines.length) {
    const line = lines[i];
    if (line.kind === "context") {
      rows.push({ left: line, right: line });
      i++;
      continue;
    }
    const dels: HighlightedLine[] = [];
    const adds: HighlightedLine[] = [];
    while (i < lines.length && lines[i].kind === "deletion") dels.push(lines[i++]);
    while (i < lines.length && lines[i].kind === "addition") adds.push(lines[i++]);
    const n = Math.max(dels.length, adds.length);
    for (let r = 0; r < n; r++) {
      rows.push({ left: dels[r] ?? null, right: adds[r] ?? null });
    }
  }
  return rows;
}

/** True if a line should be hidden when "Hide whitespace" is on: an add/remove
 *  whose content is only whitespace. */
export function isWhitespaceOnly(line: HighlightedLine): boolean {
  return line.kind !== "context" && line.content.trim() === "";
}
