import { redirect } from "next/navigation";
import type { Metadata } from "next";
import { currentUser, getSessionToken } from "@/lib/session";
import { listTransfers } from "@/lib/api";
import { TransferInbox } from "@/components/transfers/transfer-inbox";

export const metadata: Metadata = { title: "Transfers | Gitfee" };

export default async function TransfersPage() {
  const user = await currentUser();
  if (!user) redirect("/login?next=/transfers");
  const token = await getSessionToken();
  const offers = token ? await listTransfers(token) : [];
  return (
    <div className="mx-auto w-full max-w-2xl py-10">
      <h1 className="text-xl font-semibold text-foreground">Transfers</h1>
      <p className="mt-1 text-sm text-muted">
        Repositories other people have offered to hand over to you.
      </p>
      <div className="mt-6">
        <TransferInbox username={user.username} offers={offers} />
      </div>
    </div>
  );
}
