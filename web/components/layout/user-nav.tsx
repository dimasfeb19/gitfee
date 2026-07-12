import Link from "next/link";
import { currentUser, getSessionToken } from "@/lib/session";
import { AccountMenu } from "@/components/layout/account-menu";
import { InboxLink } from "@/components/layout/inbox-link";

export async function UserNav() {
  const user = await currentUser();
  if (!user) {
    return (
      <div className="flex items-center gap-2">
        <Link
          href="/login"
          className="rounded-md px-3 py-1.5 text-sm font-medium text-foreground hover:bg-surface-secondary"
        >
          Sign in
        </Link>
        <Link
          href="/register"
          className="rounded-md bg-accent px-3 py-1.5 text-sm font-semibold text-accent-foreground"
        >
          Sign up
        </Link>
      </div>
    );
  }
  const token = await getSessionToken();
  return (
    <div className="flex items-center gap-2">
      {token ? <InboxLink token={token} /> : null}
      <AccountMenu username={user.username} />
    </div>
  );
}
