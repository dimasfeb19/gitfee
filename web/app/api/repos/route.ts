import { getRepos } from "@/lib/api";

// Client-side repo switcher fetches this; proxies the server-only API base.
export const dynamic = "force-dynamic";

export async function GET() {
  try {
    return Response.json(await getRepos());
  } catch {
    return Response.json([], { status: 200 });
  }
}
