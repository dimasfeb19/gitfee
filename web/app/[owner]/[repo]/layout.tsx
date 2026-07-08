import { notFound } from "next/navigation";
import { ApiNotFound, getRepoSummary } from "@/lib/api";

export default async function RepoLayout({
  children,
  params,
}: {
  children: React.ReactNode;
  params: Promise<{ owner: string; repo: string }>;
}) {
  const { owner, repo } = await params;
  try {
    await getRepoSummary(owner, repo); // validate existence (deduped with page fetch)
  } catch (e) {
    if (e instanceof ApiNotFound) notFound();
    throw e;
  }
  return children;
}
