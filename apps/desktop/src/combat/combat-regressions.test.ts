import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { describe, it } from "vitest";
import type { CombatEvent } from "../generated/combat/CombatEvent";
import type { CombatSnapshot } from "../generated/combat/CombatSnapshot";
import type { CommandEnvelope } from "../generated/combat/CommandEnvelope";
import type { CommandOutcome } from "../generated/combat/CommandOutcome";
import type { MovementPreview } from "../generated/combat/MovementPreview";
import type { PendingResolution } from "../generated/combat/PendingResolution";
import type { RecordedRoll } from "../generated/combat/RecordedRoll";
import { CommandDispatcher, CommandRecoveryStore, requestNextInitiative, rollPreviewedAttack, rollRemainingInitiative,
  visiblePending, type CombatTransport, type DispatchView } from "./commandDispatcher";
import { buildCommand, LOCAL_OPERATOR_CONTROLLER } from "./commands";
import { readLegalActions } from "./actionRead";
import type { ActionQuery } from "../generated/combat/ActionQuery";
import {
  canConfirmMove, canStartEncounter, currentPending, extendMovePath,
  initiativeTotals, journalMatchesSnapshot, moveOrderItem, parseManualFaces,
  QueryGeneration, remainingInitiative, tiedInitiativeOrder,
} from "./combatSelectors";
import { asQueryError, asTransportError, classifyIpcFailure } from "./ipcErrors";

const fixtureUrl = (name: string) => new URL(`../../../../packages/contracts/combat/v1/fixtures/${name}`, import.meta.url);
const fixtureSnapshot = JSON.parse(readFileSync(fixtureUrl("ui-round-snapshot.json"), "utf8")) as CombatSnapshot;
const fixtureEvents = JSON.parse(readFileSync(fixtureUrl("ui-round-events.json"), "utf8")) as CombatEvent[];
const rollTemplate = fixtureSnapshot.rollResults.find((roll) => roll.request.kind === "initiative");
const pendingTemplate = fixtureEvents.find((event) => event.payload.kind === "rollRequested")?.payload;
if (!rollTemplate || !pendingTemplate || pendingTemplate.kind !== "rollRequested") {
  throw new Error("Missing initiative fixture");
}
const roll = rollTemplate;
const pending = pendingTemplate.pending;
const awaitCommand = { state: "awaitCommand" } as const;

function setupSnapshot(): CombatSnapshot {
  const snapshot = structuredClone(fixtureSnapshot);
  snapshot.revision = 0;
  snapshot.lastSequence = 0;
  snapshot.phase = { kind: "initiativeSetup", resolution: awaitCommand };
  snapshot.participants = snapshot.participants.flatMap((participant) =>
    [1, 2, 3].map((index) => ({ ...structuredClone(participant),
      id: `${participant.id.split("-")[0]}-${index}`, initiative: null })));
  snapshot.rollResults = [];
  snapshot.initiative = [];
  snapshot.turnOrder = [];
  snapshot.pending = [];
  snapshot.activeTurn = null;
  snapshot.gameTime = { round: 0, turn: null };
  return snapshot;
}

function recorded(subjects: string[], total: number): RecordedRoll {
  const actor = subjects[0];
  assert.ok(actor);
  return { ...structuredClone(roll), total,
    request: { ...structuredClone(roll.request), id: `roll-${actor}`, participantId: actor, subjects } };
}

function rollPending(actor: string): PendingResolution {
  const request = recorded([actor], 15).request;
  return { ...structuredClone(pending), actor,
    id: { kind: "roll", request: request.id }, rollRequest: request,
    operands: [{ kind: "participant", participant: actor }] };
}

function tiePending(ids: string[]): PendingResolution {
  return { ...structuredClone(pending), id: { kind: "decision", decision: "tie" },
    phase: "order-tied-initiative", decisionKind: "ruling", rollRequest: null,
    operands: ids.map((participant) => ({ kind: "participant", participant })) };
}

// A deterministic transport double for orchestration, not a second D&D engine.
// Real gateway rules, persistence, dice and reducer are covered by Rust tests.
class FakeTransport implements CombatTransport {
  state = setupSnapshot();
  journal: CombatEvent[] = [];
  commands: CommandEnvelope[] = [];
  cursors: number[] = [];
  receipts = new Map<string, CommandOutcome>();
  lostAck = false;
  lostAckFor: CommandEnvelope["payload"]["kind"] | null = null;
  submitError: unknown = null;
  rollError: unknown = null;
  beforeRollSubmit: (() => Promise<void>) | null = null;
  failReadAfterRoll = false;
  failRead = false;
  rejectNext = false;
  attackPreview: PendingResolution | null = null;
  inconsistentRead = false;
  gate: Promise<void> | null = null;

  snapshot = async (): Promise<CombatSnapshot> => {
    if (this.failRead) throw new Error("offline");
    const result = structuredClone(this.state);
    if (this.inconsistentRead) result.lastSequence++;
    return result;
  };

  events = async (_id: string, after: number): Promise<CombatEvent[]> => {
    this.cursors.push(after);
    return structuredClone(this.journal.filter((event) => event.metadata.sequence > after));
  };

  submit = async (command: CommandEnvelope): Promise<CommandOutcome> => {
    this.commands.push(structuredClone(command));
    if (this.gate) await this.gate;
    if (this.submitError !== null) throw this.submitError;
    if (command.payload.kind === "submitRoll" && this.rollError !== null) throw this.rollError;
    const previous = this.receipts.get(command.commandId);
    if (previous) return structuredClone(previous);
    if (command.payload.kind === "submitRoll" && this.beforeRollSubmit) {
      const advance = this.beforeRollSubmit;
      this.beforeRollSubmit = null;
      await advance();
      if (command.expectedRevision !== this.state.revision) {
        return { outcome: "rejected", code: "REVISION_CONFLICT", details: "concurrent write",
          currentRevision: this.state.revision };
      }
    }
    assert.equal(command.expectedRevision, this.state.revision);
    if (this.rejectNext) {
      this.rejectNext = false;
      return { outcome: "rejected", code: "INVALID_INITIATIVE", details: "test rejection",
        currentRevision: this.state.revision };
    }
    let payload: CombatEvent["payload"];
    switch (command.payload.kind) {
      case "requestInitiativeRoll": {
        const actor = command.payload.participants[0];
        assert.ok(actor);
        assert.ok(!initiativeTotals(this.state).has(actor));
        assert.equal(this.state.pending.length, 0);
        const next = rollPending(actor);
        this.state.pending = [next];
        assert.ok(next.rollRequest);
        this.state.phase = { kind: "initiativeSetup", resolution: { state: "awaitRoll", request: next.rollRequest.id } };
        payload = { kind: "rollRequested", pending: next };
        break;
      }
      case "attack": {
        const next = this.attackPreview;
        assert.ok(next?.rollRequest);
        assert.equal(command.actor, next.actor);
        this.state.pending = [structuredClone(next)];
        this.state.phase = { kind: "active", resolution: { state: "awaitRoll", request: next.rollRequest.id } };
        payload = { kind: "rollRequested", pending: structuredClone(next) };
        break;
      }
      case "submitRoll": {
        const next = currentPending(this.state);
        assert.ok(next?.rollRequest);
        assert.equal(command.actor, next.actor);
        assert.equal(command.payload.submission.request, next.rollRequest.id);
        const result = { ...recorded(next.rollRequest.subjects, 15), request: next.rollRequest };
        this.state.rollResults.push(result);
        this.state.pending = [];
        this.state.phase = next.rollRequest.kind === "initiative"
          ? { kind: "initiativeSetup", resolution: awaitCommand }
          : { kind: "active", resolution: awaitCommand };
        payload = { kind: "rollResolved", roll: result };
        break;
      }
      default:
        payload = { kind: "scenePhaseChanged", from: this.state.phase, to: this.state.phase };
    }
    this.state.revision++;
    this.state.lastSequence++;
    const event: CombatEvent = { metadata: {
      schemaVersion: 1, eventId: `event-${this.state.lastSequence}`, sequence: this.state.lastSequence,
      revision: this.state.revision, encounterId: this.state.encounterId,
      commandId: command.commandId, correlationId: command.correlationId, causationId: null,
      actor: command.actor, target: null, gameTime: this.state.gameTime, rule: null,
    }, payload };
    this.journal.push(event);
    const outcome: CommandOutcome = { outcome: "accepted", revision: this.state.revision,
      pending: structuredClone(this.state.pending), events: [event] };
    this.receipts.set(command.commandId, structuredClone(outcome));
    if (command.payload.kind === "submitRoll" && this.failReadAfterRoll) {
      this.failRead = true;
      this.failReadAfterRoll = false;
    }
    if (this.lostAck || this.lostAckFor === command.payload.kind) {
      this.lostAck = false;
      this.lostAckFor = null;
      throw new Error("response lost after commit");
    }
    return outcome;
  };
}

async function open(transport: FakeTransport, recoveryStore?: CommandRecoveryStore): Promise<CommandDispatcher> {
  const dispatcher = new CommandDispatcher(transport.state.encounterId, transport, () => undefined, recoveryStore);
  await dispatcher.recover();
  return dispatcher;
}

async function sendOnce(dispatcher: CommandDispatcher): Promise<boolean> {
  return dispatcher.run(async (send) => { await send({ kind: "beginInitiativeSetup" }, null); });
}

describe("initiative regressions BUG-001/002/004/005/006/013", () => {
  it("RT-01/02: registers six participants sequentially without render timing or repeats", async () => {
    const transport = new FakeTransport();
    const dispatcher = await open(transport);
    assert.ok(!canStartEncounter(transport.state));
    await rollRemainingInitiative(dispatcher);
    assert.ok(dispatcher.current);
    assert.equal(initiativeTotals(dispatcher.current).size, 6);
    assert.ok(canStartEncounter(dispatcher.current));
    assert.ok(dispatcher.current.participants.every((participant) => participant.initiative === null));
    assert.deepEqual(transport.commands.map((command) => command.expectedRevision), Array.from({ length: 12 }, (_, i) => i));
    assert.deepEqual(transport.cursors, [0, ...Array.from({ length: 12 }, (_, i) => i)]);
    await rollRemainingInitiative(dispatcher);
    assert.equal(transport.commands.length, 12);
  });

  it("RT-03: resumes after reopening a partially rolled encounter", async () => {
    const transport = new FakeTransport();
    const first = await open(transport);
    const id = transport.state.participants[0]?.id;
    assert.ok(id);
    await first.run(async (send) => {
      await send({ kind: "requestInitiativeRoll", participants: [id] }, null);
      assert.ok(first.current);
      const p = currentPending(first.current);
      assert.ok(p?.rollRequest);
      await send({ kind: "submitRoll", submission: { mode: "auto", request: p.rollRequest.id } }, p.actor);
    });
    const reopened = await open(transport);
    await rollRemainingInitiative(reopened);
    assert.equal(transport.commands.length, 12);
    assert.ok(reopened.current && canStartEncounter(reopened.current));
  });

  it("RT-04: projects grouped subjects and ignores non-initiative rolls", () => {
    const snapshot = setupSnapshot();
    snapshot.rollResults = [recorded(["goblin-1", "goblin-2", "goblin-3"], 15),
      { ...recorded(["hero-1"], 17), request: { ...recorded(["hero-1"], 17).request, kind: "attack" } }];
    assert.deepEqual([...initiativeTotals(snapshot)], [["goblin-1", 15], ["goblin-2", 15], ["goblin-3", 15]]);
    assert.deepEqual(remainingInitiative(snapshot), ["hero-1", "hero-2", "hero-3"]);
  });

  it("RT-05/13: selects only the stack top and allows a full tie permutation", () => {
    const snapshot = setupSnapshot();
    const tie = tiePending(["goblin-1", "hero-1", "goblin-2"]);
    snapshot.pending = [rollPending("hero-1"), tie];
    assert.equal(currentPending(snapshot), tie);
    assert.equal(currentPending(snapshot)?.rollRequest, null);
    const order = tiedInitiativeOrder(tie);
    assert.ok(order);
    assert.deepEqual(moveOrderItem(order, 2, -1), ["goblin-1", "goblin-2", "hero-1"]);
    assert.equal(moveOrderItem(order, 0, -1), order);
    assert.ok(!canStartEncounter(snapshot));
  });

  it("stops a batch at the first rejection and retains details", async () => {
    const transport = new FakeTransport();
    const dispatcher = await open(transport);
    transport.rejectNext = true;
    await rollRemainingInitiative(dispatcher);
    assert.equal(transport.commands.length, 1);
    assert.equal(dispatcher.view.failure?.kind, "rejected");
    if (dispatcher.view.failure?.kind === "rejected") assert.equal(dispatcher.view.failure.outcome.details, "test rejection");
    await rollRemainingInitiative(dispatcher);
    assert.ok(dispatcher.current && canStartEncounter(dispatcher.current));
  });
});

describe("command recovery BUG-003/007/012 and RISK-002", () => {
  it("RT-06: blocks overlapping operations synchronously", async () => {
    const transport = new FakeTransport();
    const dispatcher = await open(transport);
    let release!: () => void;
    transport.gate = new Promise<void>((resolve) => { release = resolve; });
    const first = sendOnce(dispatcher);
    assert.equal(await sendOnce(dispatcher), false);
    assert.equal(transport.commands.length, 1);
    release();
    assert.equal(await first, true);
    assert.equal(dispatcher.available, true);
  });

  it("RT-07: retries the exact envelope after a lost commit response", async () => {
    const transport = new FakeTransport();
    const dispatcher = await open(transport);
    transport.lostAck = true;
    assert.equal(await sendOnce(dispatcher), false);
    assert.equal(dispatcher.view.recovery, "unknown");
    assert.equal(await sendOnce(dispatcher), false);
    await dispatcher.recover();
    assert.equal(transport.journal.length, 1);
    assert.equal(transport.commands.length, 2);
    assert.deepEqual(transport.commands[0], transport.commands[1]);
    assert.equal(dispatcher.current?.revision, 1);
    assert.equal(dispatcher.available, true);
  });

  it("RT-08: accepted write with failed refresh stops chain; recovery reads only", async () => {
    const transport = new FakeTransport();
    const dispatcher = await open(transport);
    transport.failRead = true;
    await rollRemainingInitiative(dispatcher);
    assert.equal(transport.commands.length, 1);
    assert.equal(dispatcher.view.recovery, "refresh");
    assert.equal(await sendOnce(dispatcher), false);
    transport.failRead = false;
    await dispatcher.recover();
    assert.equal(transport.commands.length, 1);
    assert.ok(dispatcher.current && currentPending(dispatcher.current)?.rollRequest);
    assert.equal(dispatcher.available, true);
  });

  it("RT-08: does not publish an inconsistent journal/snapshot pair", async () => {
    const transport = new FakeTransport();
    const dispatcher = await open(transport);
    const before = dispatcher.current;
    transport.inconsistentRead = true;
    assert.equal(await sendOnce(dispatcher), false);
    assert.equal(dispatcher.current, before);
    assert.equal(dispatcher.view.failure?.kind, "inconsistent");
    assert.equal(dispatcher.view.recovery, "refresh");
    transport.inconsistentRead = false;
    await dispatcher.recover();
    assert.equal(dispatcher.current?.lastSequence, 1);
  });

  it("REV-001: definitive pre-commit failures require reads, not command replay", async () => {
    for (const code of ["ENCOUNTER_NOT_FOUND", "EVENT_ID_GENERATION", "INVALID_STATE"]) {
      const transport = new FakeTransport();
      const dispatcher = await open(transport);
      transport.submitError = { code, message: "definitive failure" };
      transport.failRead = true;
      assert.equal(await sendOnce(dispatcher), false);
      assert.equal(dispatcher.view.recovery, "refresh");
      await dispatcher.recover();
      assert.equal(dispatcher.view.recovery, "refresh");
      assert.equal(dispatcher.view.busy, false);
      assert.equal(transport.commands.length, 1);
      transport.failRead = false;
      await dispatcher.recover();
      assert.equal(dispatcher.available, true);
      assert.equal(transport.commands.length, 1);
      assert.equal(transport.journal.length, 0);
    }
  });

  it("REV-001: a storage failure remains ambiguous", async () => {
    const transport = new FakeTransport();
    const dispatcher = await open(transport);
    transport.submitError = { code: "STORAGE", message: "storage failure" };
    assert.equal(await sendOnce(dispatcher), false);
    assert.equal(dispatcher.view.recovery, "unknown");
    transport.submitError = null;
    await dispatcher.recover();
    assert.deepEqual(transport.commands[1], transport.commands[0]);
    assert.equal(transport.journal.length, 1);
  });

  it("REV-001: a failed unknown retry retains the envelope across encounter views", async () => {
    const transport = new FakeTransport();
    const store = new CommandRecoveryStore();
    const dispatcher = await open(transport, store);
    transport.lostAck = true;
    assert.equal(await sendOnce(dispatcher), false);
    transport.submitError = { code: "ENCOUNTER_NOT_FOUND", message: "not found" };
    await dispatcher.recover();
    assert.equal(dispatcher.view.recovery, "unknown");
    assert.equal(dispatcher.view.busy, false);
    assert.equal(await sendOnce(dispatcher), false);
    // Opening a different encounter must not replay the retained command.
    const other = new FakeTransport();
    other.state.encounterId = "other-encounter";
    assert.equal((await open(other, store)).available, true);
    assert.equal(other.commands.length, 0);
    transport.submitError = null;
    const reopened = await open(transport, store);
    assert.equal(reopened.available, true);
    assert.equal(transport.commands.length, 3);
    assert.deepEqual(transport.commands[1], transport.commands[0]);
    assert.deepEqual(transport.commands[2], transport.commands[0]);
    assert.equal(transport.journal.length, 1);
    assert.equal(store.read(transport.state.encounterId), undefined);
  });

  it("REV-003: refreshing requires the reported revision and sends no mutation", async () => {
    const transport = new FakeTransport();
    const dispatcher = await open(transport);
    await dispatcher.refresh(1);
    assert.equal(dispatcher.view.recovery, "refresh");
    assert.equal(dispatcher.current?.revision, 0);
    assert.equal(transport.commands.length, 0);
    const other = await open(transport);
    assert.equal(await sendOnce(other), true);
    await dispatcher.recover();
    assert.equal(dispatcher.available, true);
    assert.equal(dispatcher.current?.revision, 1);
    assert.equal(transport.commands.length, 1);
  });

  it("checks delta continuity, command revision and encounter", () => {
    assert.ok(journalMatchesSnapshot(fixtureSnapshot, undefined, fixtureEvents));
    assert.ok(journalMatchesSnapshot(fixtureSnapshot, fixtureEvents[9], fixtureEvents.slice(10)));
    assert.ok(!journalMatchesSnapshot(fixtureSnapshot, undefined, fixtureEvents.slice(1)));
    assert.ok(!journalMatchesSnapshot(fixtureSnapshot, undefined, fixtureEvents.slice(0, -1)));
  });
});

describe("manual rolls, movement and typed errors BUG-008/009/010/011, RISK-004", () => {
  it("RT-09: strictly validates each face and group shape", () => {
    const groups = [{ sides: 20, count: 1, label: null }];
    for (const raw of ["13", "1", "20"]) assert.deepEqual(parseManualFaces([[raw]], groups), [[Number(raw)]]);
    for (const raw of ["13.9", "1e1", "", "0", "21", "Infinity", "+13", "-1", "0x10"]) {
      assert.equal(parseManualFaces([[raw]], groups), null);
    }
    assert.equal(parseManualFaces([], groups), null);
    assert.equal(parseManualFaces([["1", "2"]], groups), null);
    assert.equal(parseManualFaces([["1"], ["2"]], groups), null);
  });

  it("RT-10/11: final drop cell must be part of the exact approved path", () => {
    const origin = { x: 0, y: 0 };
    const first = { x: 1, y: 0 };
    const end = { x: 2, y: 0 };
    const path = extendMovePath([first], origin, end);
    assert.deepEqual(path, [first, end]);
    assert.ok(path);
    const preview: MovementPreview = { revision: 5, status: "available", reasonCodes: [], totalCostFeet: 10, budgetFeet: 30,
      steps: [{ from: origin, to: first, costFeet: 5, difficult: false }, { from: first, to: end, costFeet: 5, difficult: false }] };
    assert.ok(canConfirmMove(path, preview, 5));
    assert.ok(!canConfirmMove(path, null, 5));
    assert.ok(!canConfirmMove(path, preview, 6));
    assert.ok(!canConfirmMove([first], preview, 5));
    assert.ok(!canConfirmMove(path, { ...preview, status: "unavailable" }, 5));
    assert.ok(!canConfirmMove(path, { ...preview, status: "requiresRuling" }, 5));
    assert.equal(extendMovePath([first], origin, { x: 5, y: 5 }), null);
    assert.deepEqual(extendMovePath(path, origin, first), [first]);
    assert.deepEqual(extendMovePath(path, origin, origin), []);
  });

  it("RT-12: stale requests cannot win over a later selection or cancel", () => {
    const generation = new QueryGeneration();
    const first = generation.next();
    const second = generation.next();
    assert.ok(generation.isCurrent(second));
    assert.ok(!generation.isCurrent(first));
    generation.next();
    assert.ok(!generation.isCurrent(second));
  });

  it("rejects malformed or ambiguous IPC errors", () => {
    for (const invalid of [{ code: "REVISION_CONFLICT" }, { code: "REVISION_CONFLICT", currentRevision: -1 },
      { code: "REVISION_CONFLICT", currentRevision: 1.1 }, { code: "REVISION_CONFLICT", currentRevision: 0x1_0000_0000 },
      { code: "REVISION_CONFLICT", currentRevision: "1" }, { code: "STORAGE", message: "error" },
      { code: "UNAUTHORIZED", extra: true }, null]) assert.equal(asQueryError(invalid), null);
    assert.deepEqual(asQueryError({ code: "REVISION_CONFLICT", currentRevision: 2 }), { code: "REVISION_CONFLICT", currentRevision: 2 });
    assert.deepEqual(asQueryError({ code: "STORAGE" }), { code: "STORAGE" });
    assert.equal(asTransportError({ code: "STORAGE" }), null);
    assert.equal(asTransportError({ code: "STORAGE", message: "safe", extra: 1 }), null);
    assert.equal(classifyIpcFailure({ code: "STORAGE", message: "safe" }).kind, "transport");
    assert.equal(classifyIpcFailure({ code: "STORAGE" }).kind, "query");
    assert.equal(classifyIpcFailure({ code: "REVISION_CONFLICT" }).kind, "unknown");
  });
});


describe("interactive and background rolls (BUG-016, FEATURE-001/003)", () => {
  it("never exposes initiative dialogs during a successful automatic batch", async () => {
    const transport = new FakeTransport();
    const views: DispatchView[] = [];
    const dispatcher = new CommandDispatcher(transport.state.encounterId, transport, (view) => views.push(view));
    await dispatcher.recover();
    await rollRemainingInitiative(dispatcher);
    const intermediate = views.filter((view) => view.snapshot?.pending.length);
    assert.equal(intermediate.length, 6);
    assert.ok(intermediate.every((view) => view.backgroundRoll === "initiative" && visiblePending(view) === null));
    assert.ok(dispatcher.current && canStartEncounter(dispatcher.current));
  });

  it("shows a durable pending after automatic roll rejection", async () => {
    const transport = new FakeTransport();
    let rejected = false;
    const dispatcher = new CommandDispatcher(transport.state.encounterId, transport, (view) => {
      if (!rejected && view.backgroundRoll === "initiative" && view.snapshot?.pending.length) {
        transport.rejectNext = true;
        rejected = true;
      }
    });
    await dispatcher.recover();
    await rollRemainingInitiative(dispatcher);
    assert.equal(transport.commands.length, 2);
    assert.equal(dispatcher.view.failure?.kind, "rejected");
    assert.equal(dispatcher.view.backgroundRoll, null);
    assert.equal(visiblePending(dispatcher.view)?.rollRequest?.kind, "initiative");
  });

  it("requests exactly one visible interactive initiative roll", async () => {
    const transport = new FakeTransport();
    const dispatcher = await open(transport);
    await requestNextInitiative(dispatcher);
    assert.equal(transport.commands.length, 1);
    assert.equal(dispatcher.view.backgroundRoll, null);
    assert.equal(visiblePending(dispatcher.view)?.rollRequest?.kind, "initiative");
    await requestNextInitiative(dispatcher);
    assert.equal(transport.commands.length, 1);
  });

  function attackDraft(transport: FakeTransport): { command: CommandEnvelope; preview: PendingResolution } {
    transport.state.phase = { kind: "active", resolution: awaitCommand };
    const command = buildCommand({ commandId: "preview-attack", correlationId: "preview-correlation",
      encounterId: transport.state.encounterId, expectedRevision: transport.state.revision,
      actor: "goblin-1", payload: { kind: "attack", attack: "scimitar", target: "hero-1",
        abilityChoice: null, twoHanded: false, thrown: false, advantageSources: [], disadvantageSources: [] } });
    const preview = rollPending("goblin-1");
    assert.ok(preview.rollRequest);
    preview.rollRequest = { ...preview.rollRequest, kind: "attack" };
    transport.attackPreview = preview;
    return { command, preview };
  }

  it("commits the exact preview envelope and submits the confirmed faces only once", async () => {
    const transport = new FakeTransport();
    const { command, preview } = attackDraft(transport);
    const views: DispatchView[] = [];
    const dispatcher = new CommandDispatcher(transport.state.encounterId, transport, (view) => views.push(view));
    await dispatcher.recover();
    const request = preview.rollRequest;
    assert.ok(request);
    await rollPreviewedAttack(dispatcher, command, preview, { mode: "manualFaces", request: request.id,
      faces: [[14]], policyOverride: false });
    assert.equal(transport.commands.length, 2);
    assert.deepEqual(transport.commands[0], command);
    assert.deepEqual(transport.commands[1]?.payload, { kind: "submitRoll",
      submission: { mode: "manualFaces", request: request.id, faces: [[14]], policyOverride: false } });
    const intermediates = views.filter((view) => view.snapshot?.pending.length);
    assert.ok(intermediates.length > 0);
    assert.ok(intermediates.every((view) => visiblePending(view) === null));
    await rollPreviewedAttack(dispatcher, command, preview, { mode: "auto", request: request.id });
    assert.equal(transport.commands.length, 2);
  });

  it("rejects malformed or stale pre-roll confirmation without committing the attack", async () => {
    const transport = new FakeTransport();
    const { command, preview } = attackDraft(transport);
    const dispatcher = await open(transport);
    const request = preview.rollRequest;
    assert.ok(request);
    for (const faces of [[[0]], [[21]], [[13.9]], [[]], [[1, 2]]]) {
      await rollPreviewedAttack(dispatcher, command, preview, { mode: "manualFaces", request: request.id,
        faces, policyOverride: false });
    }
    await rollPreviewedAttack(dispatcher, command, preview, { mode: "auto", request: "wrong-roll" });
    await rollPreviewedAttack(dispatcher, { ...command, expectedRevision: 42 }, preview, { mode: "auto", request: request.id });
    assert.equal(transport.commands.length, 0);
    assert.equal(transport.journal.length, 0);
    assert.equal(dispatcher.current?.revision, 0);
  });

  it("REV-002: resumes the confirmed automatic roll after a lost declaration ACK", async () => {
    const transport = new FakeTransport();
    const { command, preview } = attackDraft(transport);
    const dispatcher = await open(transport);
    assert.ok(preview.rollRequest);
    transport.lostAck = true;
    await rollPreviewedAttack(dispatcher, command, preview, { mode: "auto", request: preview.rollRequest.id });
    assert.equal(transport.commands.length, 1);
    assert.equal(dispatcher.view.recovery, "unknown");
    await dispatcher.recover();
    assert.deepEqual(transport.commands[1], command);
    assert.deepEqual(transport.commands[2]?.payload, { kind: "submitRoll",
      submission: { mode: "auto", request: preview.rollRequest.id } });
    assert.equal(transport.journal.length, 2);
    assert.equal(dispatcher.available, true);
    assert.equal(visiblePending(dispatcher.view), null);
  });

  it("REV-002: keeps confirmed manual faces across a lost declaration ACK and reopening", async () => {
    const transport = new FakeTransport();
    const { command, preview } = attackDraft(transport);
    const store = new CommandRecoveryStore();
    const dispatcher = await open(transport, store);
    assert.ok(preview.rollRequest);
    const submission = { mode: "manualFaces", request: preview.rollRequest.id, faces: [[14]], policyOverride: false } as const;
    // The operator's values are retained independently of the dialog lifetime.
    const faces = [[14]];
    transport.lostAck = true;
    await rollPreviewedAttack(dispatcher, command, preview, { ...submission, faces });
    const entered = faces[0];
    assert.ok(entered);
    entered[0] = 2;
    const reopened = await open(transport, store);
    assert.deepEqual(transport.commands[1], command);
    assert.deepEqual(transport.commands[2]?.payload, { kind: "submitRoll", submission });
    assert.equal(transport.journal.length, 2);
    assert.equal(reopened.available, true);
    assert.equal(store.read(transport.state.encounterId), undefined);
  });

  it("REV-002: acknowledged declaration with failed refresh resumes without redeclaring", async () => {
    const transport = new FakeTransport();
    const { command, preview } = attackDraft(transport);
    const store = new CommandRecoveryStore();
    const dispatcher = await open(transport, store);
    assert.ok(preview.rollRequest);
    const submission = { mode: "manualFaces", request: preview.rollRequest.id, faces: [[13]], policyOverride: false } as const;
    transport.failRead = true;
    await rollPreviewedAttack(dispatcher, command, preview, { ...submission, faces: [[13]] });
    assert.equal(dispatcher.view.recovery, "refresh");
    assert.equal(transport.commands.length, 1);
    transport.failRead = false;
    const reopened = await open(transport, store);
    assert.deepEqual(transport.commands[1]?.payload, { kind: "submitRoll", submission });
    assert.equal(transport.commands.length, 2);
    assert.equal(transport.journal.length, 2);
    assert.equal(reopened.available, true);
  });

  it("REV-002: a lost roll ACK retries only the exact roll envelope", async () => {
    const transport = new FakeTransport();
    const { command, preview } = attackDraft(transport);
    const store = new CommandRecoveryStore();
    const dispatcher = await open(transport, store);
    assert.ok(preview.rollRequest);
    transport.lostAckFor = "submitRoll";
    await rollPreviewedAttack(dispatcher, command, preview, { mode: "manualFaces", request: preview.rollRequest.id,
      faces: [[12]], policyOverride: false });
    assert.equal(dispatcher.view.recovery, "unknown");
    assert.equal(transport.journal.length, 2);
    const reopened = await open(transport, store);
    assert.equal(transport.commands.length, 3);
    assert.deepEqual(transport.commands[2], transport.commands[1]);
    assert.equal(transport.journal.length, 2);
    assert.equal(reopened.available, true);
  });

  it("REV-002: an acknowledged roll is not repeated when its snapshot read fails", async () => {
    const transport = new FakeTransport();
    const { command, preview } = attackDraft(transport);
    const dispatcher = await open(transport);
    assert.ok(preview.rollRequest);
    transport.failReadAfterRoll = true;
    await rollPreviewedAttack(dispatcher, command, preview, { mode: "auto", request: preview.rollRequest.id });
    assert.equal(dispatcher.view.recovery, "refresh");
    assert.equal(transport.journal.length, 2);
    transport.failRead = false;
    await dispatcher.recover();
    assert.equal(transport.commands.length, 2);
    assert.equal(dispatcher.available, true);
  });

  it("REV-002: a definitively failed roll retains manual faces until retry", async () => {
    const transport = new FakeTransport();
    const { command, preview } = attackDraft(transport);
    const dispatcher = await open(transport);
    assert.ok(preview.rollRequest);
    transport.rollError = { code: "EVENT_ID_GENERATION", message: "ID generation failed" };
    await rollPreviewedAttack(dispatcher, command, preview, { mode: "manualFaces", request: preview.rollRequest.id,
      faces: [[11]], policyOverride: false });
    assert.equal(dispatcher.view.recovery, "refresh");
    assert.equal(transport.journal.length, 1);
    transport.rollError = null;
    await dispatcher.recover();
    assert.equal(transport.commands.length, 3);
    assert.deepEqual(transport.commands[2]?.payload, transport.commands[1]?.payload);
    assert.equal(transport.journal.length, 2);
    assert.equal(dispatcher.available, true);
  });

  it("REV-002: retries a rejected stale roll only after revalidating its request", async () => {
    const transport = new FakeTransport();
    const { command, preview } = attackDraft(transport);
    const dispatcher = await open(transport);
    assert.ok(preview.rollRequest);
    transport.beforeRollSubmit = async () => {
      // Model another writer advancing the revision while preserving pending.
      const other = await open(transport);
      await other.run(async (send) => {
        await send({ kind: "pause" }, null);
        await send({ kind: "resume" }, null);
      });
    };
    await rollPreviewedAttack(dispatcher, command, preview, { mode: "manualFaces", request: preview.rollRequest.id,
      faces: [[16]], policyOverride: false });
    assert.equal(dispatcher.view.recovery, "refresh");
    assert.equal(transport.commands.length, 4);
    assert.equal(transport.journal.length, 3);
    await dispatcher.recover();
    const stale = transport.commands[1];
    const retried = transport.commands[4];
    assert.ok(stale && retried);
    assert.deepEqual(retried.payload, stale.payload);
    assert.notEqual(retried.commandId, stale.commandId);
    assert.equal(retried.expectedRevision, 3);
    assert.equal(transport.journal.length, 4);
    assert.equal(dispatcher.available, true);
  });

  it("REV-002: never sends retained faces when another writer resolved the request", async () => {
    const transport = new FakeTransport();
    const { command, preview } = attackDraft(transport);
    const dispatcher = await open(transport);
    assert.ok(preview.rollRequest);
    transport.failRead = true;
    await rollPreviewedAttack(dispatcher, command, preview, { mode: "manualFaces", request: preview.rollRequest.id,
      faces: [[14]], policyOverride: false });
    assert.equal(dispatcher.view.recovery, "refresh");
    transport.failRead = false;
    const other = await open(transport);
    const request = preview.rollRequest.id;
    await other.run(async (send) => {
      await send({ kind: "submitRoll", submission: { mode: "auto", request } }, preview.actor);
    });
    await dispatcher.recover();
    assert.equal(transport.commands.length, 2);
    assert.equal(transport.journal.length, 2);
    assert.equal(dispatcher.view.failure?.kind, "continuationChanged");
    assert.equal(dispatcher.available, true);
  });

  it("REV-002: rejection of the declaration does not send a roll on later reads", async () => {
    const transport = new FakeTransport();
    const { command, preview } = attackDraft(transport);
    const dispatcher = await open(transport);
    assert.ok(preview.rollRequest);
    transport.rejectNext = true;
    await rollPreviewedAttack(dispatcher, command, preview, { mode: "auto", request: preview.rollRequest.id });
    assert.equal(dispatcher.view.failure?.kind, "rejected");
    await dispatcher.refresh();
    assert.equal(transport.commands.length, 1);
    assert.equal(transport.journal.length, 0);
    assert.equal(dispatcher.available, true);
  });

  it("validates all individual dice in multiple typed damage groups", () => {
    const normal = [{ sides: 6, count: 2, label: "Slashing" }, { sides: 4, count: 1, label: "Fire" }];
    const critical = [{ sides: 6, count: 4, label: "Slashing" }, { sides: 4, count: 2, label: "Fire" }];
    assert.deepEqual(parseManualFaces([["2", "3"], ["4"]], normal), [[2, 3], [4]]);
    assert.deepEqual(parseManualFaces([["1", "2", "3", "4"], ["1", "2"]], critical), [[1, 2, 3, 4], [1, 2]]);
    assert.equal(parseManualFaces([["2", "3"], ["5"]], normal), null);
    assert.equal(parseManualFaces([["2", "3"], ["4"]], critical), null);
  });
});


describe("legal action read recovery (REV-003)", () => {
  const query: ActionQuery = { encounterId: "encounter", expectedRevision: 7, actor: "hero-1",
    source: { kind: "human", controllerId: LOCAL_OPERATOR_CONTROLLER } };

  it("exposes a failed read and accepts the retried read", async () => {
    const error = { code: "STORAGE" };
    const failed = await readLegalActions(query, async () => { throw error; }, () => true);
    assert.deepEqual(failed, { kind: "error", failure: { kind: "ipc", error }, minimumRevision: null });
    const options = { revision: 7, actions: [] };
    assert.deepEqual(await readLegalActions(query, async () => options, () => true), { kind: "ready", options });
  });

  it("distinguishes revision conflict from other query failures", async () => {
    const error = { code: "REVISION_CONFLICT", currentRevision: 9 };
    assert.deepEqual(await readLegalActions(query, async () => { throw error; }, () => true),
      { kind: "error", failure: { kind: "ipc", error }, minimumRevision: 9 });
    assert.deepEqual(await readLegalActions(query, async () => ({ revision: 8, actions: [] }), () => true),
      { kind: "error", failure: { kind: "inconsistent" }, minimumRevision: null });
  });

  it("ignores success and error from superseded requests", async () => {
    let current = true;
    const response = readLegalActions(query, async () => ({ revision: 7, actions: [] }), () => current);
    current = false;
    assert.equal(await response, null);
    assert.equal(await readLegalActions(query, async () => { throw { code: "REVISION_CONFLICT", currentRevision: 9 }; },
      () => false), null);
  });
});
