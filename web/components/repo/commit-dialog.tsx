"use client";

import { useState } from "react";
import { useRouter } from "next/navigation";

export function CommitDialog({
  open,
  onClose,
  owner,
  repo,
  refName,
  path,
  content,
  mode,
  baseSha,
  fromPath,
}: {
  open: boolean;
  onClose: () => void;
  owner: string;
  repo: string;
  refName: string;
  path: string;
  content: string;
  mode: "new" | "edit";
  baseSha?: string;
  fromPath?: string;
}) {
  const router = useRouter();
  const defaultMessage = `${mode === "new" ? "Create" : "Update"} ${path}`;
  const [message, setMessage] = useState(defaultMessage);
  const [description, setDescription] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  if (!open) return null;

  const submit = async () => {
    setBusy(true);
    setError(null);
    const subject = message.trim() || defaultMessage;
    const full = description.trim() ? `${subject}\n\n${description.trim()}` : subject;
    try {
      const res = await fetch("/api/commit", {
        method: "PUT",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ owner, repo, ref: refName, path, content, message: full, baseSha, fromPath }),
      });
      if (res.ok) {
        const data = (await res.json()) as { path: string };
        const dest = data.path.split("/").map(encodeURIComponent).join("/");
        router.push(`/${owner}/${repo}/blob/${encodeURIComponent(refName)}/${dest}`);
        return;
      }
      if (res.status === 401) {
        const next = encodeURIComponent(window.location.pathname);
        router.push(`/login?next=${next}`);
        return;
      }
      if (res.status === 403) {
        setError("You do not have write access to this repository.");
      } else if (res.status === 409) {
        setError(
          mode === "new"
            ? "A file already exists at that path."
            : "This file changed since you opened it. Reload and try again.",
        );
      } else {
        setError("Could not commit. Try again.");
      }
    } catch {
      setError("Could not commit. Try again.");
    } finally {
      setBusy(false);
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4"
      onClick={onClose}
    >
      <div
        className="w-full max-w-md rounded-[var(--radius)] border border-border bg-surface p-4 shadow-lg"
        onClick={(e) => e.stopPropagation()}
      >
        <h2 className="text-base font-semibold text-foreground">Commit changes</h2>
        <input
          value={message}
          onChange={(e) => setMessage(e.target.value)}
          placeholder="Commit message"
          className="mt-3 w-full rounded-md border border-border bg-background px-2 py-1.5 text-sm text-foreground outline-none focus:border-accent"
        />
        <textarea
          value={description}
          onChange={(e) => setDescription(e.target.value)}
          placeholder="Extended description (optional)"
          rows={3}
          className="mt-2 w-full resize-none rounded-md border border-border bg-background px-2 py-1.5 text-sm text-foreground outline-none focus:border-accent"
        />
        {error ? <p className="mt-2 text-sm text-[var(--danger)]">{error}</p> : null}
        <div className="mt-4 flex justify-end gap-2">
          <button
            type="button"
            onClick={onClose}
            className="rounded-md border border-border px-3 py-1.5 text-sm text-foreground hover:bg-surface-secondary"
          >
            Cancel
          </button>
          <button
            type="button"
            onClick={submit}
            disabled={busy}
            className="rounded-md bg-accent px-3 py-1.5 text-sm font-semibold text-accent-foreground disabled:opacity-50"
          >
            {busy ? "Committing..." : "Commit changes"}
          </button>
        </div>
      </div>
    </div>
  );
}
