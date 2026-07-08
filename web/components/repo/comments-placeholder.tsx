import { Avatar } from "@heroui/react";
import { Bell, Lock } from "lucide-react";

export function CommentsPlaceholder() {
  return (
    <div className="flex flex-col gap-3">
      <div className="flex items-center justify-between">
        <h2 className="text-base font-semibold text-foreground">
          Comments <span className="text-muted">0</span>
        </h2>
        <span aria-disabled="true" title="Not implemented yet" className="flex items-center gap-1.5 text-sm text-muted">
          <Lock className="size-4" /> Lock conversation
        </span>
      </div>
      <div className="flex items-center gap-2 rounded-[var(--radius)] border border-border p-3">
        <Avatar className="size-6">
          <Avatar.Fallback>?</Avatar.Fallback>
        </Avatar>
        <span aria-disabled="true" title="Not implemented yet" className="flex-1 text-sm text-muted">
          Comment
        </span>
      </div>
      <div className="flex items-center gap-2 rounded-[var(--radius)] border border-border px-3 py-2 text-sm text-muted">
        <Bell className="size-4" /> <b className="text-foreground">Subscribe</b>
        <span>You are not receiving notifications from this thread.</span>
      </div>
    </div>
  );
}
