import { useCallback, useEffect, useRef, useState } from "react";
import type { ActionId } from "../generated/combat/ActionId";
import type { ActionOptions } from "../generated/combat/ActionOptions";
import type { CombatCommand } from "../generated/combat/CombatCommand";
import type { CombatEvent } from "../generated/combat/CombatEvent";
import type { CombatSnapshot } from "../generated/combat/CombatSnapshot";
import type { CommandOutcome } from "../generated/combat/CommandOutcome";
import type { DecisionChoice } from "../generated/combat/DecisionChoice";
import type { GridPosition } from "../generated/combat/GridPosition";
import type { MovementPreview } from "../generated/combat/MovementPreview";
import type { ParticipantId } from "../generated/combat/ParticipantId";
import type { PendingResolution } from "../generated/combat/PendingResolution";
import type { ReachableCell } from "../generated/combat/ReachableCell";
import type { RejectionCode } from "../generated/combat/RejectionCode";
import type { RollSubmission } from "../generated/combat/RollSubmission";
import type { MapScene, MapToken } from "../renderer/combatMap";
import type { CombatMapController } from "../renderer/combatMap";
import { buildCommand, newCommandId, newCorrelationId } from "./commands";
import { CombatLog } from "./CombatLog";
import { CombatMapView } from "./CombatMapView";
import type { Locale, Translations } from "./i18n";
import {
  classifyIpcFailure,
  combatDemoMap,
  combatDemoParticipant,
  combatEvents,
  combatLegalActions,
  combatPreviewMove,
  combatReachableCells,
  combatSnapshot,
  combatSubmit,
  combatValidTargets,
  type IpcFailure,
} from "./ipc";
import { text as localizedText } from "./labels";
import { PendingDialog } from "./PendingDialog";

type Failure =
  | { kind: "rejected"; code: RejectionCode; details: string }
  | { kind: "ipc"; failure: IpcFailure }
  | { kind: "webgl" };

type InteractionMode =
  | { kind: "idle" }
  | { kind: "placing"; participantId: ParticipantId }
  | {
      kind: "move";
      path: GridPosition[];
      preview: MovementPreview | null;
      reachable: ReachableCell[];
    }
  | { kind: "attack"; attackId: ActionId | null; targets: ParticipantId[] };

type EncounterViewProps = {
  encounterId: string;
  locale: Locale;
  t: Translations;
  onExit: () => void;
};

function sameCell(a: GridPosition, b: GridPosition): boolean {
  return a.x === b.x && a.y === b.y;
}

function isNeighbor(a: GridPosition, b: GridPosition): boolean {
  const dx = Math.abs(a.x - b.x);
  const dy = Math.abs(a.y - b.y);
  return dx <= 1 && dy <= 1 && dx + dy > 0;
}

export function EncounterView({
  encounterId,
  locale,
  t,
  onExit,
}: EncounterViewProps) {
  const [snapshot, setSnapshot] = useState<CombatSnapshot | null>(null);
  const [events, setEvents] = useState<CombatEvent[]>([]);
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<Failure | null>(null);
  const [mode, setMode] = useState<InteractionMode>({ kind: "idle" });
  const [cursor, setCursor] = useState<GridPosition | null>(null);
  const [actions, setActions] = useState<ActionOptions | null>(null);
  const mapController = useRef<CombatMapController | null>(null);

  const snapshotRef = useRef<CombatSnapshot | null>(null);
  snapshotRef.current = snapshot;
  const busyRef = useRef(false);
  busyRef.current = busy;

  const refresh = useCallback(async (): Promise<CombatSnapshot | null> => {
    try {
      const [fresh, journal] = await Promise.all([
        combatSnapshot(encounterId),
        combatEvents(encounterId),
      ]);
      setSnapshot(fresh);
      setEvents(journal);
      return fresh;
    } catch (error) {
      setFailure({ kind: "ipc", failure: classifyIpcFailure(error) });
      return null;
    }
  }, [encounterId]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  // Reset any in-flight interaction when the committed phase changes.
  const phaseKind = snapshot?.phase.kind ?? null;
  useEffect(() => {
    setMode({ kind: "idle" });
  }, [phaseKind]);

  // Legal actions are a pure read model for the active participant.
  const activeParticipant = snapshot?.activeTurn?.participant ?? null;
  useEffect(() => {
    const current = snapshot;
    if (!current || current.phase.kind !== "active" || !activeParticipant) {
      setActions(null);
      return;
    }
    let cancelled = false;
    combatLegalActions({
      encounterId: current.encounterId,
      expectedRevision: current.revision,
      actor: activeParticipant,
      source: { kind: "human", controllerId: "local-operator" },
    })
      .then((options) => {
        if (!cancelled) {
          setActions(options);
        }
      })
      .catch(() => {
        if (!cancelled) {
          setActions(null);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [snapshot, activeParticipant]);

  const submitPayload = useCallback(
    async (
      payload: CombatCommand,
      actor: ParticipantId | null,
    ): Promise<CommandOutcome | null> => {
      const current = snapshotRef.current;
      if (!current || busyRef.current) {
        return null;
      }
      setBusy(true);
      setFailure(null);
      try {
        const outcome = await combatSubmit(
          buildCommand({
            commandId: newCommandId(),
            encounterId: current.encounterId,
            expectedRevision: current.revision,
            actor,
            correlationId: newCorrelationId(),
            payload,
          }),
        );
        if (outcome.outcome === "accepted") {
          setMode({ kind: "idle" });
          await refresh();
        } else {
          setFailure({
            kind: "rejected",
            code: outcome.code,
            details: outcome.details,
          });
          if (outcome.code === "REVISION_CONFLICT") {
            await refresh();
          }
        }
        return outcome;
      } catch (error) {
        setFailure({ kind: "ipc", failure: classifyIpcFailure(error) });
        return null;
      } finally {
        setBusy(false);
      }
    },
    [refresh],
  );

  /** Roll every pending auto roll in the outcome chain (initiative helper). */
  const autoRollChain = useCallback(
    async (
      outcome: CommandOutcome | null,
      actor: ParticipantId,
    ): Promise<void> => {
      let pending: PendingResolution | undefined =
        outcome?.outcome === "accepted"
          ? outcome.pending.find((entry) => entry.rollRequest !== null)
          : undefined;
      while (pending?.rollRequest) {
        const next = await submitPayload(
          {
            kind: "submitRoll",
            submission: { mode: "auto", request: pending.rollRequest.id },
          },
          actor,
        );
        pending =
          next?.outcome === "accepted"
            ? next.pending.find((entry) => entry.rollRequest !== null)
            : undefined;
      }
    },
    [submitPayload],
  );

  const addDemoParticipant = async (
    definitionId: string,
    faction: string,
  ): Promise<void> => {
    const current = snapshotRef.current;
    if (!current) {
      return;
    }
    const count = current.participants.filter((participant) =>
      participant.id.startsWith(definitionId === "demo-hero" ? "hero" : "goblin"),
    ).length;
    const participantId = `${definitionId === "demo-hero" ? "hero" : "goblin"}-${count + 1}`;
    try {
      const participant = await combatDemoParticipant(
        definitionId,
        participantId,
        faction,
      );
      await submitPayload({ kind: "addParticipant", participant }, null);
    } catch (error) {
      setFailure({ kind: "ipc", failure: classifyIpcFailure(error) });
    }
  };

  const setDemoMap = async (): Promise<void> => {
    try {
      const map = await combatDemoMap();
      await submitPayload({ kind: "setMap", map }, null);
    } catch (error) {
      setFailure({ kind: "ipc", failure: classifyIpcFailure(error) });
    }
  };

  const rollInitiative = async (): Promise<void> => {
    const current = snapshotRef.current;
    if (!current) {
      return;
    }
    for (const participant of current.participants) {
      if (participant.initiative !== null) {
        continue;
      }
      const outcome = await submitPayload(
        {
          kind: "requestInitiativeRoll",
          participants: [participant.id],
        },
        null,
      );
      await autoRollChain(outcome, participant.id);
    }
  };

  const enterMoveMode = async (): Promise<void> => {
    const current = snapshotRef.current;
    if (!current || !activeParticipant) {
      return;
    }
    try {
      const options = await combatReachableCells({
        encounterId: current.encounterId,
        expectedRevision: current.revision,
        actor: activeParticipant,
      });
      setMode({ kind: "move", path: [], preview: null, reachable: options.cells });
    } catch (error) {
      setFailure({ kind: "ipc", failure: classifyIpcFailure(error) });
    }
  };

  const extendPath = useCallback(
    (cell: GridPosition) => {
      const current = snapshotRef.current;
      if (!current || !activeParticipant) {
        return;
      }
      const origin = current.participants.find(
        (participant) => participant.id === activeParticipant,
      )?.position;
      if (!origin) {
        return;
      }
      setMode((previous) => {
        if (previous.kind !== "move") {
          return previous;
        }
        const path = [...previous.path];
        const existing = path.findIndex((step) => sameCell(step, cell));
        if (existing >= 0) {
          path.length = existing;
        } else {
          const last = path.at(-1) ?? origin;
          if (!isNeighbor(last, cell)) {
            return previous;
          }
          path.push(cell);
        }
        return { ...previous, path, preview: null };
      });
    },
    [activeParticipant],
  );

  // The preview is a pure gateway query: legality and cost stay in Rust.
  const movePath = mode.kind === "move" ? mode.path : null;
  useEffect(() => {
    const current = snapshot;
    if (!current || !movePath || !activeParticipant) {
      return;
    }
    let cancelled = false;
    combatPreviewMove({
      encounterId: current.encounterId,
      expectedRevision: current.revision,
      actor: activeParticipant,
      path: movePath,
      mode: "walk",
    })
      .then((preview) => {
        if (!cancelled) {
          setMode((previous) =>
            previous.kind === "move" ? { ...previous, preview } : previous,
          );
        }
      })
      .catch(() => {
        if (!cancelled) {
          setMode((previous) =>
            previous.kind === "move" ? { ...previous, preview: null } : previous,
          );
        }
      });
    return () => {
      cancelled = true;
    };
  }, [snapshot, movePath, activeParticipant]);

  const confirmMove = async (): Promise<void> => {
    if (mode.kind !== "move" || mode.path.length === 0) {
      return;
    }
    if (mode.preview && mode.preview.status === "unavailable") {
      return;
    }
    await submitPayload(
      { kind: "move", path: mode.path, mode: "walk" },
      activeParticipant,
    );
  };

  const selectAttack = async (attackId: ActionId): Promise<void> => {
    const current = snapshotRef.current;
    if (!current || !activeParticipant) {
      return;
    }
    try {
      const options = await combatValidTargets({
        encounterId: current.encounterId,
        expectedRevision: current.revision,
        actor: activeParticipant,
        action: attackId,
      });
      setMode({ kind: "attack", attackId, targets: options.targets });
    } catch (error) {
      setFailure({ kind: "ipc", failure: classifyIpcFailure(error) });
    }
  };

  const confirmAttack = async (target: ParticipantId): Promise<void> => {
    if (mode.kind !== "attack" || mode.attackId === null) {
      return;
    }
    await submitPayload(
      {
        kind: "attack",
        attack: mode.attackId,
        target,
        abilityChoice: null,
        twoHanded: false,
        thrown: false,
        advantageSources: [],
        disadvantageSources: [],
      },
      activeParticipant,
    );
  };

  const handleCellClick = (cell: GridPosition): void => {
    setCursor(cell);
    if (busy) {
      return;
    }
    if (mode.kind === "placing") {
      void submitPayload(
        { kind: "placeParticipant", participant: mode.participantId, position: cell },
        null,
      );
      return;
    }
    if (mode.kind === "move") {
      extendPath(cell);
      return;
    }
    if (mode.kind === "attack") {
      const token = snapshot?.participants.find(
        (participant) =>
          participant.position !== null && sameCell(participant.position, cell),
      );
      if (token && mode.targets.includes(token.id)) {
        void confirmAttack(token.id);
      }
    }
  };

  const handleCellHover = (cell: GridPosition): void => {
    setCursor(cell);
    if (mode.kind === "move") {
      extendPath(cell);
    }
  };

  const handleTokenDrop = (tokenId: string): void => {
    if (mode.kind === "move" && tokenId === activeParticipant) {
      void confirmMove();
    }
  };

  const handleCancel = (): void => {
    setMode({ kind: "idle" });
  };

  const handleSubmitRoll = (
    submission: RollSubmission,
    actor: ParticipantId,
  ): void => {
    void submitPayload({ kind: "submitRoll", submission }, actor);
  };

  const handleResolveDecision = (
    decision: string,
    choice: DecisionChoice,
    actor: ParticipantId,
  ): void => {
    void submitPayload(
      { kind: "resolveDecision", decision, choice },
      actor,
    );
  };

  const actionAvailable = (command: string): boolean =>
    actions?.actions.some(
      (option) =>
        option.command === command &&
        (option.status === "available" || option.status === "requiresSelection"),
    ) ?? false;

  const scene: MapScene = {
    map: snapshot?.map ?? null,
    tokens: (snapshot?.participants ?? [])
      .filter((participant) => participant.position !== null)
      .map((participant): MapToken => {
        const position = participant.position ?? { x: 0, y: 0 };
        return {
          id: participant.id,
          position,
          label: participant.token.label,
          color: participant.token.color,
          hpCurrent: participant.hp.current,
          hpMaximum:
            participant.hp.baseMaximum + participant.hp.maximumModifier,
          active: participant.id === activeParticipant,
          targeted:
            mode.kind === "attack" && mode.targets.includes(participant.id),
          draggable:
            mode.kind === "move" && participant.id === activeParticipant,
        };
      }),
    reachable: mode.kind === "move" ? mode.reachable.map((cell) => cell.position) : [],
    previewPath: (() => {
      if (mode.kind !== "move" || mode.path.length === 0) {
        return [];
      }
      const origin =
        snapshot?.participants.find(
          (participant) => participant.id === activeParticipant,
        )?.position ?? mode.path.at(0);
      return origin ? [origin, ...mode.path] : mode.path;
    })(),
    previewValid: mode.kind === "move" ? mode.preview?.status !== "unavailable" : true,
    cursor,
    dragGhost: null,
  };

  const activeDefinition = snapshot?.definitions.find((definition) =>
    definition.id ===
    snapshot.participants.find(
      (participant) => participant.id === activeParticipant,
    )?.definition.id,
  );

  const pending = snapshot?.pending[0] ?? null;
  const initiativeByParticipant = new Map(
    (snapshot?.initiative ?? []).map((entry) => [entry.participant, entry.total]),
  );

  const failureText = (current: Failure): string => {
    switch (current.kind) {
      case "rejected":
        return `${t.errorRejected}: ${current.code}`;
      case "webgl":
        return t.webglInitError;
      case "ipc":
        switch (current.failure.kind) {
          case "transport":
            return `${t.errorTransport}: ${current.failure.error.code}`;
          case "query":
            return `${t.errorQuery}: ${current.failure.error.code}`;
          default:
            return t.errorUnknown;
        }
    }
  };

  if (!snapshot) {
    return (
      <div className="status-region" aria-live="polite" aria-busy="true">
        <p role="status">{t.statusBusy}</p>
        {failure ? (
          <p className="error-message" role="alert">
            {failureText(failure)}
          </p>
        ) : null}
      </div>
    );
  }

  const phase = snapshot.phase.kind;

  return (
    <div>
      <div className="status-region" aria-live="polite" aria-busy={busy}>
        <p role="status">
          {busy
            ? t.statusBusy
            : `${t.phase}: ${phase} · ${t.round}: ${snapshot.gameTime.round} · ${t.revision}: ${snapshot.revision}`}
        </p>
        {failure ? (
          <p className="error-message" role="alert">
            {failureText(failure)}
          </p>
        ) : null}
      </div>

      <div className="encounter-layout">
        <section aria-labelledby="map-heading" className="panel map-panel">
          <h2 id="map-heading">{t.combatHeading}</h2>
          <div className="button-row">
            <button
              type="button"
              onClick={() => mapController.current?.zoomBy(1.2)}
            >
              {t.zoomIn}
            </button>
            <button
              type="button"
              onClick={() => mapController.current?.zoomBy(1 / 1.2)}
            >
              {t.zoomOut}
            </button>
            <button
              type="button"
              onClick={() => mapController.current?.resetCamera()}
            >
              {t.resetCamera}
            </button>
            <button type="button" onClick={onExit}>
              {t.backToList}
            </button>
          </div>
          <CombatMapView
            label={t.mapLabel}
            scene={scene}
            callbacks={{
              onCellClick: handleCellClick,
              onCellHover: handleCellHover,
              onTokenDrop: handleTokenDrop,
              onCancel: handleCancel,
            }}
            controllerRef={mapController}
            onFailure={() => setFailure({ kind: "webgl" })}
          />
          {mode.kind === "move" ? (
            <p role="status">
              {t.moveHint}{" "}
              {mode.preview
                ? `${t.moveCost}: ${mode.preview.totalCostFeet} / ${t.moveBudget}: ${mode.preview.budgetFeet}`
                : ""}
              {mode.preview?.status === "unavailable" ? ` ${t.moveInvalid}` : ""}
            </p>
          ) : null}
          {mode.kind === "placing" ? <p role="status">{t.placingHint}</p> : null}
          {mode.kind === "attack" ? (
            <p role="status">
              {mode.targets.length > 0 ? t.selectTarget : t.noTargets}
            </p>
          ) : null}
        </section>

        <div className="side-column">
          <section aria-labelledby="roster-heading" className="panel">
            <h2 id="roster-heading">{t.rosterHeading}</h2>
            <ul className="roster">
              {snapshot.participants.map((participant) => (
                <li
                  key={participant.id}
                  className={
                    participant.id === activeParticipant
                      ? "roster-entry roster-active"
                      : "roster-entry"
                  }
                >
                  <strong>{participant.token.label}</strong> ({participant.faction}
                  ) · {t.hp} {participant.hp.current}/
                  {participant.hp.baseMaximum + participant.hp.maximumModifier}
                  {initiativeByParticipant.has(participant.id)
                    ? ` · ${initiativeByParticipant.get(participant.id)}`
                    : ""}
                  {participant.position === null ? (
                    <>
                      {" "}
                      · {t.unplaced}{" "}
                      {phase === "setup" ? (
                        <button
                          type="button"
                          disabled={busy}
                          onClick={() =>
                            setMode({
                              kind: "placing",
                              participantId: participant.id,
                            })
                          }
                        >
                          {t.placeParticipant}
                        </button>
                      ) : null}
                    </>
                  ) : null}
                </li>
              ))}
            </ul>
          </section>

          {phase === "setup" ? (
            <section aria-labelledby="setup-heading" className="panel">
              <h2 id="setup-heading">{t.setupHeading}</h2>
              <p>{t.setupHelp}</p>
              <div className="button-row">
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => void addDemoParticipant("demo-hero", "party")}
                >
                  {t.addHero}
                </button>
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => void addDemoParticipant("srd-goblin", "monsters")}
                >
                  {t.addGoblin}
                </button>
                <button
                  type="button"
                  disabled={busy || snapshot.map !== null}
                  onClick={() => void setDemoMap()}
                >
                  {t.setMap}
                </button>
                <button
                  type="button"
                  disabled={
                    busy ||
                    snapshot.participants.length === 0 ||
                    snapshot.participants.some(
                      (participant) => participant.position === null,
                    )
                  }
                  onClick={() =>
                    void submitPayload({ kind: "beginInitiativeSetup" }, null)
                  }
                >
                  {t.beginInitiative}
                </button>
              </div>
            </section>
          ) : null}

          {phase === "initiativeSetup" ? (
            <section aria-labelledby="initiative-heading" className="panel">
              <h2 id="initiative-heading">{t.setupHeading}</h2>
              <div className="button-row">
                <button
                  type="button"
                  disabled={
                    busy ||
                    snapshot.participants.every(
                      (participant) => participant.initiative !== null,
                    )
                  }
                  onClick={() => void rollInitiative()}
                >
                  {t.rollInitiative}
                </button>
                <button
                  type="button"
                  disabled={
                    busy ||
                    snapshot.participants.some(
                      (participant) => participant.initiative === null,
                    )
                  }
                  onClick={() =>
                    void submitPayload({ kind: "startEncounter" }, null)
                  }
                >
                  {t.startEncounter}
                </button>
              </div>
            </section>
          ) : null}

          {phase === "active" ? (
            <section aria-labelledby="actions-heading" className="panel">
              <h2 id="actions-heading">{t.actionsHeading}</h2>
              <p>
                {t.activeTurn}:{" "}
                <strong>
                  {activeParticipant
                    ? (snapshot.participants.find(
                        (participant) => participant.id === activeParticipant,
                      )?.token.label ?? activeParticipant)
                    : t.noActiveTurn}
                </strong>
              </p>
              <div className="button-row">
                {mode.kind === "move" ? (
                  <>
                    <button
                      type="button"
                      disabled={
                        busy ||
                        mode.path.length === 0 ||
                        mode.preview?.status === "unavailable"
                      }
                      onClick={() => void confirmMove()}
                    >
                      {t.confirmMove}
                    </button>
                    <button type="button" disabled={busy} onClick={handleCancel}>
                      {t.cancelMode}
                    </button>
                  </>
                ) : mode.kind === "attack" ? (
                  <button type="button" disabled={busy} onClick={handleCancel}>
                    {t.cancelMode}
                  </button>
                ) : (
                  <>
                    <button
                      type="button"
                      disabled={busy || !actionAvailable("move")}
                      onClick={() => void enterMoveMode()}
                    >
                      {t.move}
                    </button>
                    <button
                      type="button"
                      disabled={busy || !actionAvailable("dash")}
                      onClick={() =>
                        void submitPayload({ kind: "dash" }, activeParticipant)
                      }
                    >
                      {t.dash}
                    </button>
                    <button
                      type="button"
                      disabled={busy || !actionAvailable("endTurn")}
                      onClick={() =>
                        void submitPayload({ kind: "endTurn" }, activeParticipant)
                      }
                    >
                      {t.endTurn}
                    </button>
                  </>
                )}
              </div>
              {mode.kind !== "move" && activeDefinition ? (
                <div>
                  <h3>{t.selectAttack}</h3>
                  <div className="button-row">
                    {activeDefinition.attacks.map((attack) => (
                      <button
                        key={attack.id}
                        type="button"
                        disabled={busy || !actionAvailable("attack")}
                        onClick={() => void selectAttack(attack.id)}
                      >
                        {localizedText(attack.name, locale)}
                      </button>
                    ))}
                  </div>
                </div>
              ) : null}
              {mode.kind === "attack" && mode.targets.length > 0 ? (
                <div className="button-row">
                  {mode.targets.map((target) => (
                    <button
                      key={target}
                      type="button"
                      disabled={busy}
                      onClick={() => void confirmAttack(target)}
                    >
                      {snapshot.participants.find(
                        (participant) => participant.id === target,
                      )?.token.label ?? target}
                    </button>
                  ))}
                </div>
              ) : null}
            </section>
          ) : null}

          <p className="persistence-note">{t.persistenceNote}</p>
        </div>
      </div>

      <CombatLog events={events} snapshot={snapshot} locale={locale} t={t} />

      {pending ? (
        <PendingDialog
          pending={pending}
          locale={locale}
          t={t}
          busy={busy}
          onSubmitRoll={handleSubmitRoll}
          onResolveDecision={handleResolveDecision}
        />
      ) : null}
    </div>
  );
}
