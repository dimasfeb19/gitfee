import { authLogout } from "@/lib/api";
import { clearSessionCookie, getSessionToken } from "@/lib/session";

export const dynamic = "force-dynamic";

export async function POST() {
  const token = await getSessionToken();
  if (token) await authLogout(token);
  await clearSessionCookie();
  return new Response(null, { status: 204 });
}
