"use client";

import { Button } from "@heroui/react";

export default function GlobalError({ reset }: { error: Error & { digest?: string }; reset: () => void }) {
  // The only thing the root layout does that can fail is call the API, so a
  // failure here means the server did not answer. Next redacts server error
  // messages in production, so this cannot branch on the error - it does not
  // need to: which boundary fired is the diagnosis.
  return (
    <html lang="en">
      <body className="bg-background text-foreground flex min-h-screen items-center justify-center">
        <div className="rounded-xl border border-border bg-surface px-6 py-10 text-center">
          <p className="text-foreground">Can&apos;t reach gitfee</p>
          <p className="mt-1 text-sm text-muted">The server isn&apos;t responding.</p>
          <Button className="mt-4" size="sm" onPress={() => reset()}>
            Try again
          </Button>
        </div>
      </body>
    </html>
  );
}
