"use client";

import { useState } from "react";
import { useRouter, useSearchParams } from "next/navigation";

function safeNext(next: string | null): string {
  return next && next.startsWith("/") && !/^\/[/\\]/.test(next) ? next : "/";
}

export function RegisterForm() {
  const router = useRouter();
  const next = safeNext(useSearchParams().get("next"));
  const [username, setUsername] = useState("");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      const res = await fetch("/api/auth/register", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ username, email, password }),
      });
      if (res.ok) {
        router.push(next);
        router.refresh();
        return;
      }
      if (res.status === 409) setError("That username is already taken.");
      else if (res.status === 400)
        setError("Username must be 1-39 letters, digits or hyphens; password cannot be empty.");
      else setError("Could not create the account. Try again.");
    } catch {
      setError("Could not create the account. Try again.");
    } finally {
      setBusy(false);
    }
  };

  const field =
    "w-full rounded-md border border-border bg-background px-3 py-2 text-sm text-foreground outline-none focus:border-accent";

  return (
    <form onSubmit={submit} className="flex flex-col gap-3">
      <label className="flex flex-col gap-1 text-sm text-foreground">
        Username
        <input
          value={username}
          onChange={(e) => setUsername(e.target.value)}
          autoComplete="username"
          className={field}
          required
        />
      </label>
      <label className="flex flex-col gap-1 text-sm text-foreground">
        Email
        <input
          type="email"
          value={email}
          onChange={(e) => setEmail(e.target.value)}
          autoComplete="email"
          className={field}
          required
        />
      </label>
      <label className="flex flex-col gap-1 text-sm text-foreground">
        Password
        <input
          type="password"
          value={password}
          onChange={(e) => setPassword(e.target.value)}
          autoComplete="new-password"
          className={field}
          required
        />
      </label>
      {error ? <p className="text-sm text-[var(--danger)]">{error}</p> : null}
      <button
        type="submit"
        disabled={busy}
        className="mt-1 rounded-md bg-accent px-3 py-2 text-sm font-semibold text-accent-foreground disabled:opacity-50"
      >
        {busy ? "Creating account..." : "Create account"}
      </button>
    </form>
  );
}
