"use client";

// This file REPLACES the root layout when it fires, so it inherits nothing from
// it - not the stylesheet, and not Providers. Hence the explicit css import and
// a plain button rather than HeroUI's: the one page whose job is to work when
// everything else is broken cannot depend on the things that broke.
import "./globals.css";

export default function GlobalError({ reset }: { error: Error & { digest?: string }; reset: () => void }) {
  // Nothing the root layout does can fail except calling the API, so a failure
  // here means the server did not answer. Next redacts server error messages in
  // production, so this cannot branch on the error - it does not need to: which
  // boundary fired is the diagnosis.
  //
  // Caveat: the root layout only calls the API for a SIGNED-IN visitor
  // (currentUser() returns null without a request when there is no cookie), so
  // an anonymous visitor hitting an outage lands in app/error.tsx instead, with
  // its generic copy. Both are handled; only this one can name the cause.
  return (
    <html lang="en">
      <body className="bg-background text-foreground flex min-h-screen items-center justify-center">
        <div className="rounded-xl border border-border bg-surface px-6 py-10 text-center">
          <p className="text-foreground">Can&apos;t reach gitfee</p>
          <p className="mt-1 text-sm text-muted">The server isn&apos;t responding.</p>
          <button
            type="button"
            onClick={() => reset()}
            className="mt-4 rounded-md border border-border px-3 py-2 text-sm font-medium text-foreground"
          >
            Try again
          </button>
        </div>
      </body>
    </html>
  );
}
