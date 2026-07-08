import { RepoTitle } from "@/components/repo/repo-title";
import { RepoTabs } from "@/components/repo/repo-tabs";

export default async function BrowseLayout({
  children,
  params,
}: {
  children: React.ReactNode;
  params: Promise<{ owner: string; repo: string }>;
}) {
  const { owner, repo } = await params;
  return (
    <div className="-mx-4 sm:-mx-6 lg:-mx-8">
      <RepoTitle owner={owner} repo={repo} />
      <RepoTabs owner={owner} repo={repo} />
      <div className="px-4 py-6 sm:px-6 lg:px-8">{children}</div>
    </div>
  );
}
