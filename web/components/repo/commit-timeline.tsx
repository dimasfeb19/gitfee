import NextLink from "next/link";
import { Avatar, Link } from "@heroui/react";
import { Code2 } from "lucide-react";
import type { CommitInfo } from "@/lib/api";
import { commitShaHref, initials, refHref } from "@/lib/utils";
import { RelativeTime } from "@/components/ui/relative-time";
import { CopyButton } from "@/components/ui/copy-button";

// Deterministic (no Date.now), so safe in a server component. "Jul 6, 2026".
function dayLabel(iso: string): string {
  return new Date(iso).toLocaleDateString("en-US", {
    month: "short",
    day: "numeric",
    year: "numeric",
  });
}

/** Commits timeline grouped by day. */
export function CommitTimeline({
  owner,
  repo,
  commits,
}: {
  owner: string;
  repo: string;
  commits: CommitInfo[];
}) {
  if (commits.length === 0) {
    return <p className="text-sm text-muted">No commits yet.</p>;
  }

  const groups: { key: string; label: string; items: CommitInfo[] }[] = [];
  for (const c of commits) {
    const key = c.date.slice(0, 10);
    const last = groups[groups.length - 1];
    if (last && last.key === key) last.items.push(c);
    else groups.push({ key, label: dayLabel(c.date), items: [c] });
  }

  return (
    <ol className="relative ml-2 flex flex-col gap-6 border-l border-border pl-6">
      {groups.map((g) => (
        <li key={g.key} className="relative">
          <span className="absolute -left-[30px] top-1.5 size-3 rounded-full border-2 border-border bg-background" />
          <div className="mb-3 text-sm font-medium text-muted">Commits on {g.label}</div>
          <div className="divide-y divide-border overflow-hidden rounded-[var(--radius)] border border-border">
            {g.items.map((c) => (
              <div key={c.sha} className="flex items-center gap-3 px-4 py-3">
                <div className="min-w-0 flex-1">
                  <Link
                    href={commitShaHref(owner, repo, c.sha)}
                    className="font-semibold text-foreground no-underline hover:text-accent hover:underline"
                  >
                    {c.message.split("\n")[0]}
                  </Link>
                  <div className="mt-1 flex items-center gap-2 text-xs text-muted">
                    <Avatar className="size-4">
                      <Avatar.Fallback>{initials(c.author_name)}</Avatar.Fallback>
                    </Avatar>
                    <span className="font-medium text-foreground">{c.author_name}</span>
                    <span>authored</span>
                    <RelativeTime iso={c.date} />
                  </div>
                </div>
                <div className="flex shrink-0 items-center gap-1">
                  <Link
                    href={commitShaHref(owner, repo, c.sha)}
                    className="font-mono text-xs text-muted no-underline hover:text-accent"
                  >
                    {c.sha.slice(0, 7)}
                  </Link>
                  <CopyButton value={c.sha} label="Copy full SHA" iconOnly />
                  <NextLink
                    href={refHref("tree", owner, repo, c.sha, "")}
                    title="Browse the repository at this point in the history"
                    className="flex size-8 items-center justify-center rounded-md text-muted hover:bg-surface-secondary hover:text-foreground"
                  >
                    <Code2 className="size-4" />
                  </NextLink>
                </div>
              </div>
            ))}
          </div>
        </li>
      ))}
    </ol>
  );
}
