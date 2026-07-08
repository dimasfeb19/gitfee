import type { Metadata } from "next";
import { notFound } from "next/navigation";
import { cookies } from "next/headers";
import { Avatar, Surface } from "@heroui/react";
import { GitBranch } from "lucide-react";
import { ApiNotFound, getCommitDetail, getRepoSummary } from "@/lib/api";
import { COMMIT_SIDEBAR_COOKIE, DIFF_LAYOUT_COOKIE, initials, refHref } from "@/lib/utils";
import { highlightDiffFile } from "@/lib/highlight-diff";
import { RelativeTime } from "@/components/ui/relative-time";
import { CopyButton } from "@/components/ui/copy-button";
import { CommitDetailHeader } from "@/components/repo/commit-detail-header";
import { DiffStatBar } from "@/components/repo/diff-stat-bar";
import { CommitLink } from "@/components/repo/commit-link";
import { CommitDiffExplorer } from "@/components/repo/commit-diff-explorer";

export async function generateMetadata({
  params,
}: {
  params: Promise<{ owner: string; repo: string; sha: string }>;
}): Promise<Metadata> {
  const { owner, repo, sha } = await params;
  // Title as "<subject> · owner/repo@<short>". Falls back if the commit
  // can't be loaded (deduped with the page's own fetch via request memoization).
  try {
    const detail = await getCommitDetail(owner, repo, sha);
    const subject = detail.message.split("\n")[0];
    return { title: `${subject} · ${owner}/${repo}@${detail.sha.slice(0, 7)}` };
  } catch {
    return { title: `Commit ${sha.slice(0, 7)} · ${owner}/${repo}` };
  }
}

function coAuthors(message: string): string[] {
  return message
    .split("\n")
    .map((l) => l.match(/^co-authored-by:\s*(.+?)\s*</i)?.[1])
    .filter((n): n is string => Boolean(n));
}

export default async function CommitPage({
  params,
}: {
  params: Promise<{ owner: string; repo: string; sha: string }>;
}) {
  const { owner, repo, sha } = await params;

  let detail;
  let summary;
  let files;

  try {
    [detail, summary] = await Promise.all([
      getCommitDetail(owner, repo, sha),
      getRepoSummary(owner, repo),
    ]);
    files = await Promise.all(detail.files.map(highlightDiffFile));
  } catch (e) {
    if (e instanceof ApiNotFound) notFound();
    throw e;
  }

  const cookieStore = await cookies();
  const initialLayout =
    cookieStore.get(DIFF_LAYOUT_COOKIE)?.value === "unified" ? "unified" : "split";
  const initialSidebarCollapsed = cookieStore.get(COMMIT_SIDEBAR_COOKIE)?.value === "1";

  const [subject, ...rest] = detail.message.split("\n");
  const body = rest.join("\n").trim();
  const cos = coAuthors(detail.message);
  const short = detail.sha.slice(0, 7);

  return (
    <div className="flex flex-col gap-4">
      <CommitDetailHeader shortSha={short} browseHref={refHref("tree", owner, repo, detail.sha, "")} />

      <div className="flex items-center gap-2 text-sm">
        <Avatar className="size-6">
          <Avatar.Fallback>{initials(detail.author_name)}</Avatar.Fallback>
        </Avatar>
        <span className="font-semibold text-foreground">{detail.author_name}</span>
        {cos.length ? (
          <span className="text-muted">
            and <span className="font-semibold text-foreground">{cos.join(", ")}</span>
          </span>
        ) : null}
        <span className="text-muted">committed</span>
        <RelativeTime iso={detail.date} />
      </div>

      <Surface
        variant="secondary"
        className="rounded-[var(--radius)] border border-border px-4 py-3"
      >
        <p className="font-semibold text-foreground">{subject}</p>
        {body ? (
          <pre className="mt-2 whitespace-pre-wrap font-mono text-sm text-muted">{body}</pre>
        ) : null}
        <div className="mt-3 flex flex-wrap items-center gap-3 border-t border-border pt-3 text-sm text-muted">
          <span className="flex items-center gap-1">
            <GitBranch className="size-4" />
            <span className="rounded-md bg-surface-secondary px-1.5 font-mono text-xs text-foreground">
              {summary.default_branch ?? "-"}
            </span>
          </span>
          <span className="ml-auto flex items-center gap-2">
            {detail.parents.length ? (
              <>
                <span>
                  {detail.parents.length} parent{detail.parents.length > 1 ? "s" : ""}
                </span>
                {detail.parents.map((p, i) => (
                  <span key={p} className="flex items-center gap-2">
                    {i > 0 ? <span className="text-muted">+</span> : null}
                    <CommitLink owner={owner} repo={repo} sha={p} />
                  </span>
                ))}
              </>
            ) : null}
            <span>commit</span>
            <span className="font-mono font-medium text-foreground">{short}</span>
            <CopyButton value={detail.sha} label={`Copy full SHA for ${short}`} iconOnly />
          </span>
        </div>
      </Surface>

      <div className="flex items-center justify-between text-sm">
        <span className="text-foreground">
          <b>{detail.files.length}</b> file{detail.files.length === 1 ? "" : "s"} changed
        </span>
        <DiffStatBar additions={detail.additions} deletions={detail.deletions} />
      </div>

      <CommitDiffExplorer
        key={detail.sha}
        owner={owner}
        repo={repo}
        sha={detail.sha}
        files={files}
        initialLayout={initialLayout}
        initialSidebarCollapsed={initialSidebarCollapsed}
      />
    </div>
  );
}
