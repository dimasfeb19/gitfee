import { Link } from "@heroui/react";
import type { CommitInfo, TreeEntry } from "@/lib/api";
import { commitShaHref, entryHref, fileIconName, sortEntries } from "@/lib/utils";
import { FileIcon } from "@/components/ui/file-icon";
import { RelativeTime } from "@/components/ui/relative-time";

// Shared column template so the header row and data rows line up. Date column is
// a fixed width so "Last commit date" aligns with the relative times below it.
const GRID =
  "grid grid-cols-[minmax(0,1fr)_9rem] items-center gap-4 md:grid-cols-[minmax(0,1fr)_minmax(0,1.6fr)_9rem]";

/**
 * File listing. Renders bare rows (no outer border/radius) so a caller can
 * wrap it together with the commit bar into one connected panel.
 */
export function FileTable({
  entries,
  owner,
  repo,
  refName,
  basePath,
  latest,
  parentHref,
  showHeader = false,
}: {
  entries: TreeEntry[];
  owner: string;
  repo: string;
  refName: string;
  basePath: string;
  latest: CommitInfo | null;
  /** When set (subdirectory view), a `..` row linking to the parent is shown first. */
  parentHref?: string;
  /** Show the Name / Last commit message / Last commit date header row (tree page). */
  showHeader?: boolean;
}) {
  const rows = sortEntries(entries);
  const msg = latest ? latest.message.split("\n")[0] : "";
  return (
    <div>
      {showHeader ? (
        <div
          className={`${GRID} border-b border-border bg-surface-secondary px-4 py-2 text-sm font-semibold text-muted`}
        >
          <span>Name</span>
          <span className="hidden md:block">Last commit message</span>
          <span className="text-right">Last commit date</span>
        </div>
      ) : null}
      <ul className="divide-y divide-border">
        {parentHref ? (
          <li className="px-4 py-2 text-sm hover:bg-surface-secondary">
            <Link
              href={parentHref}
              className="inline-flex items-center gap-2 text-muted no-underline hover:text-accent hover:underline"
            >
              <FileIcon icon="vscode-icons:default-folder" className="shrink-0 text-base" />
              <span>..</span>
            </Link>
          </li>
        ) : null}
        {rows.map((e) => (
          <li key={e.name} className={`${GRID} px-4 py-2 text-sm hover:bg-surface-secondary`}>
            <Link
              href={entryHref(owner, repo, refName, basePath, e)}
              className="flex min-w-0 items-center gap-2 text-foreground no-underline hover:text-accent hover:underline"
            >
              <FileIcon icon={fileIconName(e)} className="shrink-0 text-base" />
              <span className="truncate">{e.name}</span>
            </Link>
            {latest ? (
              <span title={latest.message} className="hidden min-w-0 md:block">
                <Link
                  href={commitShaHref(owner, repo, latest.sha)}
                  className="block truncate text-muted no-underline hover:text-accent hover:underline"
                >
                  {msg}
                </Link>
              </span>
            ) : (
              <span className="hidden md:block" />
            )}
            <span className="whitespace-nowrap text-right text-muted">
              {latest ? <RelativeTime iso={latest.date} /> : ""}
            </span>
          </li>
        ))}
      </ul>
    </div>
  );
}
