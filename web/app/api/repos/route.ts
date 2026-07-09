import { getRepos, createRepo } from "@/lib/api";
import { getSessionToken } from "@/lib/session";

// Client-side repo switcher fetches this; proxies the server-only API base.
export const dynamic = "force-dynamic";

export async function GET() {
  try {
    return Response.json(await getRepos(await getSessionToken()));
  } catch {
    return Response.json([], { status: 200 });
  }
}

export async function POST(req: Request) {
  const token = await getSessionToken();
  if (!token) return Response.json({ error: "unauthorized" }, { status: 401 });
  const { name, visibility } = (await req.json().catch(() => ({}))) as {
    name?: string;
    visibility?: string;
  };
  const result = await createRepo(token, name ?? "", visibility);
  if (result.ok) return Response.json({ owner: result.owner, name: result.name }, { status: 201 });
  return Response.json({ error: result.error }, { status: result.status });
}
