import { createToken, listTokens } from "@/lib/api";
import { getSessionToken } from "@/lib/session";

export const dynamic = "force-dynamic";

export async function GET() {
  const token = await getSessionToken();
  if (!token) return Response.json({ error: "unauthorized" }, { status: 401 });
  return Response.json(await listTokens(token));
}

export async function POST(req: Request) {
  const token = await getSessionToken();
  if (!token) return Response.json({ error: "unauthorized" }, { status: 401 });
  const { name } = (await req.json().catch(() => ({}))) as { name?: string };
  const result = await createToken(token, name ?? "");
  if (result.ok) {
    return Response.json(
      { token: result.token, id: result.id, name: result.name, created_at: result.created_at },
      { status: 201 },
    );
  }
  return Response.json({ error: result.error }, { status: result.status });
}
