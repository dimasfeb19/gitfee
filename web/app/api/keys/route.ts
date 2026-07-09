import { addKey, listKeys } from "@/lib/api";
import { getSessionToken } from "@/lib/session";

export const dynamic = "force-dynamic";

export async function GET() {
  const token = await getSessionToken();
  if (!token) return Response.json({ error: "unauthorized" }, { status: 401 });
  return Response.json(await listKeys(token));
}

export async function POST(req: Request) {
  const token = await getSessionToken();
  if (!token) return Response.json({ error: "unauthorized" }, { status: 401 });
  const { name, key } = (await req.json().catch(() => ({}))) as { name?: string; key?: string };
  const result = await addKey(token, name ?? "", key ?? "");
  if (result.ok) {
    return Response.json(
      { id: result.id, name: result.name, algo: result.algo, fingerprint: result.fingerprint, created_at: result.created_at },
      { status: 201 },
    );
  }
  return Response.json({ error: result.error }, { status: result.status });
}
