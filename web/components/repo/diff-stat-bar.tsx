/** "+A −D" with 5 proportional green/red squares. */
export function DiffStatBar({
  additions,
  deletions,
  showCounts = true,
}: {
  additions: number;
  deletions: number;
  showCounts?: boolean;
}) {
  const total = additions + deletions;
  const greens = total === 0 ? 0 : Math.round((additions / total) * 5);
  const reds = total === 0 ? 0 : Math.min(5 - greens, Math.ceil((deletions / total) * 5));
  const blanks = 5 - greens - reds;
  return (
    <span className="flex items-center gap-2 text-xs">
      {showCounts ? (
        <>
          <span className="font-medium text-[var(--diff-add-fg)]">+{additions}</span>
          <span className="font-medium text-[var(--diff-del-fg)]">−{deletions}</span>
        </>
      ) : null}
      <span className="flex gap-0.5">
        {Array.from({ length: greens }).map((_, i) => (
          <span key={`g${i}`} className="size-2.5 rounded-[2px] bg-[var(--diff-add-fg)]" />
        ))}
        {Array.from({ length: reds }).map((_, i) => (
          <span key={`r${i}`} className="size-2.5 rounded-[2px] bg-[var(--diff-del-fg)]" />
        ))}
        {Array.from({ length: blanks }).map((_, i) => (
          <span key={`b${i}`} className="size-2.5 rounded-[2px] bg-surface-secondary" />
        ))}
      </span>
    </span>
  );
}
