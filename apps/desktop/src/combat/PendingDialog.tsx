import { useEffect, useRef, useState } from "react";
import type { DecisionChoice } from "../generated/combat/DecisionChoice";
import type { PendingResolution } from "../generated/combat/PendingResolution";
import type { RollSubmission } from "../generated/combat/RollSubmission";
import { moveOrderItem, parseManualFaces, tiedInitiativeOrder } from "./combatSelectors";
import type { Locale, Translations } from "./i18n";
import { rollKindLabel, text } from "./labels";

type PendingDialogProps = {
  pending: PendingResolution;
  locale: Locale;
  t: Translations;
  busy: boolean;
  participantLabel: (id: string) => string;
  failure: string | null;
  recovery: { text: string; busy: boolean; onRetry: () => void } | null;
  onExit: () => void;
  exitDisabled: boolean;
  onCancelAttack: (() => void) | undefined;
  onSubmitRoll: (submission: RollSubmission, actor: string) => void;
  onResolveDecision: (decision: string, choice: DecisionChoice, actor: string) => void;
};

/** The mandatory topmost continuation owns the native modal focus scope. */
export function PendingDialog({
  pending, locale, t, busy, participantLabel, failure, recovery, onExit,
  exitDisabled, onCancelAttack, onSubmitRoll, onResolveDecision,
}: PendingDialogProps) {
  const dialogRef = useRef<HTMLDialogElement>(null);
  const roll = pending.rollRequest;
  // The parent keys the component by pending ID; preserve edits on a rejection.
  const [faces, setFaces] = useState<string[][]>(() =>
    (roll?.groups ?? []).map((group) => Array.from({ length: group.count }, () => "")),
  );
  const [order, setOrder] = useState(() => tiedInitiativeOrder(pending) ?? []);

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) {
      return;
    }
    const previous = document.activeElement;
    dialog.showModal();
    return () => {
      if (dialog.open) {
        dialog.close();
      }
      if (previous instanceof HTMLElement && previous.isConnected && !previous.matches(":disabled")) {
        previous.focus();
      } else {
        document.querySelector<HTMLElement>("[data-combat-focus-fallback]")?.focus();
      }
    };
  }, []);

  const prompt = text(pending.prompt, locale);
  const manualFaces = roll ? parseManualFaces(faces, roll.groups) : null;
  const decisionId = pending.id.kind === "decision" || pending.id.kind === "reaction"
    ? pending.id.decision : null;
  const tieOrder = tiedInitiativeOrder(pending);
  const validOrder = tieOrder !== null && order.length === tieOrder.length &&
    new Set(order).size === order.length && order.every((id) => tieOrder.includes(id));

  return (
    <dialog
      className="dialog"
      aria-labelledby="pending-dialog-title"
      aria-modal="true"
      ref={dialogRef}
      onCancel={(event) => {
        event.preventDefault();
        if (!busy) onCancelAttack?.();
      }}
    >
      <h2 id="pending-dialog-title">{roll ? t.rollDialogTitle : t.decisionDialogTitle}</h2>
      <p>{participantLabel(pending.actor)} · {roll ? `${rollKindLabel(roll.kind, locale)}: ` : ""}{prompt}</p>
      {onCancelAttack ? <p>{t.attackPreviewHint}</p> : null}
      {failure ? <p className="error-message" role="alert">{failure}</p> : null}
      {recovery ? (
        <div role="status">
          <p>{recovery.text}</p>
          <button type="button" disabled={recovery.busy} onClick={recovery.onRetry}>{t.retrySync}</button>
        </div>
      ) : null}
      {roll ? (
        <>
          <p>
            {roll.groups.map((group) => `${group.count}d${group.sides}`).join(" + ")}
            {roll.modifiers.length > 0 ? ` ${roll.modifiers.map((modifier) =>
              modifier.value >= 0 ? `+${modifier.value}` : `${modifier.value}`).join(" ")}` : ""}
          </p>
          <div className="button-row">
            <button type="button" disabled={busy} onClick={() =>
              onSubmitRoll({ mode: "auto", request: roll.id }, pending.actor)}>
              {t.rollAuto}
            </button>
          </div>
          <fieldset disabled={busy}>
            <legend>{t.rollManualHint}</legend>
            {roll.groups.map((group, groupIndex) => (
              <div className="face-row" key={groupIndex}>
                {Array.from({ length: group.count }, (_, dieIndex) => (
                  <label key={dieIndex}>
                    d{group.sides}
                    <input
                      type="text"
                      inputMode="numeric"
                      pattern="[0-9]+"
                      value={faces[groupIndex]?.[dieIndex] ?? ""}
                      onChange={(event) => {
                        const value = event.target.value;
                        setFaces((current) => current.map((entry, gi) => gi === groupIndex
                          ? entry.map((face, di) => di === dieIndex ? value : face) : entry));
                      }}
                    />
                  </label>
                ))}
              </div>
            ))}
            <button type="button" disabled={busy || manualFaces === null} onClick={() => {
              if (manualFaces !== null) {
                onSubmitRoll({ mode: "manualFaces", request: roll.id, faces: manualFaces,
                  policyOverride: false }, pending.actor);
              }
            }}>
              {t.rollSubmitFaces}
            </button>
          </fieldset>
        </>
      ) : decisionId !== null && tieOrder !== null ? (
        <>
          <p>{t.initiativeOrderHint}</p>
          <ol className="initiative-order">
            {order.map((id, index) => (
              <li key={id}>
                <span>{participantLabel(id)} ({id})</span>
                <div className="button-row">
                  <button type="button" disabled={busy || index === 0}
                    aria-label={`${t.initiativeOrderUp}: ${participantLabel(id)} (${id})`}
                    onClick={() => setOrder((current) => moveOrderItem(current, index, -1))}>
                    {t.initiativeOrderUp}
                  </button>
                  <button type="button" disabled={busy || index === order.length - 1}
                    aria-label={`${t.initiativeOrderDown}: ${participantLabel(id)} (${id})`}
                    onClick={() => setOrder((current) => moveOrderItem(current, index, 1))}>
                    {t.initiativeOrderDown}
                  </button>
                </div>
              </li>
            ))}
          </ol>
          <button type="button" disabled={busy || !validOrder || order.length === 0}
            onClick={() => onResolveDecision(decisionId, { kind: "initiativeOrder", order }, pending.actor)}>
            {t.initiativeOrderConfirm}
          </button>
        </>
      ) : decisionId !== null && (pending.choices.length > 0 || pending.allowDecline) ? (
        <div className="button-row">
          {pending.choices.map((choice) => (
            <button key={choice.id} type="button" disabled={busy || !choice.available}
              title={choice.reasonCode ?? undefined}
              onClick={() => onResolveDecision(decisionId, { kind: "selected", choice: choice.id }, pending.actor)}>
              {text(choice.label, locale)}
            </button>
          ))}
          {pending.allowDecline ? (
            <button type="button" disabled={busy} onClick={() =>
              onResolveDecision(decisionId, { kind: "decline" }, pending.actor)}>{t.decline}</button>
          ) : null}
        </div>
      ) : <p role="alert">{t.unsupportedDecision}</p>}
      <div className="button-row dialog-footer">
        {onCancelAttack ? (
          <button type="button" disabled={busy} onClick={onCancelAttack}>{t.cancelAttack}</button>
        ) : null}
        <button type="button" disabled={exitDisabled} onClick={onExit}>{t.backToList}</button>
      </div>
    </dialog>
  );
}
