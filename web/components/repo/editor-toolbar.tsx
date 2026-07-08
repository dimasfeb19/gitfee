"use client";

export type EditorTab = "edit" | "preview";

function EditorSelect({
  label,
  defaultValue,
  options,
}: {
  label: string;
  defaultValue: string;
  options: [string, string][];
}) {
  return (
    <select
      aria-label={label}
      defaultValue={defaultValue}
      title="Not implemented yet"
      className="rounded-md border border-border bg-surface-secondary px-2 py-1 text-sm text-foreground"
    >
      {options.map(([value, text]) => (
        <option key={value} value={value}>
          {text}
        </option>
      ))}
    </select>
  );
}

export function EditorToolbar({
  tab,
  onTab,
  indentDefault = "2",
}: {
  tab: EditorTab;
  onTab: (t: EditorTab) => void;
  indentDefault?: string;
}) {
  return (
    <div className="flex w-full flex-wrap items-center justify-between gap-3">
      <div className="flex items-center overflow-hidden rounded-md border border-border">
        {(["edit", "preview"] as const).map((t) => (
          <button
            key={t}
            type="button"
            onClick={() => onTab(t)}
            className={
              tab === t
                ? "bg-surface-secondary px-3 py-1 text-sm font-medium text-foreground"
                : "px-3 py-1 text-sm text-muted hover:text-foreground"
            }
          >
            {t === "edit" ? "Edit" : "Preview"}
          </button>
        ))}
      </div>
      <div className="flex items-center gap-2">
        <EditorSelect
          label="Indent style"
          defaultValue="spaces"
          options={[
            ["spaces", "Spaces"],
            ["tabs", "Tabs"],
          ]}
        />
        <EditorSelect
          label="Indent size"
          defaultValue={indentDefault}
          options={[
            ["2", "2"],
            ["4", "4"],
            ["8", "8"],
          ]}
        />
        <EditorSelect
          label="Line wrap"
          defaultValue="nowrap"
          options={[
            ["nowrap", "No wrap"],
            ["wrap", "Soft wrap"],
          ]}
        />
      </div>
    </div>
  );
}
