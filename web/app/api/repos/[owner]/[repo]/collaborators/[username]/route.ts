import { deleteCollaborator, putCollaborator, type GrantableRole } from "@/lib/api";
import { getSessionToken } from "@/lib/session";

export const dynamic = "force-dynamic";

const ROLES: GrantableRole[] = ["read", "write", "admin"];

type Params = { params: Promise<{ owner: string; repo: string; username: string }> };

export async function PUT(req: Request, { params }: Params) {
  const token = await getSessionToken();
  if (!token) return Response.json({ error: "unauthorized" }, { status: 401 });
  const { owner, repo, username } = await params;
  const { role } = (await req.json().catch(() => ({}))) as { role?: string };
  if (!role || !ROLES.includes(role as GrantableRole)) {
    return Response.json({ error: "invalid_role" }, { status: 400 });
  }
  const result = await putCollaborator(owner, repo, username, role as GrantableRole, token);
  if (result.ok) return new Response(null, { status: 204 });
  return Response.json({ error: result.error }, { status: result.status });
}

export async function DELETE(_req: Request, { params }: Params) {
  const token = await getSessionToken();
  if (!token) return Response.json({ error: "unauthorized" }, { status: 401 });
  const { owner, repo, username } = await params;
  const result = await deleteCollaborator(owner, repo, username, token);
  if (result.ok) return new Response(null, { status: 204 });
  return Response.json({ error: "revoke_failed" }, { status: result.status });
}
