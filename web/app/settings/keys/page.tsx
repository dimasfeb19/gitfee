import { redirect } from "next/navigation";
import type { Metadata } from "next";
import { currentUser, getSessionToken } from "@/lib/session";
import { listKeys } from "@/lib/api";
import { KeyManager } from "@/components/settings/key-manager";

export const metadata: Metadata = { title: "SSH keys | Gitfee" };

export default async function KeysPage() {
  const user = await currentUser();
  if (!user) redirect("/login?next=/settings/keys");
  const session = await getSessionToken();
  const keys = session ? await listKeys(session) : [];
  return (
    <div className="mx-auto w-full max-w-2xl py-10">
      <h1 className="text-xl font-semibold text-foreground">SSH keys</h1>
      <p className="mt-1 text-sm text-muted">Add a public key to clone and push over SSH.</p>
      <div className="mt-6">
        <KeyManager initialKeys={keys} />
      </div>
    </div>
  );
}
