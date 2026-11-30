import type { CombatCommand } from "../generated/combat/CombatCommand";
import type { CommandEnvelope } from "../generated/combat/CommandEnvelope";
import type { ParticipantId } from "../generated/combat/ParticipantId";

/**
 * The desktop UI signs every intention as the single local human operator;
 * the backend assigns rights to exactly this controller ID and nothing else.
 */
export const LOCAL_OPERATOR_CONTROLLER = "local-operator";
export const COMBAT_CONTRACT_VERSION = 1;

export type CommandDraft = {
  commandId: string;
  encounterId: string;
  expectedRevision: number;
  actor: ParticipantId | null;
  correlationId: string;
  payload: CombatCommand;
};

export function buildCommand(draft: CommandDraft): CommandEnvelope {
  return {
    contractVersion: COMBAT_CONTRACT_VERSION,
    commandId: draft.commandId,
    encounterId: draft.encounterId,
    expectedRevision: draft.expectedRevision,
    actor: draft.actor,
    source: { kind: "human", controllerId: LOCAL_OPERATOR_CONTROLLER },
    correlationId: draft.correlationId,
    payload: draft.payload,
  };
}

export function newCommandId(): string {
  return `cmd-${crypto.randomUUID()}`;
}

export function newCorrelationId(): string {
  return `ui-${crypto.randomUUID()}`;
}
