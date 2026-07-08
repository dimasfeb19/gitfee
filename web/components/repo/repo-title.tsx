import { Book, Eye, GitFork, Pin, Star } from "lucide-react";
import { Button, Chip } from "@heroui/react";
import { repoHref } from "@/lib/utils";
import { Link } from "@heroui/react";

function ActionButton({ Icon, label, count }: { Icon: typeof Star; label: string; count?: number }) {
  return (
    <span title="Not implemented yet">
      <Button variant="outline" size="sm" isDisabled>
        <Icon className="size-4" /> {label}
        {typeof count === "number" ? <span className="text-muted">{count}</span> : null}
      </Button>
    </span>
  );
}

export function RepoTitle({ owner, repo, isPublic = true }: { owner: string; repo: string; isPublic?: boolean }) {
  return (
    <div className="flex flex-wrap items-center gap-3 px-4 py-4 sm:px-6 lg:px-8">
      <Book className="size-5 text-muted" />
      <Link href={repoHref(owner, repo)} className="text-xl font-semibold text-foreground">
        {owner}/{repo}
      </Link>
      {isPublic ? <Chip>Public</Chip> : <Chip color="warning">Private</Chip>}
      <div className="ml-auto flex flex-wrap items-center gap-2">
        <ActionButton Icon={Pin} label="Pin" />
        <ActionButton Icon={Eye} label="Watch" count={0} />
        <ActionButton Icon={GitFork} label="Fork" count={0} />
        <ActionButton Icon={Star} label="Star" count={0} />
      </div>
    </div>
  );
}
