import type { Metadata } from "next";
import { cookies } from "next/headers";
import { notFound } from "next/navigation";

export async function generateMetadata({
  params,
}: {
  params: Promise<{ owner: string; repo: string; ref: string; path?: string[] }>;
}): Promise<Metadata> {
  const { owner, repo, ref, path } = await params;
  const dirPath = (path ?? []).join("/");
  return {
    title: dirPath
      ? `${repo}/${dirPath} at ${ref} · ${owner}/${repo}`
      : `${owner}/${repo} at ${ref}`,
  };
}
import { ApiNotFound, getCommits, getRepoSummary, getTree } from "@/lib/api";
import { FILES_COLLAPSED_COOKIE, refHref, repoHref } from "@/lib/utils";
import { TreeExplorer } from "@/components/repo/tree-explorer";
import { PathBreadcrumbs } from "@/components/repo/path-breadcrumbs";
import { DirActions } from "@/components/repo/dir-actions";
import { CommitBar } from "@/components/repo/commit-bar";
import { FileTable } from "@/components/repo/file-table";

export default async function TreePage({
  params,
}: {
  params: Promise<{ owner: string; repo: string; ref: string; path?: string[] }>;
}) {
  const { owner, repo, ref, path } = await params;
  const dirPath = (path ?? []).join("/");
  const initialCollapsed = (await cookies()).get(FILES_COLLAPSED_COOKIE)?.value === "1";
  try {
    const [summary, rootEntries, entries, commits] = await Promise.all([
      getRepoSummary(owner, repo),
      getTree(owner, repo, ref, ""),
      getTree(owner, repo, ref, dirPath),
      getCommits(owner, repo, ref, 1),
    ]);
    const latest = commits[0] ?? null;
    const parentPath = dirPath.split("/").slice(0, -1).join("/");
    // Only show the `..` row in a subdirectory (not at the repo root).
    const parentHref = dirPath
      ? parentPath
        ? refHref("tree", owner, repo, ref, parentPath)
        : repoHref(owner, repo)
      : undefined;

    return (
      <TreeExplorer
        owner={owner}
        repo={repo}
        refName={ref}
        branches={summary.branches}
        tags={summary.tags}
        rootEntries={rootEntries}
        currentPath={dirPath}
        breadcrumb={<PathBreadcrumbs owner={owner} repo={repo} refName={ref} path={dirPath} />}
        actions={<DirActions owner={owner} repo={repo} refName={ref} path={dirPath} />}
        initialCollapsed={initialCollapsed}
      >
        <div className="overflow-hidden rounded-[var(--radius)] border border-border">
          <CommitBar
            owner={owner}
            repo={repo}
            refName={ref}
            latest={latest}
            commitCount={commits.length}
            historyPath={dirPath}
          />
          <FileTable
            entries={entries}
            owner={owner}
            repo={repo}
            refName={ref}
            basePath={dirPath}
            latest={latest}
            parentHref={parentHref}
            showHeader
          />
        </div>
      </TreeExplorer>
    );
  } catch (e) {
    if (e instanceof ApiNotFound) notFound();
    throw e;
  }
}
