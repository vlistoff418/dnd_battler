import { invoke } from "@tauri-apps/api/core";
import type { S0Error } from "../generated/s0/S0Error";
import type { S0ErrorCode } from "../generated/s0/S0ErrorCode";
import type { S0Request } from "../generated/s0/S0Request";
import type { S0Response } from "../generated/s0/S0Response";

const ERROR_CODES: readonly S0ErrorCode[] = [
  "MALFORMED_REQUEST",
  "REQUEST_TOO_LARGE",
  "UNSUPPORTED_CONTRACT_VERSION",
  "INVALID_REQUEST_ID",
  "PAYLOAD_TOO_LARGE",
  "COMMIT_FAILED",
  "REQUEST_NOT_FOUND",
  "READ_FAILED",
];

export function serializeS0Request(request: S0Request): string {
  return JSON.stringify(request);
}

export async function saveRequest(request: S0Request): Promise<S0Response> {
  return saveRawRequest(serializeS0Request(request));
}

export async function saveRawRequest(rawRequest: string): Promise<S0Response> {
  return invoke<S0Response>("s0_commit", { requestJson: rawRequest });
}

export async function loadRequest(requestId: string): Promise<S0Request> {
  return invoke<S0Request>("s0_load", { requestId });
}

export function asS0Error(value: unknown): S0Error | null {
  if (typeof value !== "object" || value === null) {
    return null;
  }

  const candidate = value as Record<string, unknown>;
  if (
    candidate.contractVersion !== 1 ||
    (candidate.requestId !== null && typeof candidate.requestId !== "string") ||
    typeof candidate.code !== "string" ||
    !ERROR_CODES.includes(candidate.code as S0ErrorCode) ||
    typeof candidate.message !== "string"
  ) {
    return null;
  }

  return value as S0Error;
}
