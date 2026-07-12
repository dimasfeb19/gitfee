"use client";

import { useState } from "react";
import { useRouter } from "next/navigation";
import type { TransferOffer } from "@/lib/api";

export function TransferRepo({
  owner,
  repo,
  pending,
}: {
  owner: string;
  repo: string;
  pending: TransferOffer | null;
}) {
  const router = useRouter();
  const [to, setTo] = useState("");
  const [typed, setTyped] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const base = `/api/repos/${encodeURIComponent(owner)}/${encodeURIComponent(repo)}/transfer`;
  const armed = to.trim() !== "" && typed === repo && !busy;

  async function propose() {
    setBusy(true);
    setError(null);
    const res = await fetch(base, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ to: to.trim() }),
    });
    setBusy(false);
    if (!res.ok) {
      const data = (await res.json().catch(() => ({}))) as { error?: string };
      setError(messageFor(res.status, data.error, to.trim()));
      return;
    }
    setTo("");
    setTyped("");
    router.refresh();
  }

  async function cancel() {
    setBusy(true);
    setError(null);
    const res = await fetch(base, { method: "DELETE" });
    setBusy(false);
    if (!res.ok) {
      setError("Could not cancel that offer.");
      return;
    }
    router.refresh();
  }

  return (
    <div className="rounded-lg border border-danger/40 p-4">
      <h2 className="text-sm font-semibold text-foreground">Transfer ownership</h2>
      {pending ? (
        <>
          <p className="mt-1 text-sm text-muted">
            Offered to <span className="font-semibold text-foreground">{pending.to}</span>. Nothing
            changes until they accept.
          </p>
          {error ? <p className="mt-2 text-sm text-danger">{error}</p> : null}
          <button
            type="button"
            disabled={busy}
            onClick={() => void cancel()}
            className="mt-3 rounded-md border border-border px-3 py-2 text-sm font-medium text-foreground disabled:opacity-50"
          >
            {busy ? "Cancelling…" : "Cancel offer"}
          </button>
        </>
      ) : (
        <>
          <p className="mt-1 text-sm text-muted">
            The new owner must accept before anything changes. Type{" "}
            <span className="font-mono font-semibold text-foreground">{repo}</span> to confirm.
          </p>
          <input
            aria-label="New owner"
            value={to}
            onChange={(e) => setTo(e.target.value)}
            placeholder="New owner's username"
            className="mt-3 w-full rounded-md border border-border bg-background px-3 py-2 text-sm"
          />
          <input
            aria-label="Repository name"
            value={typed}
            onChange={(e) => setTyped(e.target.value)}
            className="mt-2 w-full rounded-md border border-border bg-background px-3 py-2 font-mono text-sm"
          />
          {error ? <p className="mt-2 text-sm text-danger">{error}</p> : null}
          <button
            type="button"
            disabled={!armed}
            onClick={() => void propose()}
            className="mt-3 rounded-md bg-danger px-3 py-2 text-sm font-medium text-danger-foreground disabled:opacity-50"
          >
            {busy ? "Transferring…" : "Transfer this repository"}
          </button>
        </>
      )}
    </div>
  );
}

// A name collision is deliberately not reported here. Propose cannot return it:
// telling the sender that the recipient owns a repo by that name would leak the
// existence of a private one. The recipient hears about it when they accept.
function messageFor(status: number, slug: string | undefined, to: string): string {
  if (slug === "user_not_found" || status === 404) return `There's no user named ${to}.`;
  if (slug === "already_the_owner") return "You already own this repository.";
  if (status === 401) return "Your session expired. Sign in again.";
  return "Could not offer this repository.";
}
