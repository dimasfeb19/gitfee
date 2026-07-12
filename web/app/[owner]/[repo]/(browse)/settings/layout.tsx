import Link from "next/link";
import { atLeast, getRepoSummary } from "@/lib/api";
import { getSessionToken } from "@/lib/session";

export default async function SettingsLayout({
  children,
  params,
}: {
  children: React.ReactNode;
  params: Promise<{ owner: string; repo: string }>;
}) {
  const { owner, repo } = await params;
  const token = await getSessionToken();
  const summary = await getRepoSummary(owner, repo, token).catch(() => null);
  const isOwner = summary ? atLeast(summary.viewer_access, "owner") : false;

  return (
    <div className="mx-auto flex w-full max-w-4xl gap-8">
      <nav className="w-48 shrink-0 space-y-1">
        <Link
          href={`/${owner}/${repo}/settings/collaborators`}
          className="block rounded-md px-3 py-2 text-sm text-foreground hover:bg-surface"
        >
          Collaborators
        </Link>
        {isOwner ? (
          <Link
            href={`/${owner}/${repo}/settings/danger`}
            className="block rounded-md px-3 py-2 text-sm text-danger hover:bg-surface"
          >
            Danger Zone
          </Link>
        ) : null}
      </nav>
      <div className="min-w-0 flex-1">{children}</div>
    </div>
  );
}
