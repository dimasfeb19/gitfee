"use client";

import { useState } from "react";
import { useRouter } from "next/navigation";
import type { GrantableRole, Collaborator } from "@/lib/api";

const ROLES: GrantableRole[] = ["read", "write", "admin"];

export function CollaboratorManager({
  owner,
  repo,
  initial,
}: {
  owner: string;
  repo: string;
  initial: Collaborator[];
}) {
  const router = useRouter();
  const [username, setUsername] = useState("");
  const [role, setRole] = useState<GrantableRole>("read");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const base = `/api/repos/${encodeURIComponent(owner)}/${encodeURIComponent(repo)}/collaborators`;

  async function grant(name: string, next: GrantableRole) {
    setBusy(true);
    setError(null);
    const res = await fetch(`${base}/${encodeURIComponent(name)}`, {
      method: "PUT",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ role: next }),
    });
    setBusy(false);
    if (!res.ok) {
      const data = (await res.json().catch(() => ({}))) as { error?: string };
      setError(messageFor(res.status, data.error));
      return;
    }
    setUsername("");
    router.refresh();
  }

  async function revoke(name: string) {
    setBusy(true);
    setError(null);
    const res = await fetch(`${base}/${encodeURIComponent(name)}`, { method: "DELETE" });
    setBusy(false);
    if (!res.ok) {
      setError("Could not remove that collaborator.");
      return;
    }
    router.refresh();
  }

  return (
    <div className="space-y-6">
      <form
        onSubmit={(e: React.FormEvent) => {
          e.preventDefault();
          if (username.trim()) void grant(username.trim(), role);
        }}
        className="flex gap-2"
      >
        <input
          value={username}
          onChange={(e) => setUsername(e.target.value)}
          placeholder="Username"
          className="flex-1 rounded-md border border-border bg-transparent px-3 py-2 text-sm text-foreground"
        />
        <select
          value={role}
          onChange={(e) => setRole(e.target.value as GrantableRole)}
          className="rounded-md border border-border bg-transparent px-3 py-2 text-sm text-foreground"
        >
          {ROLES.map((r) => (
            <option key={r} value={r}>{r}</option>
          ))}
        </select>
        <button
          type="submit"
          disabled={busy || !username.trim()}
          className="rounded-md bg-accent px-3 py-2 text-sm font-medium text-accent-foreground disabled:opacity-50"
        >
          Add
        </button>
      </form>

      {error ? <p className="text-sm text-danger">{error}</p> : null}

      {initial.length === 0 ? (
        <p className="text-sm text-muted">No collaborators yet.</p>
      ) : (
        <ul className="divide-y divide-border rounded-md border border-border">
          {initial.map((c) => (
            <li key={c.username} className="flex items-center justify-between px-4 py-3">
              <span className="text-sm text-foreground">{c.username}</span>
              <div className="flex items-center gap-3">
                <select
                  value={c.role}
                  disabled={busy}
                  onChange={(e) => void grant(c.username, e.target.value as GrantableRole)}
                  className="rounded-md border border-border bg-transparent px-2 py-1 text-sm text-foreground"
                >
                  {ROLES.map((r) => (
                    <option key={r} value={r}>{r}</option>
                  ))}
                </select>
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => void revoke(c.username)}
                  className="text-sm text-danger hover:underline disabled:opacity-50"
                >
                  Remove
                </button>
              </div>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

function messageFor(status: number, slug?: string): string {
  if (slug === "owner_is_collaborator") return "The owner already has full access.";
  if (slug === "user_not_found" || status === 404) return "No such user.";
  if (slug === "invalid_role") return "Pick read, write, or admin.";
  if (status === 401) return "Your session expired. Sign in again.";
  if (status === 403) return "You may not manage this repository.";
  return "Could not grant that role.";
}
