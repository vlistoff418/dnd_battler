# Encounter Forge

Репозиторий агентной разработки Encounter Forge по неизменяемому ТЗ v1.0 (25.11.2026). После S0 Developer D1–D3 здесь уже находятся реальные Rust/React исходники, Cargo/pnpm workspaces и lockfiles, но это **только compatibility spike, не готовое приложение и не production game engine**. Игровые правила, боевой движок, каталог и production save/event journal не реализованы.

На 2026-11-29 оператор подтвердил успешные сборки, 21 Rust-тест, 7 frontend-тестов, 10/10 native IPC smoke, WebGL 2.0, SQLite save/relaunch/load и runtime CSP. ADR-001 принят оператором. Формальный Q3 handoff и независимые reviewer/spec-auditor заключения ещё не завершены: S0-001 остаётся IN_PROGRESS / NOT_VERIFIED; публикация и S1 заблокированы. AT-33, AT-34 и gameplay acceptance не подтверждены. macOS/Linux support не заявляется.

## Текущий S0 стек

Точно зафиксированы Rust 1.100.0 (edition 2024, stable MSVC), Node 24.18.1, pnpm 11.23.0, Tauri 2.12.7, React 19.3.1, PixiJS 8.23.0, Vite 8.4.0, TypeScript 5.9.3, ts-rs 12.0.1, schemars 1.2.3 и rusqlite 0.43.0 bundled (SQLite 3.54.1). Остальные direct versions и transitive resolutions находятся в manifests, `Cargo.lock` и `pnpm-lock.yaml`; сводка — в `docs/development.md` и ADR-001.

## Проверка и запуск на Windows

Откройте PowerShell в корне репозитория. Используйте `pnpm.cmd`, `npm.cmd` и `opencode.cmd`; не меняйте ExecutionPolicy и не устанавливайте системные инструменты без разрешения оператора.

```powershell
pnpm.cmd install --frozen-lockfile
cargo test -p encounter-forge-application -p encounter-forge-persistence-sqlite --locked
cargo run -p encounter-forge-application --bin export-s0-contracts --locked -- --check
pnpm.cmd --filter @encounter-forge/desktop lint
pnpm.cmd --filter @encounter-forge/desktop typecheck
pnpm.cmd --filter @encounter-forge/desktop test
pnpm.cmd --filter @encounter-forge/desktop build
pnpm.cmd --filter @encounter-forge/desktop exec tauri build --no-bundle
```

Полный набор headless/frontend/workspace/SQLite gates и фактические результаты приведены в `docs/testing.md`.

Release executable:

```text
target/release/encounter-forge-desktop.exe
```

Это unbundled native build, не installer и не подписанный релиз. S0 использует disposable `s0-spike.sqlite` в Tauri app-data directory; не помещайте туда ценные данные.

**Для native Q3 обязательно следуйте `docs/development.md` §4:** background launch с PID/deadline/logs, on-screen native IPC smoke, Unicode save → normal close → relaunch → load того же ID, WebGL diagnostics и native screenshots, pan/zoom/resize/DPR/remount, RU/EN keyboard/focus, затем нормальное закрытие и controlled cleanup. Release GUI может не писать в console, поэтому JSON и screenshots обязательны. При удалённом управлении OpenCode через phone/ZeroTier без доступа к окну нужно остановиться на Q3 и передать оператору точные инструкции из документа. Browser evidence не заменяет native WebView.

`node scripts/check-bootstrap.mjs` по-прежнему проверяет только static starter-kit invariants; это не application build/test. CI существует только как предложение `docs/ci-plan.md`, без workflow и выбранного provider.

## Работа с OpenCode и задачами

1. Проверьте `opencode.cmd --version` (в inventory записан `v2.2.5`) и `opencode.cmd models`. Конфигурация предназначена для OpenCode V2; для V1 см. `docs/opencode-setup.md`, не переносите V2 права без миграции.
2. Запустите `opencode`, выберите Kimi For Coding и нужную модель в `/models`, основной агент — `orchestrator`.
3. `/init-project` — проверка репозитория и доступности агентов без создания приложения.
4. `/analyze S0-001` — анализ текущего плана; `/implement S0-001` разрешает только утверждённый scope. D1–D4 и последующие QA/review выполняются по `docs/workflow.md`; автоматический переход к S1 не разрешён.
5. `/audit S0-001` — независимая проверка, `/resume S0-001` — восстановление контекста по фактическому diff/evidence без доверия к старым summary.

## Что читать

- `docs/spec/product-spec.md` — оригинальное ТЗ, неизменённое и приоритетное.
- `docs/project-map.md` и `docs/architecture.md` — фактический S0 subset и будущие границы отдельно.
- `docs/development.md` — prerequisites, все gates, disposable DB и точная native Q3/remote handoff процедура.
- `docs/testing.md` — executed evidence, warnings и NOT_VERIFIED gaps.
- `docs/adr/ADR-001-stack.md` — ACCEPTED stack decision, ts-rs/SQLite/Tauri evidence и limitations.
- `docs/ci-plan.md` — только предлагаемое разделение CI jobs.
- `docs/roadmap.md` и `docs/backlog.json` — декомпозиция S0–S7, не оценка сроков.
- `docs/requirements-index.md` и `docs/acceptance-matrix.md` — навигация и неизменяемая baseline matrix из 40 AT.
- `docs/open-decisions.md` — evidence-backed inventory и оставшиеся решения.
- `docs/opencode-setup.md` — модели, права, команды, smoke test.
- `docs/workflow.md` — контракт выполнения задач, отчётов и публикации только принятых задач.

Репозиторий не содержит платного контента D&D, автономного игрового контроллера или доказательства gameplay/release acceptance. Build/test success не является native, performance или release verdict.
