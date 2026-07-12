import Link from "next/link";
import { Inbox } from "lucide-react";
import { listTransfers } from "@/lib/api";

export async function InboxLink({ token }: { token: string }) {
  const count = (await listTransfers(token)).length;
  return (
    <Link
      href="/transfers"
      aria-label={count > 0 ? `Transfers (${count} pending)` : "Transfers"}
      className="relative flex size-8 items-center justify-center rounded-md text-muted hover:bg-surface-secondary hover:text-foreground"
    >
      <Inbox className="size-5" aria-hidden="true" />
      {count > 0 ? (
        <span className="absolute -top-0.5 -right-0.5 flex min-w-4 items-center justify-center rounded-full bg-accent px-1 text-[10px] font-semibold text-accent-foreground">
          {count}
        </span>
      ) : null}
    </Link>
  );
}
