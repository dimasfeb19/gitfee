import type { Metadata } from "next";
import { notFound } from "next/navigation";
import { Calendar, ChevronDown, Users } from "lucide-react";

export async function generateMetadata({
  params,
  searchParams,
}: {
  params: Promise<{ owner: string; repo: string; ref: string }>;
  searchParams: Promise<{ path?: string }>;
}): Promise<Metadata> {
  const { owner, repo } = await params;
  const { path } = await searchParams;
  const title =
    path !== undefined
      ? `History for ${path ? `${repo}/${path}` : repo} · ${owner}/${repo}`
      : `Commits · ${owner}/${repo}`;
  return { title };
}
import { Chip, Link } from "@heroui/react";
import { ApiNotFound, getCommits, getRepoSummary } from "@/lib/api";
import { refHref, repoHref } from "@/lib/utils";
import { BranchSelect } from "@/components/repo/branch-select";
import { CommitTimeline } from "@/components/repo/commit-timeline";

export default async function CommitsPage({
  params,
  searchParams,
}: {
  params: Promise<{ owner: string; repo: string; ref: string }>;
  searchParams: Promise<{ path?: string }>;
}) {
  const { owner, repo, ref } = await params;
  const { path } = await searchParams;
  const isHistory = path !== undefined;

  let summary, commits;
  try {
    [summary, commits] = await Promise.all([
      getRepoSummary(owner, repo),
      getCommits(owner, repo, ref, 1),
    ]);
  } catch (e) {
    if (e instanceof ApiNotFound) notFound();
    throw e;
  }

  return (
    <div className="flex flex-col gap-5">
      {isHistory ? (
        <h1 className="flex flex-wrap items-center gap-1.5 border-b border-border pb-3 text-lg text-foreground">
          <span className="text-muted">History for</span>
          <Link
            href={repoHref(owner, repo)}
            className="font-semibold text-accent"
          >
            {repo}
          </Link>
          {path ? (
            <>
              <span className="text-muted">/</span>
              <span className="font-semibold">{path}</span>
            </>
          ) : null}
          <span className="text-muted">on</span>
          <Link
            href={refHref("tree", owner, repo, ref, "")}
            className="no-underline"
          >
            <Chip className="cursor-pointer hover:opacity-80">{ref}</Chip>
          </Link>
        </h1>
      ) : (
        <h1 className="border-b border-border pb-3 text-2xl font-semibold text-foreground">
          Commits
        </h1>
      )}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <BranchSelect
          owner={owner}
          repo={repo}
          branches={summary.branches}
          tags={summary.tags}
          current={ref}
        />
        <div className="flex items-center gap-2">
          <span
            title="Not implemented yet"
            aria-disabled="true"
            className="flex items-center gap-2 rounded-md border border-border px-3 py-1.5 text-sm text-muted"
          >
            <Users className="size-4" /> All users{" "}
            <ChevronDown className="size-4" />
          </span>
          <span
            title="Not implemented yet"
            aria-disabled="true"
            className="flex items-center gap-2 rounded-md border border-border px-3 py-1.5 text-sm text-muted"
          >
            <Calendar className="size-4" /> All time{" "}
            <ChevronDown className="size-4" />
          </span>
        </div>
      </div>
      <CommitTimeline owner={owner} repo={repo} commits={commits} />
    </div>
  );
}
