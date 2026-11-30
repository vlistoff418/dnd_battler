import type { CombatEvent } from "../generated/combat/CombatEvent";
import type { CombatSnapshot } from "../generated/combat/CombatSnapshot";
import type { Locale, Translations } from "./i18n";
import { describeEvent } from "./labels";

type CombatLogProps = {
  events: CombatEvent[];
  snapshot: CombatSnapshot | null;
  locale: Locale;
  t: Translations;
};

/** The committed journal, rendered in sequence order (UI-05). */
export function CombatLog({ events, snapshot, locale, t }: CombatLogProps) {
  return (
    <section aria-labelledby="combat-log-heading" className="panel log-panel">
      <h2 id="combat-log-heading">{t.logHeading}</h2>
      {events.length === 0 ? (
        <p>{t.logEmpty}</p>
      ) : (
        <ol className="combat-log">
          {events.map((event) => (
            <li key={event.metadata.eventId}>
              <span className="log-sequence">#{event.metadata.sequence}</span>{" "}
              {describeEvent(event, snapshot, locale)}
            </li>
          ))}
        </ol>
      )}
    </section>
  );
}
