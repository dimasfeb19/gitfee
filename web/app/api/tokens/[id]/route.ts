import { deleteToken } from "@/lib/api";
import { getSessionToken } from "@/lib/session";

export const dynamic = "force-dynamic";

export async function DELETE(_req: Request, { params }: { params: Promise<{ id: string }> }) {
  const token = await getSessionToken();
  if (!token) return Response.json({ error: "unauthorized" }, { status: 401 });
  const { id } = await params;
  const result = await deleteToken(token, Number(id));
  if (result.ok) return new Response(null, { status: 204 });
  return Response.json({ error: "delete_failed" }, { status: result.status });
}
