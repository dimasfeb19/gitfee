import { ApiNotFound, getBlob } from "@/lib/api";
import { getSessionToken } from "@/lib/session";

export async function GET(
  _req: Request,
  { params }: { params: Promise<{ owner: string; repo: string; ref: string; path: string[] }> },
) {
  const { owner, repo, ref, path } = await params;
  const filePath = (path ?? []).join("/");
  try {
    const blob = await getBlob(owner, repo, ref, filePath, await getSessionToken());
    return new Response(blob.content, {
      headers: {
        "content-type": "text/plain; charset=utf-8",
        "cache-control": "no-store",
        "x-content-type-options": "nosniff",
      },
    });
  } catch (e) {
    if (e instanceof ApiNotFound) {
      return new Response("Not found", { status: 404 });
    }
    throw e;
  }
}
