"use client";

import { useState } from "react";
import type { TokenInfo } from "@/lib/api";

export function TokenManager({ initialTokens }: { initialTokens: TokenInfo[] }) {
  const [tokens, setTokens] = useState(initialTokens);
  const [name, setName] = useState("");
  const [created, setCreated] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const refresh = async () => {
    const res = await fetch("/api/tokens");
    if (res.ok) setTokens((await res.json()) as TokenInfo[]);
  };

  const create = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setError(null);
    setCreated(null);
    try {
      const res = await fetch("/api/tokens", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ name }),
      });
      if (res.ok) {
        const data = (await res.json()) as { token: string };
        setCreated(data.token);
        setName("");
        await refresh();
        return;
      }
      setError(res.status === 400 ? "Give the token a name." : "Could not create the token.");
    } catch {
      setError("Could not create the token.");
    } finally {
      setBusy(false);
    }
  };

  const revoke = async (id: number) => {
    await fetch(`/api/tokens/${id}`, { method: "DELETE" });
    await refresh();
  };

  const field =
    "w-full rounded-md border border-border bg-background px-3 py-2 text-sm text-foreground outline-none focus:border-accent";

  return (
    <div className="flex flex-col gap-6">
      <form onSubmit={create} className="flex flex-col gap-3 rounded-[var(--radius)] border border-border bg-surface p-4">
        <label className="flex flex-col gap-1 text-sm text-foreground">
          Token name
          <input value={name} onChange={(e) => setName(e.target.value)} placeholder="my laptop" className={field} required />
        </label>
        {error ? <p className="text-sm text-[var(--danger)]">{error}</p> : null}
        <button
          type="submit"
          disabled={busy}
          className="self-start rounded-md bg-accent px-4 py-2 text-sm font-semibold text-accent-foreground disabled:opacity-50"
        >
          {busy ? "Generating..." : "Generate token"}
        </button>
      </form>

      {created ? (
        <div className="rounded-[var(--radius)] border border-accent bg-surface p-4">
          <p className="text-sm text-foreground">
            Copy your new token now. You won&apos;t be able to see it again.
          </p>
          <code className="mt-2 block break-all rounded-md bg-background px-3 py-2 font-mono text-sm text-foreground">
            {created}
          </code>
          <p className="mt-2 text-xs text-muted">
            Use it as the password when git prompts (any username): <code>git push</code> to your repo over HTTPS.
          </p>
        </div>
      ) : null}

      <div className="rounded-[var(--radius)] border border-border bg-surface">
        {tokens.length === 0 ? (
          <p className="p-4 text-sm text-muted">No tokens yet.</p>
        ) : (
          <ul>
            {tokens.map((t) => (
              <li key={t.id} className="flex items-center justify-between border-b border-border px-4 py-3 last:border-b-0">
                <span className="text-sm text-foreground">{t.name}</span>
                <button
                  type="button"
                  onClick={() => revoke(t.id)}
                  className="rounded-md border border-border px-2 py-1 text-xs text-foreground hover:bg-surface-secondary"
                >
                  Revoke
                </button>
              </li>
            ))}
          </ul>
        )}
      </div>
    </div>
  );
}
