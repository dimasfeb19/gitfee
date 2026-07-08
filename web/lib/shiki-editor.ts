import {
  getSingletonHighlighter,
  type BundledLanguage,
  type Highlighter,
} from "shiki";
import { langFromName } from "@/lib/utils";

const THEMES = { light: "light-plus", dark: "dark-plus" } as const;

/** Render code to highlighted HTML synchronously, for one preloaded language. */
export type EditorHighlight = (code: string) => string;

/**
 * Load the shared highlighter for this file's language (once), then hand back a
 * synchronous render function. `codeToHtml` is sync after the grammar+themes are
 * loaded, so it can run on every keystroke. Unknown extensions fall back to plain
 * text.
 */
export async function loadEditorHighlight(
  filename: string,
): Promise<EditorHighlight> {
  const lang = langFromName(filename);
  const hl: Highlighter = await getSingletonHighlighter({
    themes: ["light-plus", "dark-plus"],
    langs: lang === "text" ? [] : [lang as BundledLanguage],
  });
  if (lang !== "text" && !hl.getLoadedLanguages().includes(lang)) {
    await hl.loadLanguage(lang as BundledLanguage);
  }
  return (code) =>
    hl.codeToHtml(code, { lang, themes: THEMES, defaultColor: false });
}
