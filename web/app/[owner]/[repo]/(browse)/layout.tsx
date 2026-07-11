import { RepoTitle } from "@/components/repo/repo-title";
import { RepoTabs } from "@/components/repo/repo-tabs";
import { atLeast, getRepoSummary } from "@/lib/api";
import { getSessionToken } from "@/lib/session";

export default async function BrowseLayout({
  children,
  params,
}: {
  children: React.ReactNode;
  params: Promise<{ owner: string; repo: string }>;
}) {
  const { owner, repo } = await params;
  const token = await getSessionToken();
  const summary = await getRepoSummary(owner, repo, token).catch(() => null);
  return (
    <div className="-mx-4 sm:-mx-6 lg:-mx-8">
      <RepoTitle owner={owner} repo={repo} />
      <RepoTabs
        owner={owner}
        repo={repo}
        canAdmin={summary ? atLeast(summary.viewer_access, "admin") : false}
      />
      <div className="px-4 py-6 sm:px-6 lg:px-8">{children}</div>
    </div>
  );
}
