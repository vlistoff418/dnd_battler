import { isTauri } from "@tauri-apps/api/core";
import { lazy, Suspense, useCallback, useEffect, useState } from "react";
import { translations, type Locale } from "./combat/i18n";
import {
  classifyIpcFailure,
  combatCreateEncounter,
  combatListEncounters,
} from "./combat/ipc";
import type { EncounterSummary } from "./generated/combat/EncounterSummary";

// Keep the combat UI (including Pixi) out of the initial encounter-list chunk.
const EncounterView = lazy(() =>
  import("./combat/EncounterView").then((module) => ({ default: module.EncounterView })),
);

export default function App() {
  const [locale, setLocale] = useState<Locale>("ru");
  const [encounters, setEncounters] = useState<EncounterSummary[]>([]);
  const [openEncounter, setOpenEncounter] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [listError, setListError] = useState<string | null>(null);
  const text = translations[locale];

  useEffect(() => {
    document.documentElement.lang = locale;
    document.title = text.title;
  }, [locale, text.title]);

  const refreshList = useCallback(async (): Promise<void> => {
    try {
      setEncounters(await combatListEncounters());
      setListError(null);
    } catch (error) {
      const failure = classifyIpcFailure(error);
      setListError(
        failure.kind === "unknown" ? text.errorUnknown : text.errorTransport,
      );
    }
  }, [text.errorTransport, text.errorUnknown]);

  useEffect(() => {
    void refreshList();
  }, [refreshList]);

  const createEncounter = async (includeDiceTest = false): Promise<void> => {
    if (busy) {
      return;
    }
    setBusy(true);
    setListError(null);
    try {
      const summary = await combatCreateEncounter(
        `encounter-${crypto.randomUUID()}`,
        includeDiceTest,
      );
      await refreshList();
      setOpenEncounter(summary.encounterId);
    } catch (error) {
      const failure = classifyIpcFailure(error);
      setListError(
        failure.kind === "unknown" ? text.errorUnknown : text.errorTransport,
      );
    } finally {
      setBusy(false);
    }
  };

  return (
    <main className="app-shell">
      <header className="app-header">
        <div>
          <h1>{text.title}</h1>
          <p>{text.subtitle}</p>
          <p className={isTauri() ? "native-badge" : "warning-badge"}>
            {isTauri() ? text.nativeMode : text.browserMode}
          </p>
        </div>
        <label className="locale-control">
          {text.locale}
          <select
            value={locale}
            onChange={(event) => setLocale(event.target.value as Locale)}
          >
            <option value="ru">Русский</option>
            <option value="en">English</option>
          </select>
        </label>
      </header>

      {openEncounter === null ? (
        <section aria-labelledby="encounters-heading" className="panel">
          <h2 id="encounters-heading">{text.encountersHeading}</h2>
          <p>{text.encountersHelp}</p>
          {listError ? (
            <p className="error-message" role="alert">
              {listError}
            </p>
          ) : null}
          <div className="button-row">
            <button
              type="button"
              disabled={busy}
              onClick={() => void createEncounter()}
            >
              {text.newEncounter}
            </button>
            <button type="button" disabled={busy} onClick={() => void createEncounter(true)}>
              {text.newMultiDiceEncounter}
            </button>
          </div>
          {encounters.length === 0 ? (
            <p>{text.noEncounters}</p>
          ) : (
            <ul className="encounter-list">
              {encounters.map((encounter) => (
                <li key={encounter.encounterId}>
                  <button
                    type="button"
                    onClick={() => setOpenEncounter(encounter.encounterId)}
                  >
                    {text.openEncounter}
                  </button>{" "}
                  <span>
                    {encounter.encounterId} · {text.revision}{" "}
                    {encounter.revision}
                  </span>
                </li>
              ))}
            </ul>
          )}
        </section>
      ) : (
        <Suspense fallback={<p role="status">{text.statusBusy}</p>}>
          <EncounterView
            key={openEncounter}
            encounterId={openEncounter}
            locale={locale}
            t={text}
            onExit={() => {
              setOpenEncounter(null);
              void refreshList();
            }}
          />
        </Suspense>
      )}
    </main>
  );
}
