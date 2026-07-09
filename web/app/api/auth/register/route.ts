import { authRegister } from "@/lib/api";
import { setSessionCookie } from "@/lib/session";

export const dynamic = "force-dynamic";

export async function POST(req: Request) {
  const { username, email, password } = (await req.json().catch(() => ({}))) as {
    username?: string;
    email?: string;
    password?: string;
  };
  const result = await authRegister(username ?? "", email ?? "", password ?? "");
  if (!result.ok) {
    return Response.json({ error: result.error }, { status: result.status });
  }
  await setSessionCookie(result.token);
  return Response.json({ user: result.user }, { status: 201 });
}
