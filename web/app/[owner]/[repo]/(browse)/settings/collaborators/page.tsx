import { notFound, redirect } from "next/navigation";
import type { Metadata } from "next";
import { currentUser, getSessionToken } from "@/lib/session";
import { atLeast, getRepoSummary, listCollaborators } from "@/lib/api";
import { orNotFound } from "@/lib/not-found";
import { CollaboratorManager } from "@/components/repo/collaborator-manager";

export async function generateMetadata({
  params,
}: {
  params: Promise<{ owner: string; repo: string }>;
}): Promise<Metadata> {
  const { owner, repo } = await params;
  return { title: `Collaborators · ${owner}/${repo} | Gitfee` };
}

export default async function CollaboratorsPage({
  params,
}: {
  params: Promise<{ owner: string; repo: string }>;
}) {
  const { owner, repo } = await params;
  const user = await currentUser();
  if (!user) redirect(`/login?next=/${owner}/${repo}/settings/collaborators`);

  const token = await getSessionToken();
  const summary = await orNotFound(getRepoSummary(owner, repo, token));
  if (!atLeast(summary.viewer_access, "admin")) notFound();

  const collaborators = token ? await listCollaborators(owner, repo, token) : [];
  return (
    <div className="mx-auto w-full max-w-2xl">
      <h1 className="text-xl font-semibold text-foreground">Collaborators</h1>
      <p className="mt-1 text-sm text-muted">
        Collaborators can clone this repository. Write access lets them push, and admin access lets
        them manage this list.
      </p>
      <div className="mt-6">
        <CollaboratorManager owner={owner} repo={repo} initial={collaborators} />
      </div>
    </div>
  );
}
