import type { CombatCommand } from "../generated/combat/CombatCommand";
import type { CombatEvent } from "../generated/combat/CombatEvent";
import type { CombatSnapshot } from "../generated/combat/CombatSnapshot";
import type { CommandEnvelope } from "../generated/combat/CommandEnvelope";
import type { CommandOutcome } from "../generated/combat/CommandOutcome";
import type { PendingResolution } from "../generated/combat/PendingResolution";
import type { RollKind } from "../generated/combat/RollKind";
import type { RollSubmission } from "../generated/combat/RollSubmission";
import type { ParticipantId } from "../generated/combat/ParticipantId";
import { buildCommand, newCommandId, newCorrelationId } from "./commands";
import { currentPending, initiativeReadyForCommand, journalMatchesSnapshot, parseManualFaces, remainingInitiative } from "./combatSelectors";
import { asTransportError } from "./ipcErrors";

type Accepted = Extract<CommandOutcome, { outcome: "accepted" }>;
export type DispatchFailure =
  | { kind: "rejected"; command: CommandEnvelope; outcome: Extract<CommandOutcome, { outcome: "rejected" }> }
  | { kind: "ipc"; error: unknown }
  | { kind: "inconsistent" }
  | { kind: "continuationChanged" };

type Recovery = { kind: "refresh"; minimumRevision: number } | { kind: "unknown"; command: CommandEnvelope };

type AttackContinuation = {
  declaration: CommandEnvelope;
  pending: PendingResolution;
  submission: RollSubmission;
  accepted: boolean;
};

type RecoveryCheckpoint = { recovery: Recovery; attack: AttackContinuation | null };

/** Retained across encounter views in the same application session. */
export class CommandRecoveryStore {
  private readonly entries = new Map<string, RecoveryCheckpoint>();

  read(encounterId: string): RecoveryCheckpoint | undefined {
    return this.entries.get(encounterId);
  }

  write(encounterId: string, checkpoint: RecoveryCheckpoint | null): void {
    if (checkpoint) this.entries.set(encounterId, checkpoint);
    else this.entries.delete(encounterId);
  }
}

export type DispatchView = {
  snapshot: CombatSnapshot | null;
  events: CombatEvent[];
  busy: boolean;
  recovery: Recovery["kind"] | null;
  failure: DispatchFailure | null;
  backgroundRoll: RollKind | null;
};

export type CombatTransport = {
  snapshot: (encounterId: string) => Promise<CombatSnapshot>;
  events: (encounterId: string, afterSequence: number) => Promise<CombatEvent[]>;
  submit: (command: CommandEnvelope) => Promise<CommandOutcome>;
};

export type SendCommand = (payload: CombatCommand, actor: ParticipantId | null) => Promise<Accepted | null>;

/** One exclusive operation (including multi-command chains) per encounter view. */
export class CommandDispatcher {
  private snapshot: CombatSnapshot | null = null;
  private events: CombatEvent[] = [];
  private busy = false;
  private backgroundRoll: RollKind | null = null;
  private recovery: Recovery | null = { kind: "refresh", minimumRevision: 0 };
  private failure: DispatchFailure | null = null;
  private attack: AttackContinuation | null = null;

  constructor(
    private readonly encounterId: string,
    private readonly transport: CombatTransport,
    private readonly onChange: (view: DispatchView) => void,
    private readonly recoveryStore?: CommandRecoveryStore,
  ) {
    const checkpoint = recoveryStore?.read(encounterId);
    if (checkpoint) {
      this.recovery = checkpoint.recovery;
      this.attack = checkpoint.attack;
    }
  }

  get view(): DispatchView {
    return { snapshot: this.snapshot, events: this.events, busy: this.busy,
      recovery: this.recovery?.kind ?? null, failure: this.failure, backgroundRoll: this.backgroundRoll };
  }

  get current(): CombatSnapshot | null {
    return this.snapshot;
  }

  get available(): boolean {
    return !this.busy && this.recovery === null && this.snapshot !== null;
  }

  private publish(): void {
    this.recoveryStore?.write(this.encounterId, this.recovery ?
      { recovery: this.recovery, attack: this.attack } : null);
    this.onChange(this.view);
  }

  private async synchronize(minimumRevision = 0): Promise<boolean> {
    // An independent snapshot and event query can straddle another writer.
    // Retry once with a full journal; never publish an inconsistent pair.
    minimumRevision = Math.max(minimumRevision, this.snapshot?.revision ?? 0,
      this.recovery?.kind === "refresh" ? this.recovery.minimumRevision : 0);
    this.recovery = { kind: "refresh", minimumRevision };
    try {
      for (const full of [false, true]) {
        const prefix = full ? [] : this.events;
        const base = prefix.at(-1);
        const fresh = await this.transport.snapshot(this.encounterId);
        const delta = await this.transport.events(this.encounterId, base?.metadata.sequence ?? 0);
        if (fresh.encounterId !== this.encounterId ||
            fresh.revision < Math.max(minimumRevision, this.snapshot?.revision ?? 0) ||
            !journalMatchesSnapshot(fresh, base, delta)) {
          continue;
        }
        this.snapshot = fresh;
        this.events = [...prefix, ...delta];
        this.recovery = null;
        this.publish();
        return true;
      }
      this.failure = { kind: "inconsistent" };
    } catch (error) {
      this.failure = { kind: "ipc", error };
    }
    this.publish();
    return false;
  }

  private async submitEnvelope(command: CommandEnvelope, retryUnknown = false): Promise<Accepted | null> {
    let outcome: CommandOutcome;
    try {
      outcome = await this.transport.submit(command);
    } catch (error) {
      // These gateway errors occur before commit. An earlier unknown attempt
      // is still ambiguous, so only classify a first attempt as definitive.
      const code = asTransportError(error)?.code;
      if (!retryUnknown && (code === "ENCOUNTER_NOT_FOUND" || code === "EVENT_ID_GENERATION" || code === "INVALID_STATE")) {
        if (this.attack?.declaration.commandId === command.commandId) this.attack = null;
        this.recovery = { kind: "refresh", minimumRevision: this.snapshot?.revision ?? 0 };
      } else {
        this.recovery = { kind: "unknown", command };
      }
      this.failure = { kind: "ipc", error };
      this.publish();
      return null;
    }
    this.recovery = null;
    if (outcome.outcome === "rejected") {
      const rejection: DispatchFailure = { kind: "rejected", command, outcome };
      // A stale roll command did not apply. Preserve the confirmed faces and
      // revalidate the continuation after an explicit recovery, not in a loop.
      if (this.attack?.accepted && command.payload.kind === "submitRoll" && outcome.code === "REVISION_CONFLICT") {
        this.recovery = { kind: "refresh", minimumRevision: outcome.currentRevision };
        this.failure = rejection;
        this.publish();
        return null;
      }
      this.attack = null;
      if (outcome.currentRevision !== this.snapshot?.revision || outcome.code === "REVISION_CONFLICT") {
        await this.synchronize(outcome.currentRevision);
      }
      this.failure = rejection;
      this.publish();
      return null;
    }
    if (this.attack?.declaration.commandId === command.commandId) {
      this.attack = { ...this.attack, accepted: true };
    } else if (command.payload.kind === "submitRoll") {
      // An acknowledged roll must never be resubmitted after a failed read.
      this.attack = null;
    }
    return await this.synchronize(outcome.revision) ? outcome : null;
  }

  async recover(): Promise<void> {
    if (this.busy || this.recovery === null) {
      return;
    }
    const recovery = this.recovery;
    this.busy = true;
    this.backgroundRoll = this.attack ? "attack" : null;
    this.failure = null;
    this.publish();
    try {
      if (recovery.kind === "unknown") {
        await this.submitEnvelope(recovery.command, true);
      } else {
        await this.synchronize(recovery.minimumRevision);
      }
      if (this.recovery === null && this.failure === null) await this.resumeAttack();
    } catch (error) {
      this.failOperation(error);
    } finally {
      this.backgroundRoll = null;
      this.busy = false;
      this.publish();
    }
  }

  /** Refresh a read model without sending a mutation. */
  async refresh(minimumRevision = 0): Promise<void> {
    if (!this.available) return;
    this.recovery = { kind: "refresh", minimumRevision: Math.max(minimumRevision, this.snapshot?.revision ?? 0) };
    await this.recover();
  }

  private async resumeAttack(): Promise<void> {
    const attack = this.attack;
    if (!attack?.accepted || this.recovery !== null || !this.snapshot) return;
    const actual = currentPending(this.snapshot);
    if (!actual?.rollRequest || actual.actor !== attack.pending.actor ||
        JSON.stringify(actual.id) !== JSON.stringify(attack.pending.id) ||
        JSON.stringify(actual.rollRequest) !== JSON.stringify(attack.pending.rollRequest)) {
      this.attack = null;
      this.failure = { kind: "continuationChanged" };
      return;
    }
    this.backgroundRoll = "attack";
    await this.submitEnvelope(buildCommand({
      commandId: newCommandId(), correlationId: newCorrelationId(),
      encounterId: this.encounterId, expectedRevision: this.snapshot.revision,
      actor: actual.actor, payload: { kind: "submitRoll", submission: attack.submission },
    }));
  }

  async confirmAttack(command: CommandEnvelope, pending: PendingResolution, submission: RollSubmission): Promise<void> {
    const current = this.current;
    const request = pending.rollRequest;
    if (!current || current.pending.length > 0 || current.revision !== command.expectedRevision ||
        current.encounterId !== command.encounterId || command.payload.kind !== "attack" ||
        command.actor !== pending.actor || request?.kind !== "attack" || submission.request !== request.id ||
        submission.mode === "manualTotal") return;
    if (submission.mode === "manualFaces" && (submission.policyOverride ||
        !parseManualFaces(submission.faces.map((group) => group.map(String)), request.groups))) return;
    await this.run(async (_send, sendPrepared) => {
      this.attack = structuredClone({ declaration: command, pending, submission, accepted: false });
      if (!(await sendPrepared(this.attack.declaration))) {
        if (this.recovery === null) this.attack = null;
        return;
      }
      await this.resumeAttack();
    }, "attack");
  }

  private failOperation(error: unknown): void {
    this.failure = { kind: "ipc", error };
    if (this.recovery === null && this.attack?.accepted) {
      this.recovery = { kind: "refresh", minimumRevision: this.snapshot?.revision ?? 0 };
    } else if (this.recovery === null) {
      this.attack = null;
    }
  }

  async run(
    operation: (send: SendCommand, sendPrepared: (command: CommandEnvelope) => Promise<Accepted | null>) => Promise<void>,
    backgroundRoll: RollKind | null = null,
  ): Promise<boolean> {
    if (!this.available) return false;
    this.busy = true;
    this.backgroundRoll = backgroundRoll;
    this.failure = null;
    this.publish();
    let halted = false;
    let sending = false;
    let active = true;
    const sendPrepared = async (command: CommandEnvelope): Promise<Accepted | null> => {
      const current = this.snapshot;
      if (!active || halted || sending || !current || this.recovery !== null) return null;
      if (command.encounterId !== current.encounterId || command.expectedRevision !== current.revision) {
        halted = true;
        return null;
      }
      sending = true;
      try {
        const result = await this.submitEnvelope(command);
        halted = result === null;
        return result;
      } finally {
        sending = false;
      }
    };
    const send: SendCommand = async (payload, actor) => {
      const current = this.snapshot;
      if (!current) return null;
      return sendPrepared(buildCommand({
        commandId: newCommandId(), correlationId: newCorrelationId(),
        encounterId: current.encounterId, expectedRevision: current.revision,
        actor, payload,
      }));
    };
    try {
      await operation(send, sendPrepared);
      return !halted && this.recovery === null && this.failure === null;
    } catch (error) {
      this.failOperation(error);
      return false;
    } finally {
      active = false;
      this.backgroundRoll = null;
      this.busy = false;
      this.publish();
    }
  }

}

/** The operator requested all missing initiative rolls; stop on first failure. */
export async function rollRemainingInitiative(dispatcher: CommandDispatcher): Promise<void> {
  await dispatcher.run(async (send) => {
    const initial = dispatcher.current;
    if (!initial || !initiativeReadyForCommand(initial)) {
      return;
    }
    for (const id of remainingInitiative(initial)) {
      const current = dispatcher.current;
      if (!current || !initiativeReadyForCommand(current)) {
        return;
      }
      if (!remainingInitiative(current).includes(id)) {
        continue;
      }
      if (!(await send({ kind: "requestInitiativeRoll", participants: [id] }, null))) {
        return;
      }
      const refreshed = dispatcher.current;
      const pending = refreshed && currentPending(refreshed);
      if (!pending?.rollRequest || pending.rollRequest.kind !== "initiative" ||
          !pending.rollRequest.subjects.includes(id)) {
        return;
      }
      if (!(await send({ kind: "submitRoll", submission: { mode: "auto", request: pending.rollRequest.id } }, pending.actor))) {
        return;
      }
    }
  }, "initiative");
}

/** Hide only a roll owned by a live, successful background operation. A
 * recovery, rejection, or interrupted operation exposes the durable pending. */
export function visiblePending(view: DispatchView): PendingResolution | null {
  const pending = view.snapshot && currentPending(view.snapshot);
  return pending?.rollRequest && view.busy && view.recovery === null && view.failure === null &&
    pending.rollRequest.kind === view.backgroundRoll ? null : pending;
}

/** A manual initiative request is intentionally interactive, not a batch. */
export async function requestNextInitiative(dispatcher: CommandDispatcher): Promise<void> {
  await dispatcher.run(async (send) => {
    const current = dispatcher.current;
    if (!current || !initiativeReadyForCommand(current)) return;
    const participant = remainingInitiative(current)[0];
    if (participant) await send({ kind: "requestInitiativeRoll", participants: [participant] }, null);
  });
}

/** The preview is read-only. Only the operator's auto/manual roll confirmation
 * sends the declaration, using exactly the previewed envelope and request ID. */
export async function rollPreviewedAttack(
  dispatcher: CommandDispatcher, command: CommandEnvelope, pending: PendingResolution, submission: RollSubmission,
): Promise<void> {
  await dispatcher.confirmAttack(command, pending, submission);
}
