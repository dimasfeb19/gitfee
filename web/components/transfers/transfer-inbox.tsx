"use client";

import { useState } from "react";
import { useRouter } from "next/navigation";
import type { PendingTransfer } from "@/lib/api";

export function TransferInbox({
  username,
  offers,
}: {
  username: string;
  offers: PendingTransfer[];
}) {
  const router = useRouter();
  const [busy, setBusy] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);

  async function accept(offer: PendingTransfer) {
    setBusy(offer.repo_id);
    setError(null);
    const res = await fetch(`/api/transfers/${offer.repo_id}/accept`, { method: "POST" });
    if (res.status === 204) {
      // The repo is in our namespace now, under the same name.
      router.push(`/${encodeURIComponent(username)}/${encodeURIComponent(offer.name)}`);
      router.refresh();
      return;
    }
    setBusy(null);
    const data = (await res.json().catch(() => ({}))) as { error?: string };
    setError(messageFor(res.status, data.error, offer.name));
    // The owner cancelled while we were looking at it; drop the stale card.
    if (res.status === 404) router.refresh();
  }

  async function decline(offer: PendingTransfer) {
    setBusy(offer.repo_id);
    setError(null);
    const res = await fetch(`/api/transfers/${offer.repo_id}`, { method: "DELETE" });
    setBusy(null);
    if (!res.ok && res.status !== 404) {
      setError("Could not decline that offer.");
      return;
    }
    router.refresh();
  }

  if (offers.length === 0) {
    return <p className="text-sm text-muted">No pending transfers.</p>;
  }

  return (
    <div className="space-y-3">
      {error ? <p className="text-sm text-danger">{error}</p> : null}
      <ul className="divide-y divide-border rounded-md border border-border">
        {offers.map((o) => (
          <li key={o.repo_id} className="flex items-center justify-between gap-4 px-4 py-3">
            <span className="min-w-0 text-sm text-foreground">
              <span className="font-semibold">{o.owner}</span> wants to transfer{" "}
              <span className="font-mono">
                {o.owner}/{o.name}
              </span>{" "}
              to you.
            </span>
            <div className="flex shrink-0 items-center gap-3">
              <button
                type="button"
                disabled={busy === o.repo_id}
                onClick={() => void accept(o)}
                className="rounded-md bg-accent px-3 py-1.5 text-sm font-medium text-accent-foreground disabled:opacity-50"
              >
                Accept
              </button>
              <button
                type="button"
                disabled={busy === o.repo_id}
                onClick={() => void decline(o)}
                className="text-sm text-danger hover:underline disabled:opacity-50"
              >
                Decline
              </button>
            </div>
          </li>
        ))}
      </ul>
    </div>
  );
}

function messageFor(status: number, slug: string | undefined, name: string): string {
  if (slug === "no_such_transfer" || status === 404) return "That offer is no longer available.";
  if (slug === "name_taken") {
    return `You already have a repository named ${name}. Rename it, then accept.`;
  }
  if (status === 401) return "Your session expired. Sign in again.";
  return "Could not accept that offer.";
}
