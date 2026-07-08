import { Avatar } from "@heroui/react";
import { Activity, Book, Eye, GitFork, Package, Star, Tag } from "lucide-react";
import { initials } from "@/lib/utils";

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <div className="py-4">
      <h2 className="mb-2 text-sm font-semibold text-foreground">{title}</h2>
      {children}
    </div>
  );
}

export function AboutSidebar({ contributors }: { contributors: string[] }) {
  return (
    <aside className="flex flex-col divide-y divide-border">
      <Section title="About">
        <p className="text-sm text-muted">No description provided.</p>
        <div className="mt-3 flex flex-col gap-2 text-sm text-muted">
          <span className="flex items-center gap-2" title="Not implemented yet">
            <Book className="size-4" /> Readme
          </span>
          <span className="flex items-center gap-2" title="Not implemented yet">
            <Activity className="size-4" /> Activity
          </span>
          <span className="flex items-center gap-2" title="Not implemented yet">
            <Star className="size-4" /> 0 stars
          </span>
          <span className="flex items-center gap-2" title="Not implemented yet">
            <Eye className="size-4" /> 0 watching
          </span>
          <span className="flex items-center gap-2" title="Not implemented yet">
            <GitFork className="size-4" /> 0 forks
          </span>
        </div>
      </Section>
      <Section title="Releases">
        <p className="flex items-center gap-2 text-sm text-muted">
          <Tag className="size-4" /> No releases published
        </p>
      </Section>
      <Section title="Packages">
        <p className="flex items-center gap-2 text-sm text-muted">
          <Package className="size-4" /> No packages published
        </p>
      </Section>
      <Section title="Languages">
        <p className="text-sm text-muted">Not available yet.</p>
      </Section>
      {contributors.length > 0 ? (
        <Section title={`Contributors ${contributors.length}`}>
          <div className="flex flex-wrap gap-2">
            {contributors.map((name) => (
              <Avatar key={name} className="size-8" title={name}>
                <Avatar.Fallback>{initials(name)}</Avatar.Fallback>
              </Avatar>
            ))}
          </div>
        </Section>
      ) : null}
    </aside>
  );
}
