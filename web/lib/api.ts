const BASE = process.env.GITFEE_API_URL ?? "http://127.0.0.1:8080";

export type RepoRef = { owner: string; name: string };
export type CollabRole = "read" | "write" | "admin" | "owner";

/** A role you can actually grant. `owner` is derived from repo ownership - it
 *  is never stored on a collaborator row, and four layers reject an attempt to
 *  grant it. Keeping it out of the type stops the code from claiming otherwise. */
export type GrantableRole = Exclude<CollabRole, "owner">;

// `viewer_access` is an ordered ladder, so compare it as one. Exact equality
// against "admin" was only ever correct while admin was the top rung.
const RANK: Record<CollabRole, number> = { read: 1, write: 2, admin: 3, owner: 4 };
export const atLeast = (role: CollabRole, min: CollabRole): boolean => RANK[role] >= RANK[min];
export type RepoSummary = {
  owner: string;
  name: string;
  default_branch: string | null;
  branches: string[];
  tags: string[];
  viewer_access: CollabRole;
};
export type Collaborator = { username: string; role: GrantableRole };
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

/** The server could not be reached at all - not a 4xx, not a 5xx, no response.
 *  Distinct from an HTTP error on purpose: "you may not see this" and "the
 *  server is not there" must not collapse into the same empty list. */
export class ApiUnreachable extends Error {}

/** Every call to the API goes through here. A rejected fetch means the backend
 *  is unreachable; it becomes an ApiUnreachable, which the root error boundary
 *  renders. HTTP status handling is left to the caller, unchanged. */
async function safeFetch(input: string, init?: RequestInit): Promise<Response> {
  try {
    return await fetch(input, init);
  } catch (e) {
    // Keep the cause: without it the log says only the url, and a refused
    // connection, a DNS failure and a TLS failure all read the same.
    throw new ApiUnreachable(input, { cause: e });
  }
}

async function apiGet<T>(path: string, token?: string | null): Promise<T> {
  const res = await safeFetch(`${BASE}${path}`, {
    headers: token ? { authorization: `Bearer ${token}` } : undefined,
    cache: "no-store",
  });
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

export async function commitFile(
  input: CommitFileInput,
  token: string,
): Promise<CommitFileResult> {
  const url = `${BASE}/api/repos/${enc(input.owner)}/${enc(input.repo)}/contents/${enc(input.ref)}/${encPath(input.path)}`;
  const res = await safeFetch(url, {
    method: "PUT",
    headers: { "content-type": "application/json", authorization: `Bearer ${token}` },
    cache: "no-store",
    body: JSON.stringify({
      message: input.message,
      content: input.content,
      base_sha: input.baseSha ?? null,
      from_path: input.fromPath ?? null,
    }),
  });
  const data = (await res.json().catch(() => ({}))) as {
    sha?: string;
    path?: string;
    error?: string;
  };
  if (res.ok) return { ok: true, status: res.status, sha: data.sha ?? "", path: data.path ?? input.path };
  return { ok: false, status: res.status, error: data.error ?? "commit_failed" };
}

export type SessionUser = { id: number; username: string; email: string };

export type AuthResult =
  | { ok: true; status: number; token: string; user: SessionUser }
  | { ok: false; status: number; error: string };

async function authPost(path: string, body: unknown): Promise<AuthResult> {
  const res = await safeFetch(`${BASE}${path}`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
    cache: "no-store",
  });
  const data = (await res.json().catch(() => ({}))) as {
    token?: string;
    user?: SessionUser;
    error?: string;
  };
  if (res.ok && data.token && data.user) {
    return { ok: true, status: res.status, token: data.token, user: data.user };
  }
  return { ok: false, status: res.status, error: data.error ?? "auth_failed" };
}

export const authRegister = (username: string, email: string, password: string) =>
  authPost("/auth/register", { username, email, password });

export const authLogin = (username: string, password: string) =>
  authPost("/auth/login", { username, password });

export async function authLogout(token: string): Promise<void> {
  await safeFetch(`${BASE}/auth/logout`, {
    method: "POST",
    headers: { authorization: `Bearer ${token}` },
    cache: "no-store",
  }).catch(() => {});
}

export async function authMe(token: string): Promise<SessionUser | null> {
  const res = await safeFetch(`${BASE}/auth/me`, {
    headers: { authorization: `Bearer ${token}` },
    cache: "no-store",
  });
  if (!res.ok) return null;
  const data = (await res.json().catch(() => ({}))) as { user?: SessionUser };
  return data.user ?? null;
}

export type CreateRepoResult =
  | { ok: true; status: number; owner: string; name: string }
  | { ok: false; status: number; error: string };

export async function createRepo(
  token: string,
  name: string,
  visibility?: string,
): Promise<CreateRepoResult> {
  const res = await safeFetch(`${BASE}/api/repos`, {
    method: "POST",
    headers: { "content-type": "application/json", authorization: `Bearer ${token}` },
    body: JSON.stringify({ name, visibility: visibility ?? null }),
    cache: "no-store",
  });
  const data = (await res.json().catch(() => ({}))) as {
    owner?: string;
    name?: string;
    error?: string;
  };
  if (res.ok && data.owner && data.name) {
    return { ok: true, status: res.status, owner: data.owner, name: data.name };
  }
  return { ok: false, status: res.status, error: data.error ?? "create_failed" };
}

export type TokenInfo = { id: number; name: string; created_at: number };

export type CreateTokenResult =
  | { ok: true; status: number; token: string; id: number; name: string; created_at: number }
  | { ok: false; status: number; error: string };

export async function createToken(
  sessionToken: string,
  name: string,
): Promise<CreateTokenResult> {
  const res = await safeFetch(`${BASE}/auth/tokens`, {
    method: "POST",
    headers: { "content-type": "application/json", authorization: `Bearer ${sessionToken}` },
    body: JSON.stringify({ name }),
    cache: "no-store",
  });
  const data = (await res.json().catch(() => ({}))) as {
    token?: string;
    id?: number;
    name?: string;
    created_at?: number;
    error?: string;
  };
  if (res.ok && data.token && typeof data.id === "number") {
    return {
      ok: true,
      status: res.status,
      token: data.token,
      id: data.id,
      name: data.name ?? name,
      created_at: data.created_at ?? 0,
    };
  }
  return { ok: false, status: res.status, error: data.error ?? "create_failed" };
}

export async function listTokens(sessionToken: string): Promise<TokenInfo[]> {
  const res = await safeFetch(`${BASE}/auth/tokens`, {
    headers: { authorization: `Bearer ${sessionToken}` },
    cache: "no-store",
  });
  if (!res.ok) return [];
  return (await res.json().catch(() => [])) as TokenInfo[];
}

export async function deleteToken(
  sessionToken: string,
  id: number,
): Promise<{ ok: boolean; status: number }> {
  const res = await safeFetch(`${BASE}/auth/tokens/${id}`, {
    method: "DELETE",
    headers: { authorization: `Bearer ${sessionToken}` },
    cache: "no-store",
  });
  return { ok: res.ok, status: res.status };
}

export type KeyInfo = { id: number; name: string; algo: string; fingerprint: string; created_at: number };

export type AddKeyResult =
  | { ok: true; status: number; id: number; name: string; algo: string; fingerprint: string; created_at: number }
  | { ok: false; status: number; error: string };

export async function addKey(sessionToken: string, name: string, key: string): Promise<AddKeyResult> {
  const res = await safeFetch(`${BASE}/auth/keys`, {
    method: "POST",
    headers: { "content-type": "application/json", authorization: `Bearer ${sessionToken}` },
    body: JSON.stringify({ name, key }),
    cache: "no-store",
  });
  const data = (await res.json().catch(() => ({}))) as {
    id?: number; name?: string; algo?: string; fingerprint?: string; created_at?: number; error?: string;
  };
  if (res.ok && typeof data.id === "number") {
    return {
      ok: true, status: res.status, id: data.id, name: data.name ?? name,
      algo: data.algo ?? "", fingerprint: data.fingerprint ?? "", created_at: data.created_at ?? 0,
    };
  }
  return { ok: false, status: res.status, error: data.error ?? "add_failed" };
}

export async function listKeys(sessionToken: string): Promise<KeyInfo[]> {
  const res = await safeFetch(`${BASE}/auth/keys`, {
    headers: { authorization: `Bearer ${sessionToken}` },
    cache: "no-store",
  });
  if (!res.ok) return [];
  return (await res.json().catch(() => [])) as KeyInfo[];
}

export async function deleteKey(sessionToken: string, id: number): Promise<{ ok: boolean; status: number }> {
  const res = await safeFetch(`${BASE}/auth/keys/${id}`, {
    method: "DELETE",
    headers: { authorization: `Bearer ${sessionToken}` },
    cache: "no-store",
  });
  return { ok: res.ok, status: res.status };
}

export const getRepos = (token?: string | null) =>
  apiGet<RepoRef[]>(`/api/repos`, token);

export const getRepoSummary = (owner: string, repo: string, token?: string | null) =>
  apiGet<RepoSummary>(`/api/repos/${enc(owner)}/${enc(repo)}`, token);

export const getTree = (
  owner: string,
  repo: string,
  ref: string,
  path: string,
  token?: string | null,
) =>
  apiGet<TreeEntry[]>(
    `/api/repos/${enc(owner)}/${enc(repo)}/tree/${enc(ref)}${path ? `/${encPath(path)}` : ""}`,
    token,
  );

export const getBlob = (
  owner: string,
  repo: string,
  ref: string,
  path: string,
  token?: string | null,
) =>
  apiGet<BlobContent>(
    `/api/repos/${enc(owner)}/${enc(repo)}/blob/${enc(ref)}/${encPath(path)}`,
    token,
  );

export const getCommits = (
  owner: string,
  repo: string,
  ref: string,
  page = 1,
  token?: string | null,
) =>
  apiGet<CommitInfo[]>(
    `/api/repos/${enc(owner)}/${enc(repo)}/commits/${enc(ref)}?page=${page}`,
    token,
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

export const getCommitDetail = (
  owner: string,
  repo: string,
  sha: string,
  token?: string | null,
) => apiGet<CommitDetail>(`/api/repos/${enc(owner)}/${enc(repo)}/commit/${enc(sha)}`, token);

const collabPath = (owner: string, repo: string) =>
  `/api/repos/${enc(owner)}/${enc(repo)}/collaborators`;

export async function listCollaborators(
  owner: string,
  repo: string,
  sessionToken: string,
): Promise<Collaborator[]> {
  const res = await safeFetch(`${BASE}${collabPath(owner, repo)}`, {
    headers: { authorization: `Bearer ${sessionToken}` },
    cache: "no-store",
  });
  if (!res.ok) return [];
  return (await res.json().catch(() => [])) as Collaborator[];
}

export async function putCollaborator(
  owner: string,
  repo: string,
  username: string,
  role: GrantableRole,
  sessionToken: string,
): Promise<{ ok: boolean; status: number; error?: string }> {
  const res = await safeFetch(`${BASE}${collabPath(owner, repo)}/${enc(username)}`, {
    method: "PUT",
    headers: { "content-type": "application/json", authorization: `Bearer ${sessionToken}` },
    body: JSON.stringify({ role }),
    cache: "no-store",
  });
  if (res.ok) return { ok: true, status: res.status };
  const data = (await res.json().catch(() => ({}))) as { error?: string };
  return { ok: false, status: res.status, error: data.error ?? "grant_failed" };
}

export async function deleteCollaborator(
  owner: string,
  repo: string,
  username: string,
  sessionToken: string,
): Promise<{ ok: boolean; status: number }> {
  const res = await safeFetch(`${BASE}${collabPath(owner, repo)}/${enc(username)}`, {
    method: "DELETE",
    headers: { authorization: `Bearer ${sessionToken}` },
    cache: "no-store",
  });
  return { ok: res.ok, status: res.status };
}

export async function deleteRepo(
  owner: string,
  repo: string,
  sessionToken: string,
): Promise<{ ok: boolean; status: number }> {
  const res = await safeFetch(`${BASE}/api/repos/${enc(owner)}/${enc(repo)}`, {
    method: "DELETE",
    headers: { authorization: `Bearer ${sessionToken}` },
    cache: "no-store",
  });
  return { ok: res.ok, status: res.status };
}

export type TransferOffer = { to: string };
export type PendingTransfer = { repo_id: number; owner: string; name: string };

const transferPath = (owner: string, repo: string) =>
  `/api/repos/${enc(owner)}/${enc(repo)}/transfer`;

export async function getPendingTransfer(
  owner: string,
  repo: string,
  sessionToken: string,
): Promise<TransferOffer | null> {
  const res = await safeFetch(`${BASE}${transferPath(owner, repo)}`, {
    headers: { authorization: `Bearer ${sessionToken}` },
    cache: "no-store",
  });
  if (!res.ok) return null;
  return (await res.json().catch(() => null)) as TransferOffer | null;
}

export async function proposeTransfer(
  owner: string,
  repo: string,
  to: string,
  sessionToken: string,
): Promise<{ ok: boolean; status: number; error?: string }> {
  const res = await safeFetch(`${BASE}${transferPath(owner, repo)}`, {
    method: "POST",
    headers: { "content-type": "application/json", authorization: `Bearer ${sessionToken}` },
    body: JSON.stringify({ to }),
    cache: "no-store",
  });
  if (res.ok) return { ok: true, status: res.status };
  const data = (await res.json().catch(() => ({}))) as { error?: string };
  return { ok: false, status: res.status, error: data.error ?? "transfer_failed" };
}

export async function cancelTransfer(
  owner: string,
  repo: string,
  sessionToken: string,
): Promise<{ ok: boolean; status: number }> {
  const res = await safeFetch(`${BASE}${transferPath(owner, repo)}`, {
    method: "DELETE",
    headers: { authorization: `Bearer ${sessionToken}` },
    cache: "no-store",
  });
  return { ok: res.ok, status: res.status };
}

export async function listTransfers(sessionToken: string): Promise<PendingTransfer[]> {
  const res = await safeFetch(`${BASE}/api/transfers`, {
    headers: { authorization: `Bearer ${sessionToken}` },
    cache: "no-store",
  });
  if (!res.ok) return [];
  return (await res.json().catch(() => [])) as PendingTransfer[];
}

export async function acceptTransfer(
  repoId: number,
  sessionToken: string,
): Promise<{ ok: boolean; status: number; error?: string }> {
  const res = await safeFetch(`${BASE}/api/transfers/${repoId}/accept`, {
    method: "POST",
    headers: { authorization: `Bearer ${sessionToken}` },
    cache: "no-store",
  });
  if (res.ok) return { ok: true, status: res.status };
  const data = (await res.json().catch(() => ({}))) as { error?: string };
  return { ok: false, status: res.status, error: data.error ?? "accept_failed" };
}

export async function declineTransfer(
  repoId: number,
  sessionToken: string,
): Promise<{ ok: boolean; status: number }> {
  const res = await safeFetch(`${BASE}/api/transfers/${repoId}`, {
    method: "DELETE",
    headers: { authorization: `Bearer ${sessionToken}` },
    cache: "no-store",
  });
  return { ok: res.ok, status: res.status };
}
