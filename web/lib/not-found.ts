import { notFound } from "next/navigation";
import { ApiNotFound } from "@/lib/api";

/**
 * Await a data fetch, turning a 404 (ApiNotFound) into Next's notFound() so it
 * renders not-found.tsx. Any other error propagates to the nearest error
 * boundary. Lets pages await data without wrapping their JSX in a try/catch.
 */
export async function orNotFound<T>(p: Promise<T>): Promise<T> {
  try {
    return await p;
  } catch (e) {
    if (e instanceof ApiNotFound) notFound();
    throw e;
  }
}
