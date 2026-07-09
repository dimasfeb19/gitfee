import { getRepos } from "@/lib/api";
import { getSessionToken } from "@/lib/session";
import { RepoList } from "@/components/repo/repo-list";

export default async function Home() {
  const repos = await getRepos(await getSessionToken());
  return <RepoList repos={repos} />;
}
