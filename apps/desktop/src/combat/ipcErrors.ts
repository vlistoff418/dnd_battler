import type { QueryError } from "../generated/combat/QueryError";
import type { TransportError } from "../generated/combat/TransportError";

const TRANSPORT_CODES = [
  "ENCOUNTER_NOT_FOUND",
  "STORAGE",
  "EVENT_ID_GENERATION",
  "INVALID_STATE",
  "CONCURRENT_MODIFICATION",
] as const;

const QUERY_CODES = [
  "ENCOUNTER_NOT_FOUND",
  "DECISION_NOT_FOUND",
  "REVISION_CONFLICT",
  "UNKNOWN_ACTOR",
  "UNAUTHORIZED",
  "STORAGE",
  "INVALID_STATE",
] as const;

export function asTransportError(value: unknown): TransportError | null {
  if (typeof value !== "object" || value === null) {
    return null;
  }
  const candidate = value as Record<string, unknown>;
  if (
    typeof candidate.code !== "string" ||
    !TRANSPORT_CODES.includes(
      candidate.code as (typeof TRANSPORT_CODES)[number],
    ) ||
    typeof candidate.message !== "string" ||
    Object.keys(candidate).some((key) => key !== "code" && key !== "message")
  ) {
    return null;
  }
  return value as TransportError;
}

export function asQueryError(value: unknown): QueryError | null {
  if (typeof value !== "object" || value === null) {
    return null;
  }
  const candidate = value as Record<string, unknown>;
  if (
    typeof candidate.code !== "string" ||
    !QUERY_CODES.includes(candidate.code as (typeof QUERY_CODES)[number])
  ) {
    return null;
  }
  if (candidate.code === "REVISION_CONFLICT") {
    const revision = candidate.currentRevision;
    if (typeof revision !== "number" || !Number.isInteger(revision) ||
        revision < 0 || revision > 0xffff_ffff ||
        Object.keys(candidate).some((key) => key !== "code" && key !== "currentRevision")) {
      return null;
    }
  } else if (Object.keys(candidate).some((key) => key !== "code")) {
    return null;
  }
  return value as QueryError;
}

export type IpcFailure =
  | { kind: "transport"; error: TransportError }
  | { kind: "query"; error: QueryError }
  | { kind: "unknown" };

export function classifyIpcFailure(value: unknown): IpcFailure {
  const transport = asTransportError(value);
  if (transport) {
    return { kind: "transport", error: transport };
  }
  const query = asQueryError(value);
  if (query) {
    return { kind: "query", error: query };
  }
  return { kind: "unknown" };
}
