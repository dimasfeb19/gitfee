import { getRepos } from "@/lib/api";
import { RepoList } from "@/components/repo/repo-list";

export default async function Home() {
  const repos = await getRepos();
  return <RepoList repos={repos} />;
}
