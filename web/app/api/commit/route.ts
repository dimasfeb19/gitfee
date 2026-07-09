import { commitFile, type CommitFileInput } from "@/lib/api";
import { getSessionToken } from "@/lib/session";

export const dynamic = "force-dynamic";

export async function PUT(req: Request) {
  const token = await getSessionToken();
  if (!token) return Response.json({ error: "unauthorized" }, { status: 401 });
  const input = (await req.json().catch(() => null)) as CommitFileInput | null;
  if (!input) return Response.json({ error: "invalid_request" }, { status: 400 });
  const result = await commitFile(input, token);
  if (result.ok) {
    return Response.json({ sha: result.sha, path: result.path }, { status: result.status });
  }
  return Response.json({ error: result.error }, { status: result.status });
}
