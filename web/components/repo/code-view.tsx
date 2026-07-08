import { codeToHtml } from "shiki";
import { langFromName } from "@/lib/utils";

export async function CodeView({
  content,
  filename,
}: {
  content: string;
  filename: string;
}) {
  const html = await codeToHtml(content, {
    lang: langFromName(filename),
    themes: { light: "light-plus", dark: "dark-plus" },
    defaultColor: false,
  });
  // Line numbers are rendered by CSS counters on `.shiki .line` (see globals.css),
  // so they stay out of text selection / copy.
  return (
    <div
      className="shiki-view"
      dangerouslySetInnerHTML={{ __html: html }}
    />
  );
}
