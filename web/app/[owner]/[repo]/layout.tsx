import { getRepoSummary } from "@/lib/api";
import { orNotFound } from "@/lib/not-found";
import { getSessionToken } from "@/lib/session";

export default async function RepoLayout({
  children,
  params,
}: {
  children: React.ReactNode;
  params: Promise<{ owner: string; repo: string }>;
}) {
  const { owner, repo } = await params;
  const token = await getSessionToken();
  await orNotFound(getRepoSummary(owner, repo, token)); // validate existence (deduped with page fetch)
  return children;
}
