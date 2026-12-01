import type { CombatSnapshot } from "../generated/combat/CombatSnapshot";
import type { CombatEvent } from "../generated/combat/CombatEvent";
import type { GridPosition } from "../generated/combat/GridPosition";
import type { ParticipantId } from "../generated/combat/ParticipantId";
import type { PendingResolution } from "../generated/combat/PendingResolution";
import type { DiceGroup } from "../generated/combat/DiceGroup";
import type { MovementPreview } from "../generated/combat/MovementPreview";

export function initiativeTotals(snapshot: CombatSnapshot): Map<ParticipantId, number> {
  const totals = new Map<ParticipantId, number>();
  for (const roll of snapshot.rollResults) {
    if (roll.request.kind === "initiative") {
      for (const id of roll.request.subjects) {
        totals.set(id, roll.total);
      }
    }
  }
  for (const entry of snapshot.initiative) {
    totals.set(entry.participant, entry.total);
  }
  return totals;
}

export function remainingInitiative(snapshot: CombatSnapshot): ParticipantId[] {
  const totals = initiativeTotals(snapshot);
  return snapshot.participants.filter(({ id }) => !totals.has(id)).map(({ id }) => id);
}

export function currentPending(snapshot: CombatSnapshot): PendingResolution | null {
  return snapshot.pending.at(-1) ?? null;
}

export function initiativeReadyForCommand(snapshot: CombatSnapshot): boolean {
  return snapshot.phase.kind === "initiativeSetup" &&
    snapshot.phase.resolution.state === "awaitCommand" &&
    snapshot.pending.length === 0 && snapshot.participants.length > 0;
}

export function canStartEncounter(snapshot: CombatSnapshot): boolean {
  return initiativeReadyForCommand(snapshot) && remainingInitiative(snapshot).length === 0;
}

export function tiedInitiativeOrder(pending: PendingResolution): ParticipantId[] | null {
  if (pending.phase !== "order-tied-initiative") {
    return null;
  }
  return pending.operands.flatMap((operand) =>
    operand.kind === "participant" ? [operand.participant] : [],
  );
}

export function moveOrderItem(order: ParticipantId[], index: number, offset: -1 | 1): ParticipantId[] {
  const target = index + offset;
  const from = order[index];
  const to = order[target];
  if (from === undefined || to === undefined) {
    return order;
  }
  const next = [...order];
  next[index] = to;
  next[target] = from;
  return next;
}

export function parseManualFaces(faces: string[][], groups: DiceGroup[]): number[][] | null {
  if (faces.length !== groups.length) {
    return null;
  }
  const parsed: number[][] = [];
  for (const [index, group] of groups.entries()) {
    const values = faces[index];
    if (!values || values.length !== group.count) {
      return null;
    }
    const result: number[] = [];
    for (const raw of values) {
      const trimmed = raw.trim();
      const value = Number(trimmed);
      if (!/^\d+$/.test(trimmed) || !Number.isSafeInteger(value) || value < 1 || value > group.sides) {
        return null;
      }
      result.push(value);
    }
    parsed.push(result);
  }
  return parsed;
}

export function sameCell(a: GridPosition, b: GridPosition): boolean {
  return a.x === b.x && a.y === b.y;
}

/** Only edits the operator's path; movement legality remains a Rust query. */
export function extendMovePath(
  path: GridPosition[], origin: GridPosition, cell: GridPosition,
): GridPosition[] | null {
  if (sameCell(path.at(-1) ?? origin, cell)) {
    return path;
  }
  if (sameCell(origin, cell)) {
    return [];
  }
  const existing = path.findIndex((step) => sameCell(step, cell));
  if (existing >= 0) {
    return path.slice(0, existing + 1);
  }
  const last = path.at(-1) ?? origin;
  const dx = Math.abs(last.x - cell.x);
  const dy = Math.abs(last.y - cell.y);
  return dx <= 1 && dy <= 1 ? [...path, cell] : null;
}

export function canConfirmMove(
  path: GridPosition[], preview: MovementPreview | null, revision: number,
): boolean {
  return path.length > 0 && preview?.status === "available" && preview.revision === revision &&
    preview.steps.length === path.length && preview.steps.every((step, index) => {
      const cell = path[index];
      return cell !== undefined && sameCell(step.to, cell);
    });
}

/** Validate an incremental journal against its previously verified prefix. */
export function journalMatchesSnapshot(
  snapshot: CombatSnapshot, base: CombatEvent | undefined, delta: CombatEvent[],
): boolean {
  let sequence = base?.metadata.sequence ?? 0;
  let revision = base?.metadata.revision ?? 0;
  let commandId = base?.metadata.commandId;
  if (base && base.metadata.encounterId !== snapshot.encounterId) {
    return false;
  }
  for (const { metadata } of delta) {
    if (metadata.encounterId !== snapshot.encounterId || metadata.sequence !== sequence + 1 ||
        metadata.revision !== (metadata.commandId === commandId ? revision : revision + 1)) {
      return false;
    }
    sequence = metadata.sequence;
    revision = metadata.revision;
    commandId = metadata.commandId;
  }
  return sequence === snapshot.lastSequence && revision === snapshot.revision;
}

/** Latest selection wins even if IPC responses arrive out of order. */
export class QueryGeneration {
  private generation = 0;

  next(): number {
    return ++this.generation;
  }

  isCurrent(token: number): boolean {
    return token === this.generation;
  }
}
