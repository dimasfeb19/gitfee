import { FileMinus, FilePen, FilePlus, FileSymlink } from "lucide-react";
import type { DiffStatus } from "@/lib/api";

/** Small colored file icon indicating a file's diff status. */
export function DiffStatusIcon({ status }: { status: DiffStatus }) {
  const map = {
    added: { Icon: FilePlus, cls: "text-[var(--diff-add-fg)]", label: "Added" },
    deleted: { Icon: FileMinus, cls: "text-[var(--diff-del-fg)]", label: "Deleted" },
    renamed: { Icon: FileSymlink, cls: "text-muted", label: "Renamed" },
    modified: { Icon: FilePen, cls: "text-muted", label: "Modified" },
  } as const;
  const { Icon, cls, label } = map[status];
  return <Icon className={`size-4 shrink-0 ${cls}`} aria-label={label} />;
}
