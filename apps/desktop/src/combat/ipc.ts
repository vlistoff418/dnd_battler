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
import type { PendingResolution } from "../generated/combat/PendingResolution";
import type { ParticipantId } from "../generated/combat/ParticipantId";
import type { TargetOptions } from "../generated/combat/TargetOptions";
import type { TargetQuery } from "../generated/combat/TargetQuery";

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
  includeDiceTest = false,
): Promise<EncounterSummary> {
  return invoke<EncounterSummary>("combat_create_encounter", { encounterId, includeDiceTest });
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
  afterSequence = 0,
): Promise<CombatEvent[]> {
  return invoke<CombatEvent[]>("combat_events", { encounterId, afterSequence });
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

export async function combatPreviewAttack(command: CommandEnvelope): Promise<PendingResolution> {
  return invoke<PendingResolution>("combat_preview_attack", { command });
}

export async function combatSubmit(
  command: CommandEnvelope,
): Promise<CommandOutcome> {
  return invoke<CommandOutcome>("combat_submit", { command });
}

export { asTransportError, asQueryError, classifyIpcFailure, type IpcFailure } from "./ipcErrors";

export function activeRollRequest(
  snapshot: CombatSnapshot,
): import("../generated/combat/PendingResolution").PendingResolution | null {
  const pending = snapshot.pending.at(-1);
  return pending?.rollRequest ? pending : null;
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
