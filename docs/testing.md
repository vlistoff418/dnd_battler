# Verification strategy
Original §15–16 is normative. There are no application tests yet. `node scripts/check-bootstrap.mjs` verifies only this starter kit. All ATs begin NOT_VERIFIED.

## Planned gates (create on S0, do not claim executed yet)
- Rust: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`. Establish a separate headless-only test command without WebView dependencies. S0 records actual crate names and supported toolchain.
- Frontend: pnpm scripts `lint`, `typecheck`, `test`, `build` after implementation defines them; use `pnpm install --frozen-lockfile` in CI after real lockfile exists. Do not skip nonexistent scripts with success flags.
- Contracts: generated TS/schema drift and compatibility fixtures, validate content provenance and support.
- UI: Vitest + Testing Library, Playwright browser harness, native Tauri WebView smoke separately. Windows 11 primary; macOS/Linux not claimed before real tests. Native bundler and offline smoke on claimed OS.
- Release: security/dependency audit, SBOM/license checks, performance budgets from §15.1; measure, don't invent. CI runner and exact commands pinned and verified in S0; no fake green workflow in starter archive.

## Test method
Scripted dice, deterministic IDs/time, golden scenarios with initial state/commands/decisions/rolls/events/final hash. Unit formulas and guards; property ranges, idempotency, path legality, replay. SQLite integration and crash after ACK, save pending decision, undo/redo same rolls, corrupt import/zip traversal, disk full and migration. UI: preview purity, keyboard, RU/EN, accessibility and offline. Aim ≥85% line coverage in core/rules, not substitute for mandatory branches. Every automated content record needs happy and negative/edge tests.

## Evidence
For each check record exact command, exit code, environment, time, log/fixture reference, candidate revision/diff, requirement/AT IDs. NOT_VERIFIED if tools/platform absent; never conflate build with acceptance. Full original AT matrix in docs/acceptance-matrix.md. S0 gates separate from game ATs.
