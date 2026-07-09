import { redirect } from "next/navigation";
import type { Metadata } from "next";
import { currentUser, getSessionToken } from "@/lib/session";
import { listTokens } from "@/lib/api";
import { TokenManager } from "@/components/settings/token-manager";

export const metadata: Metadata = { title: "Access tokens | Gitfee" };

export default async function TokensPage() {
  const user = await currentUser();
  if (!user) redirect("/login?next=/settings/tokens");
  const session = await getSessionToken();
  const tokens = session ? await listTokens(session) : [];
  return (
    <div className="mx-auto w-full max-w-2xl py-10">
      <h1 className="text-xl font-semibold text-foreground">Personal access tokens</h1>
      <p className="mt-1 text-sm text-muted">
        Use a token as your password to clone and push over HTTPS.
      </p>
      <div className="mt-6">
        <TokenManager initialTokens={tokens} />
      </div>
    </div>
  );
}
