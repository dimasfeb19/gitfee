import { commitFile, type CommitFileInput } from "@/lib/api";

export const dynamic = "force-dynamic";

export async function PUT(req: Request) {
  const input = (await req.json()) as CommitFileInput;
  const result = await commitFile(input);
  if (result.ok) {
    return Response.json({ sha: result.sha, path: result.path }, { status: result.status });
  }
  return Response.json({ error: result.error }, { status: result.status });
}
