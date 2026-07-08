import { marked } from "marked";
import { Card } from "@heroui/react";
import { BookOpen, List, Pencil } from "lucide-react";

// NOTE: marked does not sanitize HTML; acceptable for operator-seeded repos (backlog).
export async function ReadmeCard({ source }: { source: string }) {
  const html = await marked.parse(source, { async: true });
  return (
    <Card className="overflow-hidden rounded-[var(--radius)] p-0">
      <div className="flex items-center justify-between border-b border-border px-4 py-3">
        <span className="flex items-center gap-2 text-sm font-semibold text-foreground">
          <BookOpen className="size-4" /> README
        </span>
        <span className="flex items-center gap-2 text-muted" aria-disabled="true" title="Not implemented yet">
          <List className="size-4" />
          <Pencil className="size-4" />
        </span>
      </div>
      <Card.Content
        className="prose max-w-none p-6 text-sm dark:prose-invert"
        dangerouslySetInnerHTML={{ __html: html }}
      />
    </Card>
  );
}
