# Architecture — target boundaries and implemented S0 subset

Source: product spec §12–14 and §18.2. The original specification takes precedence. This page now distinguishes the real S0 compatibility slice from the proposed production architecture; native functional compatibility is demonstrated by operator evidence; formal Q3 and gameplay/release acceptance are not claimed.

## Implemented S0 data flow

```mermaid
flowchart TD
  UI[React S0 smoke UI] --> ADAPTER[Thin invoke adapter\napps/desktop/src/s0/ipc.ts]
  UI --> PIXI[Explicit Pixi WebGL spike map]
  ADAPTER --> IPC[Tauri s0_commit / s0_load]
  IPC --> BLOCK[spawn_blocking + in-process Mutex]
  BLOCK --> APP[S0Service\nencounter-forge-application]
  APP --> PORT[S0Repository / S0ReadRepository]
  SQLITE[S0SqliteRepository\nencounter-forge-persistence-sqlite] --> PORT
  SQLITE --> DB[Disposable app-data s0-spike.sqlite]
```

Actual dependency direction:

- `encounter-forge-persistence-sqlite` depends on `encounter-forge-application`; application does not import SQLite, Tauri, React, DOM, or WebView.
- `encounter-forge-desktop` composes application and persistence and owns the fixed app-data DB path. No SQL or arbitrary path crosses IPC.
- `S0Service` performs validation and returns `committed: true` only after repository COMMIT succeeds. The storage adapter is synchronous and serialized by the desktop's in-process `Mutex`; blocking work uses `spawn_blocking`.
- Rust DTOs feed ts-rs TypeScript and schemars JSON Schema. The TypeScript adapter consumes generated types but handwritten command names remain transport glue.
- Pixi constructs `WebGLRenderer` explicitly and owns local canvas/camera lifecycle only. No game rules, combat math, or authoritative spatial model exists in the WebView spike.
- The S0 DB contains only disposable `s0_` schema-v1 tables. There is no production command envelope, event journal, reducer/replay, snapshot, pending decision, undo/redo, backup, or combat engine.

Operator-provided results on 2026-11-29 establish native IPC, save/relaunch, WebGL 2.0, GPU limits, resize, renderer remount and keyboard operation on the current Windows host. Formal Q3 artifacts, mixed-DPI transitions and complete RU/EN focus coverage remain incomplete. See `docs/development.md`, `docs/testing.md`, and accepted `docs/adr/ADR-001-stack.md`.

## Target production architecture (normative direction, not implemented by S0)

```mermaid
flowchart TD
  UI[React / Pixi view] --> IPC[Tauri IPC adapter]
  IPC --> APP[Application gateway]
  APP --> ENG[Combat engine]
  ENG --> API[Rules API]
  ENG --> DOM[Domain / spatial]
  APP --> PORT[Repository / dice / clock ports]
  SQLITE[Production SQLite adapter] --> PORT
  RULES[Rules 2014] --> API
  RULES --> DOM
  APP --> VIEW[Read projections]
  VIEW --> IPC
```

- Rust stable edition 2024 remains authoritative. The selected S0 stack is Tauri 2.12.7, React 19.3.1 + strict TypeScript 5.9.3, Vite 8.4.0, PixiJS 8.23.0 explicit WebGL, pnpm 11.23.0, and rusqlite 0.43.0 bundled. Exact direct versions and lockfile references are in `docs/development.md` and ADR-001.
- Domain/spatial must remain free of OS I/O, RNG, UI, and SQLite. `rules-5e2014` owns edition-specific mechanics; the engine owns generic resolution; application owns the command gateway, controller permissions, and adapter coordination. UI only submits intentions and renders read models.
- Crate granularity may be simplified at early stages without violating logical boundaries. Only application, persistence-sqlite, and desktop packages exist now; other crate directories are placeholders.
- Production commands require command ID, encounter ID, expected revision, actor/source/correlation, and payload. Stale or illegal commands must be rejected without mutation; idempotency and conflicts are checked by command ID/payload. Event batch, receipt, and projection are durable before ACK.
- PendingResolution must be serializable and typed with handler version/stack. Decisions and rolls persist; replay applies facts rather than rerunning RNG. Undo/redo branches and canonical hashes remain future implementation requirements.
- Content definitions are immutable/revisioned and separate from scene instances. Rules API, IR, DTO, and DB versions evolve independently. Static SRD 5.1 data only; unknown rules require explicit support/ruling rather than fabricated automation.
- Security remains local-first: narrow Tauri capabilities/CSP, no remote navigation, arbitrary shell, direct WebView SQL, required network, LLM runtime, or autonomous combat controller. One authoritative writer per scene and heavy work outside the GUI event loop remain production obligations; the S0 in-process Mutex alone does not prove them.

## Current native/security configuration

The S0 shell has one local `main` capability with empty permissions, `withGlobalTauri: false`, no plugins, and only two registered custom commands. Production CSP permits self and Tauri local IPC endpoints, denies objects/base/form/frame ancestors, and contains no remote origin, `unsafe-eval`, or `unsafe-inline`. Development HMR exceptions are separate in `devCsp`. The main window is created with trusted-origin navigation and new-window denial handlers. Release CSP enforcement is confirmed; navigation and new-window denial were tested directly in Dev. Pixi uses `pixi.js/unsafe-eval` for CSP-compatible execution without relaxing CSP.

The renderer's 100×100/100-token scene is a compatibility fixture, not the §15.1 full performance scene. The current host is Windows 11 Pro build 26300 x64 with a discrete RTX 4060 Ti, 6 physical cores, and 31.61 GB RAM; it is not the proposed integrated-GPU reference. No secondary OS support, installer/signing, performance budget, AT-33, or AT-34 is claimed.

CI is documentation-only in `docs/ci-plan.md`. Headless, frontend, contracts, SQLite, native build, real Windows WebView smoke, and controlled-device performance must remain separate evidence domains; `windows-latest` cannot establish native integrated-GPU compatibility.
