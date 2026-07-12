import { cancelTransfer, proposeTransfer } from "@/lib/api";
import { getSessionToken } from "@/lib/session";

export const dynamic = "force-dynamic";

type Params = { params: Promise<{ owner: string; repo: string }> };

export async function POST(req: Request, { params }: Params) {
  const token = await getSessionToken();
  if (!token) return Response.json({ error: "unauthorized" }, { status: 401 });
  const { owner, repo } = await params;
  const { to } = (await req.json().catch(() => ({}))) as { to?: string };
  if (!to?.trim()) return Response.json({ error: "invalid_body" }, { status: 400 });
  const result = await proposeTransfer(owner, repo, to.trim(), token);
  if (result.ok) return new Response(null, { status: 204 });
  return Response.json({ error: result.error }, { status: result.status });
}

export async function DELETE(_req: Request, { params }: Params) {
  const token = await getSessionToken();
  if (!token) return Response.json({ error: "unauthorized" }, { status: 401 });
  const { owner, repo } = await params;
  const result = await cancelTransfer(owner, repo, token);
  if (result.ok) return new Response(null, { status: 204 });
  return Response.json({ error: "cancel_failed" }, { status: result.status });
}
