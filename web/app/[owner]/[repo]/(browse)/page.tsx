import type { Metadata } from "next";
import { getRepoSummary, getTree, getBlob, getCommits } from "@/lib/api";
import { orNotFound } from "@/lib/not-found";
import { getSessionToken } from "@/lib/session";

export async function generateMetadata({
  params,
}: {
  params: Promise<{ owner: string; repo: string }>;
}): Promise<Metadata> {
  const { owner, repo } = await params;
  return { title: `${owner}/${repo}` };
}
import { CodeToolbar } from "@/components/repo/code-toolbar";
import { CommitBar } from "@/components/repo/commit-bar";
import { FileTable } from "@/components/repo/file-table";
import { ReadmeCard } from "@/components/repo/readme-card";
import { AboutSidebar } from "@/components/repo/about-sidebar";
import { EmptyState } from "@/components/ui/empty-state";

export default async function RepoPage({
  params,
}: {
  params: Promise<{ owner: string; repo: string }>;
}) {
  const { owner, repo } = await params;
  const token = await getSessionToken();
  const cloneUrl = `${process.env.GITFEE_CLONE_BASE_URL ?? "http://127.0.0.1:8080"}/${owner}/${repo}.git`;
  const summary = await orNotFound(getRepoSummary(owner, repo, token));
  const ref = summary.default_branch;
  if (!ref) {
    return (
      <div className="grid grid-cols-1 gap-6 lg:grid-cols-[1fr_296px]">
        <EmptyState title="This repository is empty." />
        <AboutSidebar contributors={[]} />
      </div>
    );
  }
  const [entries, commits] = await orNotFound(
    Promise.all([getTree(owner, repo, ref, "", token), getCommits(owner, repo, ref, 1, token)]),
  );
  const latest = commits[0] ?? null;
  const contributors = [...new Set(commits.map((c) => c.author_name))];
  const readme = entries.find((e) => e.kind === "blob" && /^readme(\.md)?$/i.test(e.name));
  const readmeBlob = readme
    ? await orNotFound(getBlob(owner, repo, ref, readme.name, token))
    : null;

  return (
    <div className="grid grid-cols-1 gap-6 lg:grid-cols-[1fr_296px]">
      <div className="flex min-w-0 flex-col gap-4">
        <CodeToolbar owner={owner} repo={repo} branches={summary.branches} tags={summary.tags} current={ref} cloneUrl={cloneUrl} />
        <div className="overflow-hidden rounded-[var(--radius)] border border-border">
          <CommitBar owner={owner} repo={repo} refName={ref} latest={latest} commitCount={commits.length} />
          <FileTable entries={entries} owner={owner} repo={repo} refName={ref} basePath="" latest={latest} />
        </div>
        {readmeBlob && !readmeBlob.is_binary && !readmeBlob.is_truncated ? (
          <ReadmeCard source={readmeBlob.content} />
        ) : null}
      </div>
      <AboutSidebar contributors={contributors} />
    </div>
  );
}
