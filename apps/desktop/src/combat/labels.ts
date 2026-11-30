import type { CombatEvent } from "../generated/combat/CombatEvent";
import type { CombatSnapshot } from "../generated/combat/CombatSnapshot";
import type { LocalizedText } from "../generated/combat/LocalizedText";
import type { ParticipantId } from "../generated/combat/ParticipantId";
import type { RollKind } from "../generated/combat/RollKind";
import type { Locale } from "./i18n";

export function text(localized: LocalizedText, locale: Locale): string {
  return localized.values[locale] ?? localized.values.en ?? "?";
}

function name(
  snapshot: CombatSnapshot | null,
  participant: ParticipantId,
): string {
  return (
    snapshot?.participants.find((entry) => entry.id === participant)?.token
      .label ?? participant
  );
}

function attackName(
  snapshot: CombatSnapshot | null,
  attack: string,
  locale: Locale,
): string {
  for (const definition of snapshot?.definitions ?? []) {
    const profile = definition.attacks.find((entry) => entry.id === attack);
    if (profile) {
      return text(profile.name, locale);
    }
  }
  return attack;
}

const ROLL_KIND_LABELS: Record<RollKind, { ru: string; en: string }> = {
  initiative: { ru: "Инициатива", en: "Initiative" },
  attack: { ru: "Бросок атаки", en: "Attack roll" },
  save: { ru: "Спасбросок", en: "Saving throw" },
  check: { ru: "Проверка", en: "Check" },
  damage: { ru: "Урон", en: "Damage" },
  heal: { ru: "Лечение", en: "Healing" },
  concentration: { ru: "Концентрация", en: "Concentration" },
  deathSave: { ru: "Спасбросок от смерти", en: "Death save" },
  recharge: { ru: "Перезарядка", en: "Recharge" },
  custom: { ru: "Бросок", en: "Roll" },
};

export function rollKindLabel(kind: RollKind, locale: Locale): string {
  return ROLL_KIND_LABELS[kind][locale];
}

/**
 * One human-readable line per committed event; the journal is the only
 * source, so a reopened encounter renders the identical log.
 */
export function describeEvent(
  event: CombatEvent,
  snapshot: CombatSnapshot | null,
  locale: Locale,
): string {
  const payload = event.payload;
  switch (payload.kind) {
    case "participantAdded":
      return locale === "ru"
        ? `Участник ${payload.participant.token.label} добавлен.`
        : `Participant ${payload.participant.token.label} added.`;
    case "mapSet":
      return locale === "ru"
        ? `Установлена карта «${text(payload.map.name, locale)}».`
        : `Map "${text(payload.map.name, locale)}" set.`;
    case "participantPlaced":
      return locale === "ru"
        ? `${name(snapshot, payload.participant)} размещён на (${payload.position.x}, ${payload.position.y}).`
        : `${name(snapshot, payload.participant)} placed at (${payload.position.x}, ${payload.position.y}).`;
    case "movementCompleted":
      return locale === "ru"
        ? `${name(snapshot, payload.participant)} переместился, потрачено ${payload.feetSpent} фт.`
        : `${name(snapshot, payload.participant)} moved, spending ${payload.feetSpent} ft.`;
    case "dashed":
      return locale === "ru"
        ? `${name(snapshot, payload.participant)} ускоряется (+${payload.addedFeet} фт).`
        : `${name(snapshot, payload.participant)} dashes (+${payload.addedFeet} ft).`;
    case "attackDeclared":
      return locale === "ru"
        ? `${name(snapshot, payload.attacker)} атакует ${name(snapshot, payload.target)} (${attackName(snapshot, payload.attack, locale)}).`
        : `${name(snapshot, payload.attacker)} attacks ${name(snapshot, payload.target)} (${attackName(snapshot, payload.attack, locale)}).`;
    case "attackHit":
      return locale === "ru"
        ? `Попадание${payload.critical ? " (критическое)" : ""} по ${name(snapshot, payload.target)}.`
        : `Hit${payload.critical ? " (critical)" : ""} on ${name(snapshot, payload.target)}.`;
    case "damageApplied":
      return locale === "ru"
        ? `${name(snapshot, payload.target)} получает ${payload.hitPointsLost} урона (осталось ${payload.resultingCurrent} ПЗ).`
        : `${name(snapshot, payload.target)} takes ${payload.hitPointsLost} damage (${payload.resultingCurrent} HP left).`;
    case "attackResolved":
      return payload.outcome === "miss"
        ? locale === "ru"
          ? `Атака ${name(snapshot, payload.attacker)} промахнулась.`
          : `${name(snapshot, payload.attacker)}'s attack missed.`
        : locale === "ru"
          ? `Атака ${name(snapshot, payload.attacker)} завершена: ${payload.outcome}.`
          : `${name(snapshot, payload.attacker)}'s attack resolved: ${payload.outcome}.`;
    case "scenePhaseChanged":
      return locale === "ru"
        ? `Фаза: ${payload.from.kind} → ${payload.to.kind}.`
        : `Phase: ${payload.from.kind} → ${payload.to.kind}.`;
    case "participantSurpriseSet":
      return locale === "ru"
        ? `${name(snapshot, payload.participant)} ${payload.surprised ? "застигнут врасплох" : "больше не застигнут"}.`
        : `${name(snapshot, payload.participant)} ${payload.surprised ? "is surprised" : "is no longer surprised"}.`;
    case "rollResolved": {
      const faces = payload.roll.faces.flat().join(", ");
      return locale === "ru"
        ? `${rollKindLabel(payload.roll.request.kind, locale)} ${name(snapshot, payload.roll.request.participantId)}: [${faces}] → ${payload.roll.total}.`
        : `${rollKindLabel(payload.roll.request.kind, locale)} ${name(snapshot, payload.roll.request.participantId)}: [${faces}] → ${payload.roll.total}.`;
    }
    case "initiativeRecorded":
      return locale === "ru"
        ? `Инициатива ${name(snapshot, payload.entry.participant)}: ${payload.entry.total}.`
        : `Initiative of ${name(snapshot, payload.entry.participant)}: ${payload.entry.total}.`;
    case "encounterStarted":
      return locale === "ru"
        ? `Бой начался, раунд ${payload.round}.`
        : `Encounter started, round ${payload.round}.`;
    case "turnStarted":
      return locale === "ru"
        ? `Ход ${name(snapshot, payload.turn.participant)} (раунд ${payload.turn.round}).`
        : `Turn of ${name(snapshot, payload.turn.participant)} (round ${payload.turn.round}).`;
    case "turnEnded":
      return locale === "ru"
        ? `Ход ${name(snapshot, payload.turn.participant)} завершён.`
        : `Turn of ${name(snapshot, payload.turn.participant)} ended.`;
    case "reactionSpent":
      return locale === "ru"
        ? `${name(snapshot, payload.participant)} тратит реакцию.`
        : `${name(snapshot, payload.participant)} spends their reaction.`;
    case "decisionOpened":
      return locale === "ru"
        ? `Требуется решение: ${text(payload.pending.prompt, locale)}.`
        : `Decision required: ${text(payload.pending.prompt, locale)}.`;
    case "rollRequested":
      return locale === "ru"
        ? `Требуется бросок: ${text(payload.pending.prompt, locale)}.`
        : `Roll required: ${text(payload.pending.prompt, locale)}.`;
    case "decisionResolved":
      return locale === "ru" ? "Решение принято." : "Decision resolved.";
    case "rulingApplied":
      return locale === "ru"
        ? `Рулинг: ${payload.ruling.reason}.`
        : `Ruling: ${payload.ruling.reason}.`;
  }
}
