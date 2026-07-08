const BASE = process.env.GITFEE_API_URL ?? "http://127.0.0.1:8080";

export type RepoRef = { owner: string; name: string };
export type RepoSummary = {
  owner: string;
  name: string;
  default_branch: string | null;
  branches: string[];
  tags: string[];
};
export type EntryKind = "blob" | "tree";
export type TreeEntry = { name: string; kind: EntryKind; size: number };
export type BlobContent = {
  size: number;
  is_binary: boolean;
  is_truncated: boolean;
  sha: string;
  content: string;
};
export type CommitInfo = {
  sha: string;
  message: string;
  author_name: string;
  author_email: string;
  date: string;
};

export class ApiNotFound extends Error {}

async function apiGet<T>(path: string): Promise<T> {
  const res = await fetch(`${BASE}${path}`);
  if (res.status === 404) throw new ApiNotFound(path);
  if (!res.ok) throw new Error(`API ${res.status} for ${path}`);
  return (await res.json()) as T;
}

const enc = encodeURIComponent;
const encPath = (p: string) => p.split("/").map(encodeURIComponent).join("/");

export type CommitFileInput = {
  owner: string;
  repo: string;
  ref: string;
  path: string;
  message: string;
  content: string;
  baseSha?: string;
  fromPath?: string;
};

export type CommitFileResult =
  | { ok: true; status: number; sha: string; path: string }
  | { ok: false; status: number; error: string };

export async function commitFile(input: CommitFileInput): Promise<CommitFileResult> {
  const url = `${BASE}/api/repos/${enc(input.owner)}/${enc(input.repo)}/contents/${enc(input.ref)}/${encPath(input.path)}`;
  const cred = `${process.env.GITFEE_PUSH_USER ?? ""}:${process.env.GITFEE_PUSH_TOKEN ?? ""}`;
  const auth = Buffer.from(cred).toString("base64");
  const res = await fetch(url, {
    method: "PUT",
    headers: { "content-type": "application/json", authorization: `Basic ${auth}` },
    body: JSON.stringify({
      message: input.message,
      content: input.content,
      base_sha: input.baseSha ?? null,
      from_path: input.fromPath ?? null,
    }),
  });
  const data = (await res.json().catch(() => ({}))) as { sha?: string; path?: string; error?: string };
  if (res.ok) return { ok: true, status: res.status, sha: data.sha ?? "", path: data.path ?? input.path };
  return { ok: false, status: res.status, error: data.error ?? "commit_failed" };
}

export const getRepos = () => apiGet<RepoRef[]>(`/api/repos`);

export const getRepoSummary = (owner: string, repo: string) =>
  apiGet<RepoSummary>(`/api/repos/${enc(owner)}/${enc(repo)}`);

export const getTree = (owner: string, repo: string, ref: string, path: string) =>
  apiGet<TreeEntry[]>(
    `/api/repos/${enc(owner)}/${enc(repo)}/tree/${enc(ref)}${path ? `/${encPath(path)}` : ""}`,
  );

export const getBlob = (owner: string, repo: string, ref: string, path: string) =>
  apiGet<BlobContent>(
    `/api/repos/${enc(owner)}/${enc(repo)}/blob/${enc(ref)}/${encPath(path)}`,
  );

export const getCommits = (owner: string, repo: string, ref: string, page = 1) =>
  apiGet<CommitInfo[]>(
    `/api/repos/${enc(owner)}/${enc(repo)}/commits/${enc(ref)}?page=${page}`,
  );

export type DiffStatus = "added" | "modified" | "deleted" | "renamed";
export type DiffLineKind = "context" | "addition" | "deletion";
export type DiffLine = {
  kind: DiffLineKind;
  old_lineno: number | null;
  new_lineno: number | null;
  content: string;
};
export type DiffHunk = { header: string; lines: DiffLine[] };
export type FileDiff = {
  path: string;
  old_path: string | null;
  status: DiffStatus;
  additions: number;
  deletions: number;
  is_binary: boolean;
  hunks: DiffHunk[];
};
export type CommitDetail = {
  sha: string;
  message: string;
  author_name: string;
  author_email: string;
  date: string;
  parents: string[];
  additions: number;
  deletions: number;
  files: FileDiff[];
};

export const getCommitDetail = (owner: string, repo: string, sha: string) =>
  apiGet<CommitDetail>(`/api/repos/${enc(owner)}/${enc(repo)}/commit/${enc(sha)}`);
