"use client";

import { useEffect, useState } from "react";
import type { TreeEntry } from "@/lib/api";
import { refHref, repoHref } from "@/lib/utils";
import { TreeExplorer } from "@/components/repo/tree-explorer";
import { EditorHeader } from "@/components/repo/editor-header";
import { EditorToolbar, type EditorTab } from "@/components/repo/editor-toolbar";
import { CodeEditorSurface } from "@/components/repo/code-editor-surface";
import { CommitDialog } from "@/components/repo/commit-dialog";

type FileEditorProps = {
  mode: "new" | "edit";
  owner: string;
  repo: string;
  refName: string;
  /** new: target directory; edit: the file's parent directory. "" at root. */
  baseDir: string;
  initialFilename: string;
  initialContent: string;
  // edit-only, for the Files sidebar:
  branches?: string[];
  tags?: string[];
  rootEntries?: TreeEntry[];
  currentPath?: string;
  initialCollapsed?: boolean;
  initialSha?: string;
};

const joinPath = (...parts: string[]) =>
  parts
    .flatMap((p) => p.split("/"))
    .filter(Boolean)
    .join("/");

export function FileEditor(props: FileEditorProps) {
  const { mode, owner, repo, refName, baseDir } = props;
  const [filename, setFilename] = useState(props.initialFilename);
  const [content, setContent] = useState(props.initialContent);
  const [tab, setTab] = useState<EditorTab>("edit");
  const [commitOpen, setCommitOpen] = useState(false);

  // The name input may itself carry directory segments (typing `src/foo`); split
  // them off so the title/breadcrumb reflect the effective location.
  const nameSegs = filename.split("/").filter(Boolean);
  const typedDir = nameSegs.slice(0, -1).join("/");
  const effectiveDir = joinPath(baseDir, typedDir);
  const filePath = joinPath(baseDir, filename);

  useEffect(() => {
    document.title =
      mode === "new"
        ? `New File at ${effectiveDir || "/"} · ${owner}/${repo}`
        : `Editing ${repo}/${filePath} at ${refName} · ${owner}/${repo}`;
  }, [mode, effectiveDir, filePath, owner, repo, refName]);

  const dirSegments = effectiveDir ? effectiveDir.split("/") : [];
  const cancelHref =
    mode === "edit"
      ? refHref("blob", owner, repo, refName, joinPath(baseDir, props.initialFilename))
      : baseDir
        ? refHref("tree", owner, repo, refName, baseDir)
        : repoHref(owner, repo);

  const header = (
    <EditorHeader
      owner={owner}
      repo={repo}
      refName={refName}
      dirSegments={dirSegments}
      filename={filename}
      onFilename={setFilename}
      cancelHref={cancelHref}
      onCommit={() => setCommitOpen(true)}
      commitDisabled={!filename.trim()}
    />
  );
  const toolbar = (
    <EditorToolbar tab={tab} onTab={setTab} indentDefault={mode === "edit" ? "4" : "2"} />
  );
  const body =
    tab === "edit" ? (
      <CodeEditorSurface filename={filename || "file.txt"} content={content} onChange={setContent} />
    ) : (
      <div className="p-6 text-sm text-muted">Preview is not available.</div>
    );
  const editorPane = (
    <div className="flex flex-col overflow-hidden rounded-[var(--radius)] border border-border">
      <div className="border-b border-border px-3 py-2">{toolbar}</div>
      {body}
      <p className="border-t border-border px-3 py-2 text-xs text-muted">
        Use <Kbd>Control</Kbd> <Kbd>Shift</Kbd> <Kbd>m</Kbd> to toggle the{" "}
        <Kbd>tab</Kbd> key moving focus. Alternatively, use <Kbd>esc</Kbd> then{" "}
        <Kbd>tab</Kbd> to move to the next interactive element on the page.
      </p>
    </div>
  );

  if (mode === "edit") {
    return (
      <div className="flex flex-col gap-4">
        {header}
        <TreeExplorer
          owner={owner}
          repo={repo}
          refName={refName}
          branches={props.branches ?? []}
          tags={props.tags ?? []}
          rootEntries={props.rootEntries ?? []}
          currentPath={props.currentPath ?? ""}
          initialCollapsed={props.initialCollapsed ?? false}
          breadcrumb={null}
          actions={null}
        >
          {editorPane}
        </TreeExplorer>
        <CommitDialog
          open={commitOpen}
          onClose={() => setCommitOpen(false)}
          owner={owner}
          repo={repo}
          refName={refName}
          path={filePath}
          content={content}
          mode={mode}
          baseSha={props.initialSha}
          fromPath={joinPath(baseDir, props.initialFilename)}
        />
      </div>
    );
  }

  return (
    <div className="flex flex-col gap-4">
      {header}
      {editorPane}
      <CommitDialog
        open={commitOpen}
        onClose={() => setCommitOpen(false)}
        owner={owner}
        repo={repo}
        refName={refName}
        path={filePath}
        content={content}
        mode={mode}
        baseSha={undefined}
        fromPath={undefined}
      />
    </div>
  );
}

function Kbd({ children }: { children: React.ReactNode }) {
  return (
    <kbd className="rounded border border-border bg-surface-secondary px-1 py-0.5 font-mono text-[0.7rem] text-foreground">
      {children}
    </kbd>
  );
}
