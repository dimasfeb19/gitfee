"use client";

import { useEffect, useRef, useState } from "react";
import { loadEditorHighlight, type EditorHighlight } from "@/lib/shiki-editor";

// Escape for the plain-text layer shown before the highlighter finishes loading.
function escapeHtml(s: string): string {
  return s.replace(
    /[&<>]/g,
    (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;" })[c] ?? c,
  );
}

export function CodeEditorSurface({
  filename,
  content,
  onChange,
}: {
  filename: string;
  content: string;
  onChange: (v: string) => void;
}) {
  const [highlight, setHighlight] = useState<EditorHighlight | null>(null);
  const layerRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLTextAreaElement>(null);

  // Reload the highlighter when the file's language (extension) changes.
  useEffect(() => {
    let alive = true;
    loadEditorHighlight(filename).then((h) => {
      if (alive) setHighlight(() => h);
    });
    return () => {
      alive = false;
    };
  }, [filename]);

  const html = highlight
    ? highlight(content.length ? content : " ")
    : `<pre class="shiki"><code>${escapeHtml(content || " ")}</code></pre>`;

  const lineCount = Math.max(1, content.split("\n").length);
  const gutter = Array.from({ length: lineCount }, (_, i) => i + 1).join("\n");

  // Keep the highlight layer scrolled with the textarea so glyphs stay aligned.
  const syncScroll = () => {
    if (layerRef.current && inputRef.current) {
      layerRef.current.scrollTop = inputRef.current.scrollTop;
      layerRef.current.scrollLeft = inputRef.current.scrollLeft;
    }
  };

  return (
    <div className="code-editor flex overflow-hidden">
      <div className="code-editor-gutter shrink-0" aria-hidden>
        {gutter}
      </div>
      <div className="relative min-w-0 flex-1">
        <div
          ref={layerRef}
          className="code-editor-layer"
          aria-hidden
          dangerouslySetInnerHTML={{ __html: html }}
        />
        <textarea
          ref={inputRef}
          className="code-editor-input"
          value={content}
          spellCheck={false}
          onChange={(e) => onChange(e.target.value)}
          onScroll={syncScroll}
          placeholder="Enter file contents here"
        />
      </div>
    </div>
  );
}
