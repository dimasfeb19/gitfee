import type { Metadata } from "next";
import { getRepoSummary } from "@/lib/api";
import { orNotFound } from "@/lib/not-found";
import { getSessionToken } from "@/lib/session";
import { FileEditor } from "@/components/repo/file-editor";

type Params = Promise<{ owner: string; repo: string; ref: string; path?: string[] }>;

export async function generateMetadata({
  params,
}: {
  params: Params;
}): Promise<Metadata> {
  const { owner, repo, path } = await params;
  const dir = (path ?? []).join("/");
  return { title: `New File at ${dir || "/"} · ${owner}/${repo}` };
}

export default async function NewFilePage({ params }: { params: Params }) {
  const { owner, repo, ref, path } = await params;
  const baseDir = (path ?? []).join("/");
  await orNotFound(getRepoSummary(owner, repo, await getSessionToken()));
  return (
    <div className="py-6">
      <FileEditor
        mode="new"
        owner={owner}
        repo={repo}
        refName={ref}
        baseDir={baseDir}
        initialFilename=""
        initialContent=""
      />
    </div>
  );
}
