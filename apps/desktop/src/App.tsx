import { isTauri } from "@tauri-apps/api/core";
import {
  useEffect,
  useRef,
  useState,
  type FormEvent,
  type RefObject,
} from "react";
import type { S0ErrorCode } from "./generated/s0/S0ErrorCode";
import type { S0Request } from "./generated/s0/S0Request";
import {
  createSpikeMap,
  type SpikeMapController,
  type SpikeMapDiagnostics,
} from "./renderer/spikeMap";
import { asS0Error, loadRequest, saveRequest } from "./s0/ipc";
import { runNativeS0Smoke, type S0SmokeReport } from "./s0/smoke";

const translations = {
  ru: {
    title: "Encounter Forge — проверка S0",
    subtitle: "Минимальный IPC, SQLite и WebGL без игровых правил в WebView.",
    locale: "Язык",
    nativeMode: "Нативный Tauri WebView",
    browserMode: "Браузер: нативная проверка не выполнена и не засчитана",
    storageHeading: "Сохранение и повторное чтение",
    storageHelp: "Сохраните запрос, закройте и заново запустите приложение, затем загрузите его по тому же ID.",
    requestId: "ID запроса (1–64 символа Unicode)",
    echoText: "Текст echo (до 4096 символов Unicode)",
    safeInteger: "Безопасное целое число",
    save: "Сохранить в SQLite",
    load: "Загрузить по ID",
    ready: "Готово к проверке.",
    saving: "Выполняется фиксация SQLite…",
    saved: "SQLite подтвердил COMMIT; ответ получен после фиксации.",
    loading: "Выполняется типизированное чтение…",
    loaded: "Типизированный запрос загружен.",
    smokeHeading: "Нативный smoke",
    smokeHelp: "Проверяет success/error IPC и безопасные отказы. Результат ниже машиночитаемый и не содержит payload, SQL или путей.",
    runSmoke: "Запустить нативный IPC smoke",
    smokeRunning: "Выполняется нативный smoke…",
    smokePassed: "Все реализованные проверки нативного smoke завершились успешно.",
    smokeFailed: "Нативный smoke обнаружил ошибку; см. машиночитаемый отчёт.",
    smokeNotVerified: "Нативный smoke не выполнен: браузер не является нативным доказательством.",
    mapHeading: "Геометрическая карта Pixi WebGL",
    mapHelp: "100×100 клеток и 100 токенов. Перетаскивание — панорама, колесо — масштаб. На canvas стрелки двигают карту, +/− меняют масштаб, 0 сбрасывает камеру.",
    mapLoading: "Инициализация явного WebGL…",
    mapReady: "WebGL-карта готова; отчёт обновляется после операций и resize.",
    zoomIn: "Увеличить карту",
    zoomOut: "Уменьшить карту",
    resetCamera: "Сбросить камеру",
    remountMap: "Пересоздать и уничтожить renderer",
    reportHeading: "Машиночитаемый отчёт",
    reportLabel: "JSON-отчёт smoke и WebGL",
    genericError: "IPC-транспорт завершился ошибкой без структурированного ответа приложения.",
    webglInitError: "Не удалось инициализировать явный WebGL. Fallback отключён.",
    webglLostError: "WebGL-контекст потерян. Пересоздайте renderer.",
    errors: {
      MALFORMED_REQUEST: "Запрос не соответствует S0 v1.",
      REQUEST_TOO_LARGE: "Сырые JSON-данные превышают 65536 байт.",
      UNSUPPORTED_CONTRACT_VERSION: "Версия контракта не поддерживается.",
      INVALID_REQUEST_ID: "ID запроса должен содержать от 1 до 64 символов Unicode.",
      PAYLOAD_TOO_LARGE: "Текст payload превышает 4096 символов Unicode.",
      COMMIT_FAILED: "SQLite не подтвердил COMMIT; успешный ACK не выдан.",
      REQUEST_NOT_FOUND: "Запрос с таким ID не найден.",
      READ_FAILED: "Не удалось прочитать запрос из SQLite.",
    },
  },
  en: {
    title: "Encounter Forge — S0 spike",
    subtitle: "Minimal IPC, SQLite, and WebGL without game rules in the WebView.",
    locale: "Language",
    nativeMode: "Native Tauri WebView",
    browserMode: "Browser: native verification was not run and is not accepted",
    storageHeading: "Save and typed reload",
    storageHelp: "Save a request, close and relaunch the application, then load it using the same ID.",
    requestId: "Request ID (1–64 Unicode characters)",
    echoText: "Echo text (up to 4096 Unicode characters)",
    safeInteger: "JSON-safe integer",
    save: "Save to SQLite",
    load: "Load by ID",
    ready: "Ready for verification.",
    saving: "Committing to SQLite…",
    saved: "SQLite confirmed COMMIT; the response arrived after commit.",
    loading: "Loading the typed request…",
    loaded: "Typed request loaded.",
    smokeHeading: "Native smoke",
    smokeHelp: "Checks success/error IPC and safe rejections. The machine-readable result below excludes payload, SQL, and paths.",
    runSmoke: "Run native IPC smoke",
    smokeRunning: "Running native smoke…",
    smokePassed: "All implemented native smoke checks passed.",
    smokeFailed: "Native smoke found a failure; see the machine-readable report.",
    smokeNotVerified: "Native smoke was not run: a browser is not native evidence.",
    mapHeading: "Pixi WebGL geometric map",
    mapHelp: "100×100 cells and 100 tokens. Drag to pan and use the wheel to zoom. With the canvas focused, arrows pan, +/− zoom, and 0 resets the camera.",
    mapLoading: "Initializing explicit WebGL…",
    mapReady: "The WebGL map is ready; its report updates after operations and resize.",
    zoomIn: "Zoom in",
    zoomOut: "Zoom out",
    resetCamera: "Reset camera",
    remountMap: "Recreate and destroy renderer",
    reportHeading: "Machine-readable report",
    reportLabel: "Smoke and WebGL JSON report",
    genericError: "IPC transport failed without a structured application response.",
    webglInitError: "Explicit WebGL initialization failed. Fallback is disabled.",
    webglLostError: "The WebGL context was lost. Recreate the renderer.",
    errors: {
      MALFORMED_REQUEST: "The request is not a valid S0 v1 request.",
      REQUEST_TOO_LARGE: "The raw JSON input exceeds 65536 bytes.",
      UNSUPPORTED_CONTRACT_VERSION: "The contract version is unsupported.",
      INVALID_REQUEST_ID: "The request ID must contain 1 to 64 Unicode characters.",
      PAYLOAD_TOO_LARGE: "The payload text exceeds 4096 Unicode characters.",
      COMMIT_FAILED: "SQLite did not confirm COMMIT; no success ACK was issued.",
      REQUEST_NOT_FOUND: "No request with this ID was found.",
      READ_FAILED: "The request could not be read from SQLite.",
    },
  },
} as const;

type Locale = keyof typeof translations;
type MessageKey = Exclude<keyof typeof translations.ru, "errors">;
type MapFailure = "WEBGL_INITIALIZATION_FAILED" | "WEBGL_CONTEXT_LOST";
type DisplayError = S0ErrorCode | "IPC_TRANSPORT_FAILURE" | MapFailure;

type SpikeMapViewProps = {
  label: string;
  controllerRef: RefObject<SpikeMapController | null>;
  onDiagnostics: (diagnostics: SpikeMapDiagnostics) => void;
  onFailure: (code: MapFailure) => void;
  onReady: () => void;
};

function SpikeMapView({
  label,
  controllerRef,
  onDiagnostics,
  onFailure,
  onReady,
}: SpikeMapViewProps) {
  const hostRef = useRef<HTMLDivElement>(null);
  const latest = useRef({ label, onDiagnostics, onFailure, onReady });
  latest.current = { label, onDiagnostics, onFailure, onReady };

  useEffect(() => {
    const host = hostRef.current;
    if (!host) {
      return;
    }
    let cancelled = false;
    void createSpikeMap(host, {
      label: latest.current.label,
      onDiagnostics: (diagnostics) => latest.current.onDiagnostics(diagnostics),
      onFailure: (code) => latest.current.onFailure(code),
    })
      .then((controller) => {
        if (cancelled) {
          controller.destroy();
          return;
        }
        controllerRef.current = controller;
        latest.current.onReady();
      })
      .catch(() => {
        if (!cancelled) {
          latest.current.onFailure("WEBGL_INITIALIZATION_FAILED");
        }
      });

    return () => {
      cancelled = true;
      controllerRef.current?.destroy();
      controllerRef.current = null;
    };
  }, [controllerRef]);

  useEffect(() => {
    controllerRef.current?.setLabel(label);
  }, [controllerRef, label]);

  return <div className="map-host" ref={hostRef} />;
}

export default function App() {
  const [locale, setLocale] = useState<Locale>("ru");
  const [requestId, setRequestId] = useState("s0-manual-roundtrip-v1");
  const [echoText, setEchoText] = useState("Сохранение 🧭 / reopen");
  const [safeInteger, setSafeInteger] = useState(42);
  const [busy, setBusy] = useState<"save" | "load" | "smoke" | null>(null);
  const [statusKey, setStatusKey] = useState<MessageKey>("ready");
  const [errorCode, setErrorCode] = useState<DisplayError | null>(null);
  const [smokeReport, setSmokeReport] = useState<S0SmokeReport | null>(null);
  const [mapDiagnostics, setMapDiagnostics] = useState<SpikeMapDiagnostics | null>(null);
  const [mapReady, setMapReady] = useState(false);
  const [mapRevision, setMapRevision] = useState(0);
  const mapController = useRef<SpikeMapController | null>(null);
  const reportRef = useRef<HTMLPreElement>(null);
  const focusMapAfterMount = useRef(false);
  const text = translations[locale];

  useEffect(() => {
    document.documentElement.lang = locale;
    document.title = text.title;
  }, [locale, text.title]);

  const displayError = (code: DisplayError): string => {
    switch (code) {
      case "IPC_TRANSPORT_FAILURE":
        return text.genericError;
      case "WEBGL_INITIALIZATION_FAILED":
        return text.webglInitError;
      case "WEBGL_CONTEXT_LOST":
        return text.webglLostError;
      default:
        return text.errors[code];
    }
  };

  const captureError = (error: unknown): void => {
    setErrorCode(asS0Error(error)?.code ?? "IPC_TRANSPORT_FAILURE");
  };

  const handleSave = async (event: FormEvent<HTMLFormElement>): Promise<void> => {
    event.preventDefault();
    if (busy) {
      return;
    }
    const request: S0Request = {
      contractVersion: 1,
      requestId,
      payload: { kind: "echo", text: echoText, safeInteger },
    };
    setBusy("save");
    setErrorCode(null);
    setStatusKey("saving");
    try {
      await saveRequest(request);
      setStatusKey("saved");
    } catch (error) {
      captureError(error);
    } finally {
      setBusy(null);
    }
  };

  const handleLoad = async (): Promise<void> => {
    if (busy) {
      return;
    }
    setBusy("load");
    setErrorCode(null);
    setStatusKey("loading");
    try {
      const request = await loadRequest(requestId);
      setRequestId(request.requestId);
      setEchoText(request.payload.text);
      setSafeInteger(request.payload.safeInteger);
      setStatusKey("loaded");
    } catch (error) {
      captureError(error);
    } finally {
      setBusy(null);
    }
  };

  const handleSmoke = async (): Promise<void> => {
    if (busy) {
      return;
    }
    setBusy("smoke");
    setErrorCode(null);
    setStatusKey("smokeRunning");
    try {
      const report = await runNativeS0Smoke();
      setSmokeReport(report);
      setStatusKey(
        report.status === "passed"
          ? "smokePassed"
          : report.status === "failed"
            ? "smokeFailed"
            : "smokeNotVerified",
      );
    } catch (error) {
      captureError(error);
    } finally {
      setBusy(null);
      reportRef.current?.focus();
    }
  };

  const handleMapFailure = (code: MapFailure): void => {
    setMapReady(false);
    setErrorCode(code);
  };

  const handleMapReady = (): void => {
    setMapReady(true);
    setStatusKey("mapReady");
    setErrorCode((current) =>
      current === "WEBGL_CONTEXT_LOST" || current === "WEBGL_INITIALIZATION_FAILED"
        ? null
        : current,
    );
    if (focusMapAfterMount.current) {
      focusMapAfterMount.current = false;
      mapController.current?.focus();
    }
  };

  const remountMap = (): void => {
    setMapReady(false);
    setMapDiagnostics(null);
    setErrorCode(null);
    setStatusKey("mapLoading");
    focusMapAfterMount.current = true;
    setMapRevision((revision) => revision + 1);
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

      <div className="status-region" aria-live="polite" aria-busy={busy !== null}>
        <p role="status">{text[statusKey]}</p>
        {errorCode ? (
          <p className="error-message" role="alert">
            <strong>{errorCode}</strong>: {displayError(errorCode)}
          </p>
        ) : null}
      </div>

      <div className="spike-layout">
        <section aria-labelledby="storage-heading" className="panel">
          <h2 id="storage-heading">{text.storageHeading}</h2>
          <p>{text.storageHelp}</p>
          <form onSubmit={handleSave}>
            <div className="form-grid">
              <label>
                {text.requestId}
                <input
                  required
                  value={requestId}
                  disabled={busy !== null}
                  onChange={(event) => setRequestId(event.target.value)}
                />
              </label>
              <label>
                {text.safeInteger}
                <input
                  required
                  type="number"
                  step={1}
                  min={-2_147_483_648}
                  max={2_147_483_647}
                  value={Number.isNaN(safeInteger) ? "" : safeInteger}
                  disabled={busy !== null}
                  onChange={(event) => setSafeInteger(event.target.valueAsNumber)}
                />
              </label>
              <label className="wide-field">
                {text.echoText}
                <textarea
                  rows={3}
                  value={echoText}
                  disabled={busy !== null}
                  onChange={(event) => setEchoText(event.target.value)}
                />
              </label>
            </div>
            <div className="button-row">
              <button type="submit" disabled={busy !== null}>
                {text.save}
              </button>
              <button type="button" disabled={busy !== null} onClick={() => void handleLoad()}>
                {text.load}
              </button>
            </div>
          </form>
        </section>

        <section aria-labelledby="smoke-heading" className="panel">
          <h2 id="smoke-heading">{text.smokeHeading}</h2>
          <p>{text.smokeHelp}</p>
          <button type="button" disabled={busy !== null} onClick={() => void handleSmoke()}>
            {text.runSmoke}
          </button>
        </section>
      </div>

      <section aria-labelledby="map-heading" className="panel map-panel">
        <h2 id="map-heading">{text.mapHeading}</h2>
        <p>{text.mapHelp}</p>
        <div className="button-row">
          <button
            type="button"
            disabled={!mapReady}
            onClick={() => mapController.current?.zoomBy(1.2)}
          >
            {text.zoomIn}
          </button>
          <button
            type="button"
            disabled={!mapReady}
            onClick={() => mapController.current?.zoomBy(1 / 1.2)}
          >
            {text.zoomOut}
          </button>
          <button
            type="button"
            disabled={!mapReady}
            onClick={() => mapController.current?.resetCamera()}
          >
            {text.resetCamera}
          </button>
          <button type="button" onClick={remountMap}>
            {text.remountMap}
          </button>
        </div>
        <p>{mapReady ? text.mapReady : text.mapLoading}</p>
        <SpikeMapView
          key={mapRevision}
          label={text.mapHeading}
          controllerRef={mapController}
          onDiagnostics={setMapDiagnostics}
          onFailure={handleMapFailure}
          onReady={handleMapReady}
        />
      </section>

      <section aria-labelledby="report-heading" className="panel">
        <h2 id="report-heading">{text.reportHeading}</h2>
        <pre ref={reportRef} tabIndex={-1} aria-label={text.reportLabel} data-testid="s0-report">
          {JSON.stringify(
            {
              environment: isTauri() ? "native-tauri" : "browser-not-native-evidence",
              smoke: smokeReport,
              map: mapDiagnostics,
            },
            null,
            2,
          )}
        </pre>
      </section>
    </main>
  );
}
