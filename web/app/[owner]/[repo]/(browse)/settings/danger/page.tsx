import { notFound, redirect } from "next/navigation";
import type { Metadata } from "next";
import { currentUser, getSessionToken } from "@/lib/session";
import { atLeast, getPendingTransfer, getRepoSummary } from "@/lib/api";
import { orNotFound } from "@/lib/not-found";
import { DeleteRepo } from "@/components/repo/delete-repo";
import { TransferRepo } from "@/components/repo/transfer-repo";

export async function generateMetadata({
  params,
}: {
  params: Promise<{ owner: string; repo: string }>;
}): Promise<Metadata> {
  const { owner, repo } = await params;
  return { title: `Danger Zone · ${owner}/${repo} | Gitfee` };
}

export default async function DangerPage({
  params,
}: {
  params: Promise<{ owner: string; repo: string }>;
}) {
  const { owner, repo } = await params;
  const user = await currentUser();
  if (!user) redirect(`/login?next=/${owner}/${repo}/settings/danger`);

  const token = await getSessionToken();
  const summary = await orNotFound(getRepoSummary(owner, repo, token));
  if (!atLeast(summary.viewer_access, "owner")) notFound();

  const pending = token ? await getPendingTransfer(owner, repo, token) : null;

  return (
    <div className="w-full max-w-2xl">
      <h1 className="text-xl font-semibold text-foreground">Danger Zone</h1>
      <p className="mt-1 text-sm text-muted">
        These actions are permanent and only the owner can perform them.
      </p>
      <div className="mt-6 space-y-4">
        <DeleteRepo owner={owner} repo={repo} />
        <TransferRepo owner={owner} repo={repo} pending={pending} />
      </div>
    </div>
  );
}
