import { cookies } from "next/headers";
import { authMe, type SessionUser } from "@/lib/api";

export const SESSION_COOKIE = "gitfee_session";

const ttlSecs = () => {
  const n = Number(process.env.GITFEE_SESSION_TTL_SECS ?? "604800");
  return Number.isFinite(n) && n > 0 ? n : 604800;
};

export async function getSessionToken(): Promise<string | null> {
  return (await cookies()).get(SESSION_COOKIE)?.value ?? null;
}

export async function setSessionCookie(token: string): Promise<void> {
  (await cookies()).set(SESSION_COOKIE, token, {
    httpOnly: true,
    sameSite: "lax",
    secure: process.env.NODE_ENV === "production",
    path: "/",
    maxAge: ttlSecs(),
  });
}

export async function clearSessionCookie(): Promise<void> {
  (await cookies()).delete(SESSION_COOKIE);
}

export async function currentUser(): Promise<SessionUser | null> {
  const token = await getSessionToken();
  if (!token) return null;
  return authMe(token);
}
