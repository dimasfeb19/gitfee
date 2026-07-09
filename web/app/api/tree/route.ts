import { getTree } from "@/lib/api";
import { getSessionToken } from "@/lib/session";

// The Files sidebar lazy-loads folder contents from here as they're expanded.
export const dynamic = "force-dynamic";

export async function GET(req: Request) {
  const { searchParams } = new URL(req.url);
  const owner = searchParams.get("owner") ?? "";
  const repo = searchParams.get("repo") ?? "";
  const ref = searchParams.get("ref") ?? "";
  const path = searchParams.get("path") ?? "";
  try {
    return Response.json(await getTree(owner, repo, ref, path, await getSessionToken()));
  } catch {
    return Response.json([], { status: 200 });
  }
}
