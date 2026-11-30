import { useCallback, useEffect, useRef, useState } from "react";
import type { ActionId } from "../generated/combat/ActionId";
import type { CombatCommand } from "../generated/combat/CombatCommand";
import type { CommandEnvelope } from "../generated/combat/CommandEnvelope";
import type { PendingResolution } from "../generated/combat/PendingResolution";
import type { CombatSnapshot } from "../generated/combat/CombatSnapshot";
import type { DecisionChoice } from "../generated/combat/DecisionChoice";
import type { GridPosition } from "../generated/combat/GridPosition";
import type { MovementPreview } from "../generated/combat/MovementPreview";
import type { ParticipantId } from "../generated/combat/ParticipantId";
import type { ReachableCell } from "../generated/combat/ReachableCell";
import type { RollSubmission } from "../generated/combat/RollSubmission";
import type { MapScene, MapToken } from "../renderer/combatMap";
import type { CombatMapController } from "../renderer/combatMap";
import { buildCommand, LOCAL_OPERATOR_CONTROLLER, newCommandId, newCorrelationId } from "./commands";
import { stepCursor } from "../renderer/mapInput";
import { CommandDispatcher, CommandRecoveryStore, requestNextInitiative, rollPreviewedAttack, rollRemainingInitiative, visiblePending, type DispatchFailure, type DispatchView } from "./commandDispatcher";
import {
  canConfirmMove, canStartEncounter, extendMovePath,
  initiativeReadyForCommand, initiativeTotals, QueryGeneration,
  remainingInitiative, sameCell,
} from "./combatSelectors";
import { readLegalActions, type ActionReadResult } from "./actionRead";
import { CombatLog } from "./CombatLog";
import { CombatMapView } from "./CombatMapView";
import type { Locale, Translations } from "./i18n";
import {
  classifyIpcFailure,
  combatDemoMap,
  combatDemoParticipant,
  combatEvents,
  combatLegalActions,
  combatPreviewAttack,
  combatPreviewMove,
  combatReachableCells,
  combatSnapshot,
  combatSubmit,
  combatValidTargets,
} from "./ipc";
import { text as localizedText } from "./labels";
import { PendingDialog } from "./PendingDialog";

type Failure = DispatchFailure | { kind: "webgl" };

type ActionRead = { snapshot: CombatSnapshot } & ActionReadResult;

// A closed encounter view can be reopened without forgetting an ambiguous
// command or the confirmed roll that follows its declaration.
const recoveryStore = new CommandRecoveryStore();

type InteractionMode =
  | { kind: "idle" }
  | { kind: "placing"; participantId: ParticipantId }
  | {
      kind: "move";
      path: GridPosition[];
      preview: MovementPreview | null;
      previewError: boolean;
      reachable: ReachableCell[];
    }
  | { kind: "attack"; attackId: ActionId | null; targets: ParticipantId[] }
  | { kind: "attackPreview"; command: CommandEnvelope; pending: PendingResolution };

type EncounterViewProps = {
  encounterId: string;
  locale: Locale;
  t: Translations;
  onExit: () => void;
};

export function EncounterView({
  encounterId,
  locale,
  t,
  onExit,
}: EncounterViewProps) {
  const [failure, setFailure] = useState<Failure | null>(null);
  const [mode, renderMode] = useState<InteractionMode>({ kind: "idle" });
  const modeRef = useRef<InteractionMode>({ kind: "idle" });
  const queryGeneration = useRef(new QueryGeneration());
  const [cursor, renderCursor] = useState<GridPosition | null>(null);
  const cursorRef = useRef<GridPosition | null>(null);
  const setCursor = (cell: GridPosition | null): void => {
    cursorRef.current = cell;
    renderCursor(cell);
  };
  const [actionRead, setActionRead] = useState<ActionRead | null>(null);
  const actionConflictRetried = useRef(false);
  const mapController = useRef<CombatMapController | null>(null);
  const setMode = useCallback((next: InteractionMode) => {
    modeRef.current = next;
    renderMode(next);
  }, []);
  const resetMode = useCallback(() => {
    queryGeneration.current.next();
    setMode({ kind: "idle" });
  }, [setMode]);

  // The dispatcher owns the synchronous snapshot and lock. React state is
  // only its view, never the source of command revisions or exclusion.
  const [dispatchView, setDispatchView] = useState<DispatchView>({
    snapshot: null, events: [], busy: false, recovery: "refresh", failure: null, backgroundRoll: null,
  });
  const publishedSnapshot = useRef<CombatSnapshot | null>(null);
  const [dispatcher] = useState(() => new CommandDispatcher(encounterId, {
    snapshot: combatSnapshot,
    events: combatEvents,
    submit: combatSubmit,
  }, (next) => {
    setDispatchView(next);
    setFailure(next.failure);
    if (next.snapshot !== publishedSnapshot.current) {
      publishedSnapshot.current = next.snapshot;
      resetMode();
    } else if (next.busy) {
      queryGeneration.current.next();
    }
  }, recoveryStore));
  const { snapshot, events, recovery, busy: inFlight } = dispatchView;
  const busy = inFlight || recovery !== null;

  useEffect(() => {
    void dispatcher.recover();
  }, [dispatcher]);

  // Legal actions are a pure read model for the exact active snapshot.
  const activeParticipant = snapshot?.activeTurn?.participant ?? null;
  const currentActionRead = actionRead?.snapshot === snapshot ? actionRead : null;
  const actions = currentActionRead?.kind === "ready" ? currentActionRead.options : null;
  useEffect(() => {
    const current = snapshot;
    if (!current || current.phase.kind !== "active" || !activeParticipant ||
        current.pending.length > 0 || busy) {
      setActionRead(null);
      return;
    }
    let cancelled = false;
    setActionRead(null);
    const isCurrent = () => !cancelled && dispatcher.current === current && dispatcher.available;
    void readLegalActions({
      encounterId: current.encounterId,
      expectedRevision: current.revision,
      actor: activeParticipant,
      source: { kind: "human", controllerId: LOCAL_OPERATOR_CONTROLLER },
    }, combatLegalActions, isCurrent).then((result) => {
      if (!result || !isCurrent()) return;
      setActionRead({ snapshot: current, ...result });
      if (result.kind === "ready") {
        actionConflictRetried.current = false;
      } else if (result.minimumRevision !== null && !actionConflictRetried.current) {
        // Retry at most once until a successful read or an explicit retry.
        actionConflictRetried.current = true;
        void dispatcher.refresh(result.minimumRevision);
      }
    });
    return () => {
      cancelled = true;
    };
  }, [snapshot, activeParticipant, dispatcher, busy]);

  const retryActions = (): void => {
    actionConflictRetried.current = false;
    void dispatcher.refresh();
  };

  const submitPayload = async (payload: CombatCommand, actor: ParticipantId | null): Promise<void> => {
    if (dispatcher.current !== snapshot) {
      return;
    }
    await dispatcher.run(async (send) => {
      await send(payload, actor);
    });
  };

  const addDemoParticipant = async (definitionId: string, faction: string): Promise<void> => {
    await dispatcher.run(async (send) => {
      const current = dispatcher.current;
      if (!current) {
        return;
      }
      const prefix = definitionId === "demo-hero" ? "hero" :
        definitionId === "demo-multi-dice-hero" ? "multi-dice-hero" : "goblin";
      const used = new Set(current.participants.map(({ id }) => id));
      let index = 1;
      while (used.has(`${prefix}-${index}`)) {
        index++;
      }
      const participant = await combatDemoParticipant(definitionId, `${prefix}-${index}`, faction);
      await send({ kind: "addParticipant", participant }, null);
    });
  };

  const setDemoMap = async (): Promise<void> => {
    await dispatcher.run(async (send) => {
      const map = await combatDemoMap();
      await send({ kind: "setMap", map }, null);
    });
  };

  const enterMoveMode = async (): Promise<void> => {
    const current = dispatcher.current;
    if (!current || !activeParticipant || !dispatcher.available || current !== snapshot) {
      return;
    }
    const token = queryGeneration.current.next();
    setMode({ kind: "idle" });
    const isCurrent = () => queryGeneration.current.isCurrent(token) &&
      dispatcher.current === current && dispatcher.available;
    try {
      const options = await combatReachableCells({
        encounterId: current.encounterId,
        expectedRevision: current.revision,
        actor: activeParticipant,
      });
      if (isCurrent() && options.revision === current.revision && options.status === "available") {
        const origin = current.participants.find(({ id }) => id === activeParticipant)?.position;
        if (!origin) return;
        setCursor(origin);
        setMode({ kind: "move", path: [], preview: null, previewError: false, reachable: options.cells });
        mapController.current?.focus();
      }
    } catch (error) {
      if (isCurrent()) {
        setFailure({ kind: "ipc", error });
      }
    }
  };

  const extendPath = (cell: GridPosition): boolean => {
    const current = dispatcher.current;
    const previous = modeRef.current;
    if (!current || current !== snapshot || !dispatcher.available || !activeParticipant || previous.kind !== "move") {
      return false;
    }
    const origin = current.participants.find(({ id }) => id === activeParticipant)?.position;
    if (!origin) return false;
    const path = extendMovePath(previous.path, origin, cell);
    if (!path) return false;
    if (path !== previous.path) {
      setMode({ ...previous, path, preview: null, previewError: false });
    }
    setCursor(cell);
    return true;
  };

  // Preview responses are tied to the exact path object, snapshot and mode.
  const movePath = mode.kind === "move" ? mode.path : null;
  const movePreviewError = mode.kind === "move" && mode.previewError;
  useEffect(() => {
    const current = snapshot;
    if (!current || !movePath || movePath.length === 0 || movePreviewError || !activeParticipant || busy) {
      return;
    }
    let cancelled = false;
    const matches = () => !cancelled && dispatcher.current === current && dispatcher.available &&
      modeRef.current.kind === "move" && modeRef.current.path === movePath;
    combatPreviewMove({
      encounterId: current.encounterId,
      expectedRevision: current.revision,
      actor: activeParticipant,
      path: movePath,
      mode: "walk",
    })
      .then((preview) => {
        const previous = modeRef.current;
        if (matches() && previous.kind === "move") {
          setMode({ ...previous, preview: preview.revision === current.revision ? preview : null,
            previewError: preview.revision !== current.revision });
        }
      })
      .catch(() => {
        const previous = modeRef.current;
        if (matches() && previous.kind === "move") {
          setMode({ ...previous, preview: null, previewError: true });
        }
      });
    return () => { cancelled = true; };
  }, [snapshot, movePath, movePreviewError, activeParticipant, busy, dispatcher, setMode]);

  const confirmMove = async (): Promise<void> => {
    const current = dispatcher.current;
    const selected = modeRef.current;
    if (!current || current !== snapshot || selected.kind !== "move" ||
        !activeParticipant || !canConfirmMove(selected.path, selected.preview, current.revision)) {
      return;
    }
    await submitPayload({ kind: "move", path: selected.path, mode: "walk" }, activeParticipant);
  };

  const selectAttack = async (attackId: ActionId): Promise<void> => {
    const current = dispatcher.current;
    if (!current || !activeParticipant || !dispatcher.available || current !== snapshot) {
      return;
    }
    const token = queryGeneration.current.next();
    setMode({ kind: "idle" });
    const isCurrent = () => queryGeneration.current.isCurrent(token) &&
      dispatcher.current === current && dispatcher.available;
    try {
      const options = await combatValidTargets({
        encounterId: current.encounterId,
        expectedRevision: current.revision,
        actor: activeParticipant,
        action: attackId,
      });
      if (isCurrent() && options.revision === current.revision) {
        setMode({ kind: "attack", attackId, targets: options.targets });
      }
    } catch (error) {
      if (isCurrent()) {
        setFailure({ kind: "ipc", error });
      }
    }
  };

  const confirmAttack = async (target: ParticipantId): Promise<void> => {
    const current = dispatcher.current;
    const selected = modeRef.current;
    if (!current || current !== snapshot || !activeParticipant || !dispatcher.available || selected.kind !== "attack" ||
        selected.attackId === null || !selected.targets.includes(target)) {
      return;
    }
    const generation = queryGeneration.current.next();
    const isCurrent = () => queryGeneration.current.isCurrent(generation) &&
      dispatcher.current === current && dispatcher.available && modeRef.current === selected;
    const command = buildCommand({
      commandId: newCommandId(), correlationId: newCorrelationId(),
      encounterId: current.encounterId, expectedRevision: current.revision, actor: activeParticipant,
      payload: {
        kind: "attack", attack: selected.attackId, target, abilityChoice: null,
        twoHanded: false, thrown: false, advantageSources: [], disadvantageSources: [],
      },
    });
    try {
      const pending = await combatPreviewAttack(command);
      if (isCurrent() && pending.rollRequest?.kind === "attack" && pending.actor === activeParticipant) {
        setFailure(null);
        setMode({ kind: "attackPreview", command, pending });
      }
    } catch (error) {
      if (isCurrent()) setFailure({ kind: "ipc", error });
    }
  };

  const handleCellClick = (cell: GridPosition): void => {
    if (!dispatcher.available || dispatcher.current !== snapshot || snapshot?.pending.length) {
      return;
    }
    const mode = modeRef.current;
    if (mode.kind !== "move") setCursor(cell);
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
    if (modeRef.current.kind === "move") {
      extendPath(cell);
    } else {
      setCursor(cell);
    }
  };

  const handleKeyboardStep = (delta: GridPosition): void => {
    const current = dispatcher.current;
    if (!current?.map || current !== snapshot || !dispatcher.available || current.pending.length > 0) return;
    const selected = modeRef.current;
    const origin = selected.kind === "move"
      ? selected.path.at(-1) ?? current.participants.find(({ id }) => id === activeParticipant)?.position
      : cursorRef.current ?? { x: 0, y: 0 };
    if (origin) handleCellHover(stepCursor(origin, delta, current.map.grid));
  };

  const handleKeyboardSelect = (): void => {
    if (modeRef.current.kind === "move") {
      void confirmMove();
    } else {
      handleCellClick(cursorRef.current ?? { x: 0, y: 0 });
    }
  };

  const handleTokenDrop = (tokenId: string, cell: GridPosition): void => {
    const current = dispatcher.current;
    const selected = modeRef.current;
    if (!current || current !== snapshot || !dispatcher.available || selected.kind !== "move" ||
        !activeParticipant || tokenId !== activeParticipant) {
      return;
    }
    const origin = current.participants.find(({ id }) => id === tokenId)?.position;
    if (!origin) {
      return;
    }
    const path = extendMovePath(selected.path, origin, cell);
    if (!path) {
      // A missed non-adjacent cell is not a license to move to an older endpoint.
      setMode({ ...selected, path: [...selected.path], preview: null, previewError: true });
      return;
    }
    setCursor(cell);
    setMode({ ...selected, path, preview: null, previewError: false });
    if (path.length === 0) {
      return;
    }
    void dispatcher.run(async (send) => {
      try {
        const preview = await combatPreviewMove({ encounterId: current.encounterId,
          expectedRevision: current.revision, actor: activeParticipant, path, mode: "walk" });
        const latest = modeRef.current;
        if (dispatcher.current !== current || latest.kind !== "move" || latest.path !== path) {
          return;
        }
        setMode({ ...latest, preview, previewError: preview.revision !== current.revision });
        if (canConfirmMove(path, preview, current.revision)) {
          await send({ kind: "move", path, mode: "walk" }, activeParticipant);
        }
      } catch (error) {
        const latest = modeRef.current;
        if (latest.kind === "move" && latest.path === path) {
          setMode({ ...latest, preview: null, previewError: true });
        }
        throw error;
      }
    });
  };

  const handleCancel = (): void => {
    if (dispatcher.available) {
      resetMode();
    }
  };

  const handleSubmitRoll = (
    submission: RollSubmission,
    actor: ParticipantId,
  ): void => {
    const selected = modeRef.current;
    if (selected.kind === "attackPreview") {
      if (dispatcher.current === snapshot) {
        void rollPreviewedAttack(dispatcher, selected.command, selected.pending, submission);
      }
      return;
    }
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
    snapshot !== null && snapshot.pending.length === 0 && actions?.revision === snapshot.revision && actions.actions.some(
      (option) =>
        option.command === command &&
        (option.status === "available" || option.status === "requiresSelection"),
    );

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
            !busy && mode.kind === "move" && participant.id === activeParticipant,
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
    previewValid: mode.kind === "move" ? canConfirmMove(mode.path, mode.preview, snapshot?.revision ?? -1) : true,
    cursor,
    dragGhost: null,
    movementActive: mode.kind === "move",
  };

  const activeDefinition = snapshot?.definitions.find((definition) =>
    definition.id ===
    snapshot.participants.find(
      (participant) => participant.id === activeParticipant,
    )?.definition.id,
  );

  const pending = visiblePending(dispatchView);
  const previewPending = mode.kind === "attackPreview" && snapshot?.pending.length === 0 ? mode.pending : null;
  const dialogPending = pending ?? previewPending;
  const initiativeByParticipant = snapshot ? initiativeTotals(snapshot) : new Map<ParticipantId, number>();

  const failureText = (current: Failure): string => {
    switch (current.kind) {
      case "rejected":
        return `${t.errorRejected}: ${current.outcome.code}. ${current.outcome.details} ` +
          `(${current.command.payload.kind}; ${current.command.actor ?? "—"}; ` +
          `${t.revision}: ${current.command.expectedRevision} → ${current.outcome.currentRevision}; ` +
          `${current.command.commandId})`;
      case "inconsistent":
        return t.errorInconsistent;
      case "continuationChanged":
        return t.errorContinuationChanged;
      case "webgl":
        return t.webglInitError;
      case "ipc": {
        const classified = classifyIpcFailure(current.error);
        switch (classified.kind) {
          case "transport":
            return `${t.errorTransport}: ${classified.error.code}`;
          case "query":
            return `${t.errorQuery}: ${classified.error.code}`;
          default:
            return t.errorUnknown;
        }
      }
    }
  };

  const recover = () => { void dispatcher.recover(); };
  const exitEncounter = () => {
    // React may not yet have rendered the synchronous dispatcher lock.
    if (!dispatcher.view.busy) onExit();
  };
  const recoveryText = recovery === "unknown" ? t.recoveryUnknown : t.recoveryRefresh;
  const recoveryControls = recovery !== null ? (
    <div role="status">
      <p>{recoveryText}</p>
      <button type="button" disabled={inFlight} onClick={recover}>{t.retrySync}</button>
    </div>
  ) : null;

  if (!snapshot) {
    return (
      <div className="status-region" aria-live="polite" aria-busy={inFlight} tabIndex={-1} data-combat-focus-fallback>
        <p role="status">{inFlight ? t.statusBusy : t.errorInconsistent}</p>
        {failure ? (
          <p className="error-message" role="alert">
            {failureText(failure)}
          </p>
        ) : null}
        {recoveryControls}
        <button type="button" disabled={inFlight} onClick={exitEncounter}>{t.backToList}</button>
      </div>
    );
  }

  const phase = snapshot.phase.kind;

  return (
    <div>
      <div className="status-region" aria-live="polite" aria-busy={inFlight} tabIndex={-1} data-combat-focus-fallback>
        <p role="status">
          {inFlight
            ? t.statusBusy
            : `${t.phase}: ${phase} · ${t.round}: ${snapshot.gameTime.round} · ${t.revision}: ${snapshot.revision}`}
        </p>
        {failure ? (
          <p className="error-message" role="alert">
            {failureText(failure)}
          </p>
        ) : null}
        {!dialogPending ? recoveryControls : null}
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
            <button type="button" disabled={inFlight} onClick={exitEncounter}>
              {t.backToList}
            </button>
          </div>
          <CombatMapView
            label={t.mapLabel}
            scene={scene}
            callbacks={{
              onCellClick: handleCellClick,
              onCellHover: handleCellHover,
              onKeyboardStep: handleKeyboardStep,
              onKeyboardSelect: handleKeyboardSelect,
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
              {mode.previewError ? ` ${t.movePreviewError}` :
                mode.path.length > 0 && !mode.preview ? ` ${t.moveChecking}` :
                mode.preview && !canConfirmMove(mode.path, mode.preview, snapshot.revision) ? ` ${t.moveInvalid}` : ""}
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
                {snapshot.definitions.some(({ id }) => id === "demo-multi-dice-hero") ? (
                  <button type="button" disabled={busy}
                    onClick={() => void addDemoParticipant("demo-multi-dice-hero", "party")}>
                    {t.addMultiDiceHero}
                  </button>
                ) : null}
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
                    !initiativeReadyForCommand(snapshot) ||
                    remainingInitiative(snapshot).length === 0
                  }
                  onClick={() => void rollRemainingInitiative(dispatcher)}
                >
                  {t.rollInitiative}
                </button>
                <button type="button" disabled={busy || !initiativeReadyForCommand(snapshot) ||
                    remainingInitiative(snapshot).length === 0}
                  onClick={() => void requestNextInitiative(dispatcher)}>
                  {t.rollInitiativeManual}
                </button>
                <button
                  type="button"
                  disabled={
                    busy ||
                    !canStartEncounter(snapshot)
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
              {!busy && activeParticipant && snapshot.pending.length === 0 ? (
                currentActionRead?.kind === "error" ? (
                  <div>
                    <p className="error-message" role="alert">{failureText(currentActionRead.failure)}</p>
                    <button type="button" onClick={retryActions}>{t.retryActions}</button>
                  </div>
                ) : !actions ? <p role="status">{t.loadingActions}</p> : null
              ) : null}
              <div className="button-row">
                {mode.kind === "move" ? (
                  <>
                    <button
                      type="button"
                      disabled={
                        busy ||
                        !canConfirmMove(mode.path, mode.preview, snapshot.revision)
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

      {dialogPending ? (
        <PendingDialog
          key={`${previewPending ? "preview" : "committed"}:${JSON.stringify(dialogPending.id)}`}
          pending={dialogPending}
          onCancelAttack={previewPending ? handleCancel : undefined}
          participantLabel={(id) => snapshot.participants.find((entry) => entry.id === id)?.token.label ?? id}
          failure={failure ? failureText(failure) : null}
          recovery={recovery !== null ? { text: recoveryText, busy: inFlight, onRetry: recover } : null}
          onExit={exitEncounter}
          exitDisabled={inFlight}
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
