# Encounter Forge

Локальный desktop-симулятор боя D&D 5e (2014). Авторитетное ядро Rust, интерфейс React/TypeScript, карта PixiJS/WebGL, Tauri 2 и SQLite. Не требует облака или LLM во время игры.

**Состояние:** S2-003 (вертикальный UI-срез и базовое сохранение) завершён 30.11.2026. S0-001 принят с ограничениями; ADR-001 принят. Реализованы headless domain, события/replay, revision/idempotency, command gateway, scripted/auto/manual кубы, инициатива, машина ходов, spatial-геометрия, перемещение/Dash, оружейные атаки и типизированный урон, production SQLite-стор боя (события + квитанции + снимок, COMMIT до ACK) и desktop-UI: список боёв с созданием/переоткрытием, setup/combat-экраны, токены с ПЗ, инициатива, действия (Move/Dash/Attack/EndTurn), drag/клавиатурный предпросмотр пути, диалоги бросков, журнал, RU/EN. UI не содержит игровых правил: все решения и броски идут через gateway. S2-004 (целевая стабилизация) завершён 01.12.2026 (`DONE`): по сообщению оператора полный GitHub Actions workflow прошёл после исправления форматирования. Следующая задача — S3-001, ещё не начата. Полный статус и критерии приёмки: [дорожная карта](docs/roadmap.md).

## Разработка на Windows

Основная цель: Windows 11 x64, MSVC Build Tools/Windows SDK, WebView2 Runtime. Rust 1.100.0 (edition 2024), Node.js 24.18.1, pnpm 11.23.0. Точные версии зависимостей находятся в manifests и lockfiles. macOS/Linux пока не подтверждены.

В PowerShell из корня проекта:

```powershell
pnpm.cmd install --frozen-lockfile
pnpm.cmd --filter @encounter-forge/desktop exec tauri dev
```

Для Release:

```powershell
pnpm.cmd --filter @encounter-forge/desktop exec tauri build --no-bundle
.\target\release\encounter-forge-desktop.exe
```

`--no-bundle` создаёт исполняемый файл, не установщик. Бой хранится в `combat.sqlite` в app-data Tauri; S0-спайк использует одноразовую `s0-spike.sqlite`. Не меняйте ExecutionPolicy ради запуска pnpm.

## Проверки

Запускайте проверки, относящиеся к изменению. Перед публикацией крупного этапа полезен полный набор; не нужно исполнять его после каждой мелкой правки. GitHub Actions (`.github/workflows/checks.yml`) запускает полный набор на Windows x64 при push, pull request и ручном запуске: frozen install, frontend build до Rust-сборки Tauri, workspace/headless, оба contract drift и SQLite diagnostics. Версии инструментов не менялись. CI не заменяет нативный WebView/GPU smoke. Первый прогон S2-004 выявил ошибку форматирования Rust; после исправления оператор сообщил об успешном полном прогоне. SHA успешного коммита и ссылка на прогон не предоставлены.

```powershell
# Rust
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --locked
# Headless (S0 persistence, S1 core, S2 spatial)
cargo test -p encounter-forge-domain -p encounter-forge-spatial -p encounter-forge-combat-engine -p encounter-forge-application -p encounter-forge-test-support -p encounter-forge-persistence-sqlite --locked
cargo clippy -p encounter-forge-domain -p encounter-forge-spatial -p encounter-forge-combat-engine -p encounter-forge-application -p encounter-forge-test-support -p encounter-forge-persistence-sqlite --all-targets --locked -- -D warnings
# Generated contracts and storage
cargo run -p encounter-forge-application --bin export-s0-contracts --locked -- --check
cargo run -p encounter-forge-application --bin export-combat-contracts --locked -- --check
cargo test -p encounter-forge-persistence-sqlite --test s0_sqlite --locked -- --nocapture
# Frontend
pnpm.cmd --filter @encounter-forge/desktop lint
pnpm.cmd --filter @encounter-forge/desktop typecheck
pnpm.cmd --filter @encounter-forge/desktop test
pnpm.cmd --filter @encounter-forge/desktop build
```

Для намеренного изменения Rust DTO используйте соответствующий exporter без `--check`, затем проверьте diff сгенерированных файлов. Combat v1 публикует JSON Schema, fixtures и TypeScript DTO (ts-rs) в `apps/desktop/src/generated/combat/`; руками их не копировать. Для изменения IPC, SQLite, GPU или UI проверяйте соответствующие нативные сценарии: IPC success/error, сохранение → закрытие → повторный запуск → загрузка того же ID, WebGL/pan/zoom/resize/remount, RU/EN keyboard/focus, ограничения CSP/навигации. Сохраните краткие результаты; если нативный запуск невозможен, отметьте NOT_VERIFIED. Браузер не заменяет WebView.

## Работа с ИИ

Запустите `opencode.cmd` в корне, выберите доступную модель Kimi в `/models` (или другую модель) и встроенный `build`. Репозиторий рассчитан на OpenCode V2 (проверенная ранее версия CLI 2.2.5), без проектных подагентов, skills и специальных команд. Авторизацию и глобальные настройки не меняем. Права на обычные проектные проверки настроены в `opencode.jsonc`; неизвестные shell-команды требуют подтверждения. Git-публикация только по запросу.

Например: «Продолжай разработку по roadmap. Реализуй следующую незавершённую задачу, напиши тесты, исправь ошибки и обнови статус». Или: «Реализуй S1-001 по ТЗ». Агент работает самостоятельно по [AGENTS.md](AGENTS.md). В новом сеансе достаточно прочитать roadmap, нужные разделы спецификации и фактический код.

## Документы

- [AGENTS.md](AGENTS.md): единая инструкция для агента.
- [Оригинальное ТЗ](docs/spec/product-spec.md): полные требования, правила и критерии, неизменено.
- [Архитектура](docs/architecture.md): принятый стек, технические границы и оставшиеся решения.
- [Дорожная карта](docs/roadmap.md): задачи S0–S7, зависимости, статус, acceptance scenarios и краткие результаты.

Подробные исторические отчёты S0 и старая агентная инфраструктура доступны в Git (`f32d00b`).
