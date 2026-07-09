"use client";

import { useState } from "react";
import { useRouter } from "next/navigation";

export function NewRepoForm({ owner }: { owner: string }) {
  const router = useRouter();
  const [name, setName] = useState("");
  const [visibility, setVisibility] = useState("public");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      const res = await fetch("/api/repos", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ name, visibility }),
      });
      if (res.ok) {
        const data = (await res.json()) as { owner: string; name: string };
        router.push(`/${encodeURIComponent(data.owner)}/${encodeURIComponent(data.name)}`);
        router.refresh();
        return;
      }
      if (res.status === 409) setError("You already have a repository with that name.");
      else if (res.status === 400)
        setError("Repository name must be 1-39 letters, digits or hyphens.");
      else if (res.status === 401) {
        router.push("/login?next=/new");
        return;
      } else setError("Could not create the repository. Try again.");
    } catch {
      setError("Could not create the repository. Try again.");
    } finally {
      setBusy(false);
    }
  };

  const field =
    "w-full rounded-md border border-border bg-background px-3 py-2 text-sm text-foreground outline-none focus:border-accent";

  return (
    <form onSubmit={submit} className="flex flex-col gap-4">
      <label className="flex flex-col gap-1 text-sm text-foreground">
        Repository name
        <div className="flex items-center gap-2">
          <span className="text-sm text-muted">{owner} /</span>
          <input
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder="my-project"
            className={field}
            required
          />
        </div>
      </label>
      <label className="flex flex-col gap-1 text-sm text-foreground">
        Visibility
        <select value={visibility} onChange={(e) => setVisibility(e.target.value)} className={field}>
          <option value="public">Public</option>
          <option value="private">Private</option>
        </select>
        <span className="text-xs text-muted">Visibility is recorded but not yet enforced on reads.</span>
      </label>
      {error ? <p className="text-sm text-[var(--danger)]">{error}</p> : null}
      <button
        type="submit"
        disabled={busy}
        className="self-start rounded-md bg-accent px-4 py-2 text-sm font-semibold text-accent-foreground disabled:opacity-50"
      >
        {busy ? "Creating..." : "Create repository"}
      </button>
    </form>
  );
}
