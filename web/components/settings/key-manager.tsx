"use client";

import { useState } from "react";
import type { KeyInfo } from "@/lib/api";

export function KeyManager({ initialKeys }: { initialKeys: KeyInfo[] }) {
  const [keys, setKeys] = useState(initialKeys);
  const [name, setName] = useState("");
  const [key, setKey] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const refresh = async () => {
    const res = await fetch("/api/keys");
    if (res.ok) setKeys((await res.json()) as KeyInfo[]);
  };

  const add = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      const res = await fetch("/api/keys", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ name, key }),
      });
      if (res.ok) {
        setName("");
        setKey("");
        await refresh();
        return;
      }
      if (res.status === 400) setError("That doesn't look like a valid public key.");
      else if (res.status === 409) setError("That key is already registered.");
      else setError("Could not add the key.");
    } catch {
      setError("Could not add the key.");
    } finally {
      setBusy(false);
    }
  };

  const revoke = async (id: number) => {
    await fetch(`/api/keys/${id}`, { method: "DELETE" });
    await refresh();
  };

  const field =
    "w-full rounded-md border border-border bg-background px-3 py-2 text-sm text-foreground outline-none focus:border-accent";

  return (
    <div className="flex flex-col gap-6">
      <form onSubmit={add} className="flex flex-col gap-3 rounded-[var(--radius)] border border-border bg-surface p-4">
        <label className="flex flex-col gap-1 text-sm text-foreground">
          Title
          <input value={name} onChange={(e) => setName(e.target.value)} placeholder="my laptop" className={field} required />
        </label>
        <label className="flex flex-col gap-1 text-sm text-foreground">
          Public key
          <textarea
            value={key}
            onChange={(e) => setKey(e.target.value)}
            placeholder="ssh-ed25519 AAAA..."
            rows={4}
            className={`${field} font-mono`}
            required
          />
        </label>
        {error ? <p className="text-sm text-[var(--danger)]">{error}</p> : null}
        <button
          type="submit"
          disabled={busy}
          className="self-start rounded-md bg-accent px-4 py-2 text-sm font-semibold text-accent-foreground disabled:opacity-50"
        >
          {busy ? "Adding..." : "Add key"}
        </button>
      </form>

      <div className="rounded-[var(--radius)] border border-border bg-surface">
        {keys.length === 0 ? (
          <p className="p-4 text-sm text-muted">No keys yet.</p>
        ) : (
          <ul>
            {keys.map((k) => (
              <li key={k.id} className="flex items-center justify-between border-b border-border px-4 py-3 last:border-b-0">
                <span className="flex flex-col">
                  <span className="text-sm text-foreground">{k.name}</span>
                  <span className="font-mono text-xs text-muted">{k.algo} {k.fingerprint}</span>
                </span>
                <button
                  type="button"
                  onClick={() => revoke(k.id)}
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
