import { getRepoSummary } from "@/lib/api";
import { orNotFound } from "@/lib/not-found";

export default async function RepoLayout({
  children,
  params,
}: {
  children: React.ReactNode;
  params: Promise<{ owner: string; repo: string }>;
}) {
  const { owner, repo } = await params;
  await orNotFound(getRepoSummary(owner, repo)); // validate existence (deduped with page fetch)
  return children;
}
