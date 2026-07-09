import { redirect } from "next/navigation";
import type { Metadata } from "next";
import { currentUser } from "@/lib/session";
import { NewRepoForm } from "@/components/repo/new-repo-form";

export const metadata: Metadata = { title: "New repository | Gitfee" };

export default async function NewRepoPage() {
  const user = await currentUser();
  if (!user) redirect("/login?next=/new");
  return (
    <div className="mx-auto w-full max-w-2xl py-10">
      <h1 className="text-xl font-semibold text-foreground">Create a new repository</h1>
      <p className="mt-1 text-sm text-muted">
        A repository contains all project files and their revision history.
      </p>
      <div className="mt-6 rounded-[var(--radius)] border border-border bg-surface p-6">
        <NewRepoForm owner={user.username} />
      </div>
    </div>
  );
}
