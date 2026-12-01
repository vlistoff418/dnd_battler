import type { ActionOptions } from "../generated/combat/ActionOptions";
import type { ActionQuery } from "../generated/combat/ActionQuery";
import type { DispatchFailure } from "./commandDispatcher";
import { asQueryError } from "./ipcErrors";

export type ActionReadResult =
  | { kind: "ready"; options: ActionOptions }
  | { kind: "error"; failure: DispatchFailure; minimumRevision: number | null };

/** A stale response must not change the UI or start a recovery operation. */
export async function readLegalActions(
  query: ActionQuery,
  load: (query: ActionQuery) => Promise<ActionOptions>,
  isCurrent: () => boolean,
): Promise<ActionReadResult | null> {
  try {
    const options = await load(query);
    if (!isCurrent()) return null;
    if (options.revision !== query.expectedRevision) {
      return { kind: "error", failure: { kind: "inconsistent" }, minimumRevision: null };
    }
    return { kind: "ready", options };
  } catch (error) {
    if (!isCurrent()) return null;
    const queryError = asQueryError(error);
    return {
      kind: "error", failure: { kind: "ipc", error },
      minimumRevision: queryError?.code === "REVISION_CONFLICT" ? queryError.currentRevision : null,
    };
  }
}
