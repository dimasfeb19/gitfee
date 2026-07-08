"use client";

import { Button } from "@heroui/react";

export default function RepoError({
  error,
  reset,
}: {
  error: Error & { digest?: string };
  reset: () => void;
}) {
  return (
    <div className="rounded-xl border border-border bg-surface px-4 py-8 text-center">
      <p className="text-foreground">Something went wrong</p>
      <p className="mt-1 text-sm text-muted">
        We couldn&apos;t load this page. Please try again.
      </p>
      {error.digest ? (
        <p className="mt-1 font-mono text-xs text-muted">ref: {error.digest}</p>
      ) : null}
      <Button className="mt-4" size="sm" onPress={() => reset()}>
        Try again
      </Button>
    </div>
  );
}
