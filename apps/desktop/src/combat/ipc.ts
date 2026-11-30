import { invoke } from "@tauri-apps/api/core";
import type { ActionOptions } from "../generated/combat/ActionOptions";
import type { ActionQuery } from "../generated/combat/ActionQuery";
import type { CombatEvent } from "../generated/combat/CombatEvent";
import type { CombatSnapshot } from "../generated/combat/CombatSnapshot";
import type { CommandEnvelope } from "../generated/combat/CommandEnvelope";
import type { CommandOutcome } from "../generated/combat/CommandOutcome";
import type { CreatureDefinition } from "../generated/combat/CreatureDefinition";
import type { EncounterParticipant } from "../generated/combat/EncounterParticipant";
import type { EncounterSummary } from "../generated/combat/EncounterSummary";
import type { MapDefinition } from "../generated/combat/MapDefinition";
import type { MovementOptions } from "../generated/combat/MovementOptions";
import type { MovementPreview } from "../generated/combat/MovementPreview";
import type { MovementPreviewQuery } from "../generated/combat/MovementPreviewQuery";
import type { MovementQuery } from "../generated/combat/MovementQuery";
import type { ParticipantId } from "../generated/combat/ParticipantId";
import type { QueryError } from "../generated/combat/QueryError";
import type { TargetOptions } from "../generated/combat/TargetOptions";
import type { TargetQuery } from "../generated/combat/TargetQuery";
import type { TransportError } from "../generated/combat/TransportError";

export async function combatDefinitions(): Promise<CreatureDefinition[]> {
  return invoke<CreatureDefinition[]>("combat_definitions");
}

export async function combatDemoMap(): Promise<MapDefinition> {
  return invoke<MapDefinition>("combat_demo_map");
}

export async function combatDemoParticipant(
  definitionId: string,
  participantId: string,
  faction: string,
): Promise<EncounterParticipant> {
  return invoke<EncounterParticipant>("combat_demo_participant", {
    definitionId,
    participantId,
    faction,
  });
}

export async function combatCreateEncounter(
  encounterId: string,
): Promise<EncounterSummary> {
  return invoke<EncounterSummary>("combat_create_encounter", { encounterId });
}

export async function combatListEncounters(): Promise<EncounterSummary[]> {
  return invoke<EncounterSummary[]>("combat_list_encounters");
}

export async function combatSnapshot(
  encounterId: string,
): Promise<CombatSnapshot> {
  return invoke<CombatSnapshot>("combat_snapshot", { encounterId });
}

export async function combatEvents(
  encounterId: string,
): Promise<CombatEvent[]> {
  return invoke<CombatEvent[]>("combat_events", { encounterId });
}

export async function combatLegalActions(
  query: ActionQuery,
): Promise<ActionOptions> {
  return invoke<ActionOptions>("combat_legal_actions", { query });
}

export async function combatReachableCells(
  query: MovementQuery,
): Promise<MovementOptions> {
  return invoke<MovementOptions>("combat_reachable_cells", { query });
}

export async function combatPreviewMove(
  query: MovementPreviewQuery,
): Promise<MovementPreview> {
  return invoke<MovementPreview>("combat_preview_move", { query });
}

export async function combatValidTargets(
  query: TargetQuery,
): Promise<TargetOptions> {
  return invoke<TargetOptions>("combat_valid_targets", { query });
}

export async function combatSubmit(
  command: CommandEnvelope,
): Promise<CommandOutcome> {
  return invoke<CommandOutcome>("combat_submit", { command });
}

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
    typeof candidate.message !== "string"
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

export function activeRollRequest(
  snapshot: CombatSnapshot,
): import("../generated/combat/PendingResolution").PendingResolution | null {
  return (
    snapshot.pending.find((pending) => pending.rollRequest !== null) ?? null
  );
}

export function participantLabel(
  snapshot: CombatSnapshot,
  participantId: ParticipantId,
): string {
  const participant = snapshot.participants.find(
    (entry) => entry.id === participantId,
  );
  return participant?.token.label ?? participantId;
}
