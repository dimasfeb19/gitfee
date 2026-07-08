import { EmptyState } from "@/components/ui/empty-state";

export default function NotFound() {
  return (
    <EmptyState
      title="404 - not found"
      detail="That repository, ref, or path does not exist."
    />
  );
}
