import { NextResponse } from "next/server";
import { deleteRepo } from "@/lib/api";
import { getSessionToken } from "@/lib/session";

export const dynamic = "force-dynamic";

export async function DELETE(
  _req: Request,
  { params }: { params: Promise<{ owner: string; repo: string }> },
) {
  const token = await getSessionToken();
  if (!token) return NextResponse.json({ error: "unauthorized" }, { status: 401 });

  const { owner, repo } = await params;
  const result = await deleteRepo(owner, repo, token);
  if (!result.ok) {
    return NextResponse.json({ error: "delete_failed" }, { status: result.status });
  }
  // Response.json() throws on a 204 in Next; a bare Response is the way.
  return new Response(null, { status: 204 });
}
