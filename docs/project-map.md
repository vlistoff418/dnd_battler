# Карта проекта

Состояние на S0-001 после Developer D1–D3: созданы реальные Cargo/pnpm workspaces, lockfiles, два headless-crate и desktop compatibility spike. Это **не production engine и не готовое приложение**. Native IPC/WebGL и сохранение функционально подтверждены оператором; формальный Q3 handoff, AT-33, AT-34 и gameplay acceptance остаются NOT_VERIFIED. Каталоги, не перечисленные ниже как реализованные, по-прежнему содержат только README с будущими границами.

| Path | Фактическое состояние и ответственность |
|---|---|
| `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` | Workspace из `application`, `persistence-sqlite` и `apps/desktop/src-tauri`; Rust 1.100.0, edition 2024, stable MSVC. |
| `package.json`, `pnpm-workspace.yaml`, `pnpm-lock.yaml` | Node 24.18.1, pnpm 11.23.0; единственный frontend package — `@encounter-forge/desktop`. |
| `crates/application` | **Реализован S0 subset:** версионированные DTO, validation, `S0Service`, repository/read ports и exporter TS/JSON Schema/fixtures. Нет combat gateway, правил или игрового состояния. |
| `crates/persistence-sqlite` | **Реализован S0 subset:** disposable `s0_` schema v1, bundled SQLite, WAL/FULL/FK, транзакции и typed read/reopen. Нет production journal/snapshot/backup/replay. |
| `crates/domain` | Будущие typed values, IDs, entities и invariants; сейчас placeholder. No OS RNG, wall clock, Tauri, SQLite or UI. |
| `crates/spatial` | Будущие grid/footprint/path/targeting и deterministic geometry; сейчас placeholder. |
| `crates/rules-api` | Будущие versioned rules contracts и limited effect IR; сейчас placeholder. |
| `crates/rules-5e2014` | Будущие механики редакции 2014, source records и tests; сейчас placeholder, правила не автоматизированы. |
| `crates/combat-engine` | Будущие resolution state machine, events/reducer и continuations; сейчас placeholder. |
| `crates/content` | Будущие static package schemas, validation и provenance; сейчас placeholder. |
| `crates/test-support` | Будущие scripted dice, deterministic clock/IDs и headless harness; сейчас placeholder. |
| `apps/desktop/src-tauri` | **Реализован thin S0 shell:** `s0_commit`/`s0_load`, fixed app-data DB, in-process single writer, `spawn_blocking`, local capability/CSP. Native Release execution подтверждена; trusted-origin navigation и запрет новых окон проверены в Dev. |
| `apps/desktop/src/App.tsx` | S0 UI для IPC smoke, Unicode save/reload, RU/EN controls и машиночитаемого on-screen report. Не игровой интерфейс. |
| `apps/desktop/src/s0` | Thin generated-DTO invoke adapter и native-smoke orchestration. Browser result явно не засчитывается как native evidence. |
| `apps/desktop/src/renderer/spikeMap.ts` | Explicit Pixi `WebGLRenderer`, geometric 100×100 grid/100 tokens, pan/zoom/resize/DPR/remount diagnostics. Native WebGL 2.0 подтверждён на RTX 4060 Ti. |
| `apps/desktop/src/generated/s0` | Пять файлов, сгенерированных ts-rs из Rust; не редактировать вручную. |
| `apps/desktop/src/features`, `state`, `components` | Будущие product UI boundaries; сейчас placeholder README. Zustand/Radix/Tailwind не добавлены. |
| `packages/contracts/s0/v1` | Три schemars JSON Schema, three checked fixtures и manifest; вместе с пятью TS files drift gate проверяет 12 artifacts. |
| `content-packs/srd51` | Будущий SRD 5.1-only pack, provenance и licensing; данных и automation claim в S0 нет. |
| `tests/scenarios` | Будущие deterministic acceptance fixtures; игровых scenarios в S0 нет. |
| `docs/development.md` | Точные versions, local gates, release executable, disposable DB и обязательная manual native Q3 процедура. |
| `docs/ci-plan.md` | Только предложение раздельных CI jobs; провайдер и runners не выбраны, workflow отсутствует. |

Прочее: `.opencode/` — roles/skills/commands; `docs/spec/` — неизменяемый источник требований; `docs/tasks/` — task context и orchestrator-owned reports; `docs/adr/` — decision records (ADR-001 ACCEPTED 2026-11-29); `docs/rules/` — будущая rule provenance; `scripts/check-bootstrap.mjs` — только static starter-kit validation. Логи и native artifacts в `target/s0-evidence/` локальны и игнорируются Git.
