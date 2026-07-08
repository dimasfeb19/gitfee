import NextLink from "next/link";
import { Avatar, Link, Surface } from "@heroui/react";
import { History } from "lucide-react";
import type { CommitInfo } from "@/lib/api";
import { commitShaHref, commitsHref, initials } from "@/lib/utils";
import { RelativeTime } from "@/components/ui/relative-time";
import { CommitLink } from "@/components/repo/commit-link";

export function CommitBar({
  owner,
  repo,
  refName,
  latest,
  commitCount,
  historyPath,
}: {
  owner: string;
  repo: string;
  refName: string;
  latest: CommitInfo | null;
  commitCount: number;
  /** When set (tree page), the button is an icon-only "History" link scoped to this path. */
  historyPath?: string;
}) {
  const commitsUrl = commitsHref(owner, repo, refName);
  return (
    <Surface
      variant="secondary"
      className="flex items-center gap-3 border-b border-border px-4 py-2.5 text-sm"
    >
      {latest ? (
        <>
          <Avatar className="size-5 shrink-0">
            <Avatar.Fallback>{initials(latest.author_name)}</Avatar.Fallback>
          </Avatar>
          <span className="shrink-0 font-semibold text-foreground">{latest.author_name}</span>
          <span title={latest.message} className="min-w-0 flex-1">
            <Link
              href={commitShaHref(owner, repo, latest.sha)}
              className="block truncate text-muted no-underline hover:text-foreground hover:underline"
            >
              {latest.message.split("\n")[0]}
            </Link>
          </span>
          <span className="hidden shrink-0 items-center gap-3 text-muted md:flex">
            <CommitLink owner={owner} repo={repo} sha={latest.sha} />
            <RelativeTime iso={latest.date} />
          </span>
          {historyPath !== undefined ? (
            <NextLink
              href={`${commitsUrl}?path=${encodeURIComponent(historyPath)}`}
              className="flex shrink-0 items-center gap-1.5 rounded-md border border-border px-3 py-1.5 text-muted hover:bg-surface-secondary hover:text-foreground"
            >
              <History className="size-4" /> History
            </NextLink>
          ) : (
            <Link
              href={commitsUrl}
              className="flex shrink-0 items-center gap-1.5 border-l border-border pl-3 text-muted no-underline hover:text-foreground"
            >
              <History className="size-4" />
              <span>
                <b className="text-foreground">{commitCount}</b>{" "}
                {commitCount === 1 ? "Commit" : "Commits"}
              </span>
            </Link>
          )}
        </>
      ) : (
        <span className="flex items-center gap-2 text-muted">
          <History className="size-4" /> No commits yet
        </span>
      )}
    </Surface>
  );
}
