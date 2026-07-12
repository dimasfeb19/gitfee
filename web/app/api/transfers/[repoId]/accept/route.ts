import { acceptTransfer } from "@/lib/api";
import { getSessionToken } from "@/lib/session";

export const dynamic = "force-dynamic";

type Params = { params: Promise<{ repoId: string }> };

export async function POST(_req: Request, { params }: Params) {
  const token = await getSessionToken();
  if (!token) return Response.json({ error: "unauthorized" }, { status: 401 });
  const { repoId } = await params;
  const id = Number(repoId);
  if (!Number.isInteger(id)) return Response.json({ error: "invalid_id" }, { status: 400 });
  const result = await acceptTransfer(id, token);
  if (result.ok) return new Response(null, { status: 204 });
  return Response.json({ error: result.error }, { status: result.status });
}
