"use client";

import { useState } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";

export function AccountMenu({ username }: { username: string }) {
  const router = useRouter();
  const [open, setOpen] = useState(false);

  const signOut = async () => {
    await fetch("/api/auth/logout", { method: "POST" });
    setOpen(false);
    router.push("/");
    router.refresh();
  };

  return (
    <div className="relative">
      <button
        type="button"
        onClick={() => setOpen((o) => !o)}
        className="flex size-8 items-center justify-center rounded-full bg-accent text-xs font-semibold text-accent-foreground uppercase"
        aria-label={`Account menu for ${username}`}
      >
        {username.slice(0, 2)}
      </button>
      {open ? (
        <>
          <div className="fixed inset-0 z-40" onClick={() => setOpen(false)} aria-hidden="true" />
          <div className="absolute right-0 z-50 mt-2 w-48 rounded-[var(--radius)] border border-border bg-surface p-1 shadow-lg">
            <div className="px-3 py-1.5 text-xs text-muted">
              Signed in as <span className="font-semibold text-foreground">{username}</span>
            </div>
            <Link
              href="/new"
              onClick={() => setOpen(false)}
              className="block rounded-md px-3 py-1.5 text-sm text-foreground hover:bg-surface-secondary"
            >
              New repository
            </Link>
            <Link
              href="/settings/tokens"
              onClick={() => setOpen(false)}
              className="block rounded-md px-3 py-1.5 text-sm text-foreground hover:bg-surface-secondary"
            >
              Access tokens
            </Link>
            <Link
              href="/settings/keys"
              onClick={() => setOpen(false)}
              className="block rounded-md px-3 py-1.5 text-sm text-foreground hover:bg-surface-secondary"
            >
              SSH keys
            </Link>
            <button
              type="button"
              onClick={signOut}
              className="block w-full rounded-md px-3 py-1.5 text-left text-sm text-foreground hover:bg-surface-secondary"
            >
              Sign out
            </button>
          </div>
        </>
      ) : null}
    </div>
  );
}
