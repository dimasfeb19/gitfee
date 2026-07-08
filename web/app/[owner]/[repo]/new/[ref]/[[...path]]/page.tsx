import type { Metadata } from "next";
import { notFound } from "next/navigation";
import { ApiNotFound, getRepoSummary } from "@/lib/api";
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
  try {
    await getRepoSummary(owner, repo);
  } catch (e) {
    if (e instanceof ApiNotFound) notFound();
    throw e;
  }
  return (
    <div className="px-4 py-6 sm:px-6 lg:px-8">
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
