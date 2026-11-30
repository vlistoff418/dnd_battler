import { useEffect, useRef, useState } from "react";
import type { DecisionChoice } from "../generated/combat/DecisionChoice";
import type { PendingResolution } from "../generated/combat/PendingResolution";
import type { RollSubmission } from "../generated/combat/RollSubmission";
import type { Translations } from "./i18n";
import { rollKindLabel, text } from "./labels";
import type { Locale } from "./i18n";

type PendingDialogProps = {
  pending: PendingResolution;
  locale: Locale;
  t: Translations;
  busy: boolean;
  onSubmitRoll: (submission: RollSubmission, actor: string) => void;
  onResolveDecision: (
    decision: string,
    choice: DecisionChoice,
    actor: string,
  ) => void;
};

/**
 * Modal for the oldest pending resolution: either a roll request (auto dice
 * or recorded manual faces) or a decision with gateway-described choices.
 */
export function PendingDialog({
  pending,
  locale,
  t,
  busy,
  onSubmitRoll,
  onResolveDecision,
}: PendingDialogProps) {
  const dialogRef = useRef<HTMLDivElement>(null);
  const roll = pending.rollRequest;
  const [faces, setFaces] = useState<string[][]>(() =>
    (roll?.groups ?? []).map((group) =>
      Array.from({ length: group.count }, () => ""),
    ),
  );

  useEffect(() => {
    setFaces(
      (roll?.groups ?? []).map((group) =>
        Array.from({ length: group.count }, () => ""),
      ),
    );
    dialogRef.current?.focus();
  }, [pending, roll?.groups]);

  const prompt = text(pending.prompt, locale);

  if (roll) {
    const manualFaces: number[][] = faces.map((group) =>
      group.map((face) => Number.parseInt(face, 10)),
    );
    const facesValid = manualFaces.every((group, groupIndex) =>
      group.every(
        (face) =>
          Number.isInteger(face) &&
          face >= 1 &&
          face <= (roll.groups[groupIndex]?.sides ?? 0),
      ),
    );
    return (
      <div className="dialog-backdrop">
        <div
          className="dialog"
          role="dialog"
          aria-modal="true"
          aria-labelledby="pending-dialog-title"
          ref={dialogRef}
          tabIndex={-1}
        >
          <h2 id="pending-dialog-title">{t.rollDialogTitle}</h2>
          <p>
            {rollKindLabel(roll.kind, locale)}: {prompt}
          </p>
          <p>
            {roll.groups
              .map((group) => `${group.count}d${group.sides}`)
              .join(" + ")}
            {roll.modifiers.length > 0
              ? ` ${roll.modifiers
                  .map((modifier) =>
                    modifier.value >= 0
                      ? `+${modifier.value}`
                      : `${modifier.value}`,
                  )
                  .join(" ")}`
              : ""}
          </p>
          <div className="button-row">
            <button
              type="button"
              disabled={busy}
              onClick={() =>
                onSubmitRoll(
                  { mode: "auto", request: roll.id },
                  pending.actor,
                )
              }
            >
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
                      type="number"
                      min={1}
                      max={group.sides}
                      inputMode="numeric"
                      value={faces[groupIndex]?.[dieIndex] ?? ""}
                      onChange={(event) =>
                        setFaces((current) =>
                          current.map((entry, gi) =>
                            gi === groupIndex
                              ? entry.map((face, di) =>
                                  di === dieIndex
                                    ? event.target.value
                                    : face,
                                )
                              : entry,
                          ),
                        )
                      }
                    />
                  </label>
                ))}
              </div>
            ))}
            <button
              type="button"
              disabled={busy || !facesValid}
              onClick={() =>
                onSubmitRoll(
                  {
                    mode: "manualFaces",
                    request: roll.id,
                    faces: manualFaces,
                    policyOverride: false,
                  },
                  pending.actor,
                )
              }
            >
              {t.rollSubmitFaces}
            </button>
          </fieldset>
        </div>
      </div>
    );
  }

  const decisionId =
    pending.id.kind === "decision" || pending.id.kind === "reaction"
      ? pending.id.decision
      : null;
  if (decisionId === null) {
    return null;
  }
  return (
    <div className="dialog-backdrop">
      <div
        className="dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="pending-dialog-title"
        ref={dialogRef}
        tabIndex={-1}
      >
        <h2 id="pending-dialog-title">{t.decisionDialogTitle}</h2>
        <p>{prompt}</p>
        <div className="button-row">
          {pending.choices.map((choice) => (
            <button
              key={choice.id}
              type="button"
              disabled={busy || !choice.available}
              title={choice.reasonCode ?? undefined}
              onClick={() =>
                onResolveDecision(
                  decisionId,
                  { kind: "selected", choice: choice.id },
                  pending.actor,
                )
              }
            >
              {text(choice.label, locale)}
            </button>
          ))}
          {pending.allowDecline ? (
            <button
              type="button"
              disabled={busy}
              onClick={() =>
                onResolveDecision(
                  decisionId,
                  { kind: "decline" },
                  pending.actor,
                )
              }
            >
              {t.decline}
            </button>
          ) : null}
        </div>
      </div>
    </div>
  );
}
