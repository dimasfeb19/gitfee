import type { EntryKind } from "@/lib/api";
import { getTree } from "@/lib/api";
import { getSessionToken } from "@/lib/session";

// "Go to file" finder: walk the whole tree into a flat path list. Capped to keep
// very large repos bounded (a real recursive-tree API endpoint is the follow-up).
export const dynamic = "force-dynamic";

const MAX = 5000;

export async function GET(req: Request) {
  const { searchParams } = new URL(req.url);
  const owner = searchParams.get("owner") ?? "";
  const repo = searchParams.get("repo") ?? "";
  const ref = searchParams.get("ref") ?? "";

  const out: { path: string; kind: EntryKind }[] = [];
  const token = await getSessionToken();

  async function walk(path: string): Promise<void> {
    if (out.length >= MAX) return;
    let entries;
    try {
      entries = await getTree(owner, repo, ref, path, token);
    } catch {
      return;
    }
    for (const e of entries) {
      if (out.length >= MAX) return;
      const p = path ? `${path}/${e.name}` : e.name;
      out.push({ path: p, kind: e.kind });
      if (e.kind === "tree") await walk(p);
    }
  }

  try {
    await walk("");
    return Response.json(out);
  } catch {
    return Response.json([], { status: 200 });
  }
}
