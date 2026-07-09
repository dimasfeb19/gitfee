import type { Metadata } from "next";
import { cookies } from "next/headers";
import { getBlob, getRepoSummary, getTree } from "@/lib/api";
import { orNotFound } from "@/lib/not-found";
import { getSessionToken } from "@/lib/session";
import { FILES_COLLAPSED_COOKIE } from "@/lib/utils";
import { FileEditor } from "@/components/repo/file-editor";
import { EmptyState } from "@/components/ui/empty-state";

type Params = Promise<{ owner: string; repo: string; ref: string; path: string[] }>;

export async function generateMetadata({
  params,
}: {
  params: Params;
}): Promise<Metadata> {
  const { owner, repo, ref, path } = await params;
  const filePath = path.join("/");
  return { title: `Editing ${repo}/${filePath} at ${ref} · ${owner}/${repo}` };
}

export default async function EditFilePage({ params }: { params: Params }) {
  const { owner, repo, ref, path } = await params;
  const filePath = path.join("/");
  const baseDir = path.slice(0, -1).join("/");
  const filename = path[path.length - 1] ?? "";
  const initialCollapsed =
    (await cookies()).get(FILES_COLLAPSED_COOKIE)?.value === "1";
  const token = await getSessionToken();

  const [summary, rootEntries, blob] = await orNotFound(
    Promise.all([
      getRepoSummary(owner, repo, token),
      getTree(owner, repo, ref, "", token),
      getBlob(owner, repo, ref, filePath, token),
    ]),
  );

  if (blob.is_binary || blob.is_truncated) {
    return (
      <div className="py-6">
        <EmptyState
          title="This file can't be edited here."
          detail={blob.is_binary ? "Binary file." : "File is too large."}
        />
      </div>
    );
  }

  return (
    <div className="py-6">
      <FileEditor
        mode="edit"
        owner={owner}
        repo={repo}
        refName={ref}
        baseDir={baseDir}
        initialFilename={filename}
        initialContent={blob.content}
        initialSha={blob.sha}
        branches={summary.branches}
        tags={summary.tags}
        rootEntries={rootEntries}
        currentPath={filePath}
        initialCollapsed={initialCollapsed}
      />
    </div>
  );
}
