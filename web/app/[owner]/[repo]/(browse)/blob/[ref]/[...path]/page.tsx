import type { Metadata } from "next";
import { cookies } from "next/headers";
import { notFound } from "next/navigation";
import { ApiNotFound, getBlob, getCommits, getRepoSummary, getTree } from "@/lib/api";
import {
  FILES_COLLAPSED_COOKIE,
  SYMBOLS_COLLAPSED_COOKIE,
  formatBytes,
  rawHref,
} from "@/lib/utils";
import { TreeExplorer } from "@/components/repo/tree-explorer";
import { PathBreadcrumbs } from "@/components/repo/path-breadcrumbs";
import { CommitBar } from "@/components/repo/commit-bar";
import { CodeView } from "@/components/repo/code-view";
import { FileView } from "@/components/repo/file-view";
import { EmptyState } from "@/components/ui/empty-state";

export async function generateMetadata({
  params,
}: {
  params: Promise<{ owner: string; repo: string; ref: string; path?: string[] }>;
}): Promise<Metadata> {
  const { owner, repo, ref, path } = await params;
  const filePath = (path ?? []).join("/");
  return { title: `${repo}/${filePath} at ${ref} · ${owner}/${repo}` };
}

export default async function BlobPage({
  params,
}: {
  params: Promise<{ owner: string; repo: string; ref: string; path?: string[] }>;
}) {
  const { owner, repo, ref, path } = await params;
  const filePath = (path ?? []).join("/");
  const filename = filePath.split("/").pop() ?? filePath;
  const cookieStore = await cookies();
  const initialCollapsed = cookieStore.get(FILES_COLLAPSED_COOKIE)?.value === "1";
  // Symbols panel is open unless a "1" (collapsed) cookie says otherwise.
  const initialSymbolsOpen = cookieStore.get(SYMBOLS_COLLAPSED_COOKIE)?.value !== "1";
  try {
    const [summary, rootEntries, blob, commits] = await Promise.all([
      getRepoSummary(owner, repo),
      getTree(owner, repo, ref, ""),
      getBlob(owner, repo, ref, filePath),
      getCommits(owner, repo, ref, 1),
    ]);
    const latest = commits[0] ?? null;

    // Line/LOC counts from the file text (trailing newline doesn't add a line).
    const rawLines = blob.content.split("\n");
    const lines =
      blob.content === "" ? 0 : blob.content.endsWith("\n") ? rawLines.length - 1 : rawLines.length;
    const loc = rawLines.filter((l) => l.trim() !== "").length;

    const shell = (children: React.ReactNode) => (
      <TreeExplorer
        owner={owner}
        repo={repo}
        refName={ref}
        branches={summary.branches}
        tags={summary.tags}
        rootEntries={rootEntries}
        currentPath={filePath}
        breadcrumb={<PathBreadcrumbs owner={owner} repo={repo} refName={ref} path={filePath} />}
        actions={null}
        initialCollapsed={initialCollapsed}
      >
        {children}
      </TreeExplorer>
    );

    if (blob.is_binary) {
      return shell(<EmptyState title="Binary file not shown." detail={`${blob.size} B`} />);
    }
    if (blob.is_truncated) {
      return shell(<EmptyState title="File too large to display." detail={`${blob.size} B`} />);
    }

    return shell(
      <FileView
        commitBar={
          <CommitBar
            owner={owner}
            repo={repo}
            refName={ref}
            latest={latest}
            commitCount={commits.length}
            historyPath={filePath}
          />
        }
        code={<CodeView content={blob.content} filename={filename} />}
        filename={filename}
        lines={lines}
        loc={loc}
        sizeLabel={formatBytes(blob.size)}
        rawHref={rawHref(owner, repo, ref, filePath)}
        content={blob.content}
        editHref={`/${owner}/${repo}/edit/${encodeURIComponent(ref)}/${filePath
          .split("/")
          .map(encodeURIComponent)
          .join("/")}`}
        initialSymbolsOpen={initialSymbolsOpen}
      />,
    );
  } catch (e) {
    if (e instanceof ApiNotFound) notFound();
    throw e;
  }
}
