"use client";

import { useState } from "react";
import { useRouter } from "next/navigation";

export function DeleteRepo({ owner, repo }: { owner: string; repo: string }) {
  const router = useRouter();
  const [typed, setTyped] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const armed = typed === repo && !busy;

  async function onDelete() {
    setBusy(true);
    setError(null);
    const res = await fetch(`/api/repos/${encodeURIComponent(owner)}/${encodeURIComponent(repo)}`, {
      method: "DELETE",
    });
    if (res.status === 204) {
      router.push("/");
      router.refresh();
      return;
    }
    setBusy(false);
    setError("Could not delete this repository.");
  }

  return (
    <div className="rounded-lg border border-danger/40 p-4">
      <h2 className="text-sm font-semibold text-foreground">Delete this repository</h2>
      <p className="mt-1 text-sm text-muted">
        This cannot be undone. The repository, its history, and its collaborator list are removed.
        Type <span className="font-mono font-semibold text-foreground">{repo}</span> to confirm.
      </p>
      <input
        aria-label="Repository name"
        value={typed}
        onChange={(e) => setTyped(e.target.value)}
        className="mt-3 w-full rounded-md border border-border bg-background px-3 py-2 font-mono text-sm"
      />
      {error ? <p className="mt-2 text-sm text-danger">{error}</p> : null}
      <button
        type="button"
        disabled={!armed}
        onClick={onDelete}
        className="mt-3 rounded-md bg-danger px-3 py-2 text-sm font-medium text-danger-foreground disabled:opacity-50"
      >
        {busy ? "Deleting…" : "Delete this repository"}
      </button>
    </div>
  );
}
