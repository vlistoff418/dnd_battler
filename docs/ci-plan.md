# Proposed CI plan — S0 documentation only

Status: **PROPOSED; no CI provider selected and no workflow installed**. D-08 remains open. This file is a requirements-to-jobs plan, not a claim that remote CI exists or is green. Do not add a badge or infer success from this document.

## Common policy

- Use the locked stable toolchain: Rust `1.100.0` (`x86_64-pc-windows-msvc` for the current native target), Node `24.18.1`, and pnpm `11.23.0`.
- Use `pnpm install --frozen-lockfile` and Cargo `--locked`. Never skip a missing package script with a success flag.
- Use `pnpm.cmd` in Windows PowerShell steps. A future non-Windows runner may use its approved native pnpm invocation, but no secondary-OS support is currently claimed.
- Give every job an explicit timeout and retain command logs, versions, candidate SHA/diff, exit codes, and artifacts. Cancel only the job's own process tree.
- Keep headless checks independent of Tauri/WebView. Do not replace native WebView evidence with a browser test.
- `node scripts/check-bootstrap.mjs` is a static starter-kit check only; it is not a substitute for any application job below.
- Dependency audit, SBOM, licensing, signing, installer, notarization, and release publication remain future work.

## Job 1 — Headless Rust

Purpose: application/service and adapter-boundary checks without a desktop shell or WebView.

```powershell
cargo fmt --all -- --check
cargo test -p encounter-forge-application -p encounter-forge-persistence-sqlite --locked
cargo clippy -p encounter-forge-application -p encounter-forge-persistence-sqlite --all-targets --locked -- -D warnings
```

Expected current suite: 14 application tests (13 integration plus one exporter unit test) and seven SQLite integration tests. The count is descriptive, not a coverage or release-acceptance target. Preserve the ts-rs warning as visible diagnostic evidence; do not suppress it to make logs look clean.

## Job 2 — Frozen frontend checks

Purpose: validate the real `@encounter-forge/desktop` scripts and generated-TypeScript consumption.

```powershell
pnpm.cmd install --frozen-lockfile
pnpm.cmd --filter @encounter-forge/desktop lint
pnpm.cmd --filter @encounter-forge/desktop typecheck
pnpm.cmd --filter @encounter-forge/desktop test
pnpm.cmd --filter @encounter-forge/desktop build
```

Archive the frontend build output and warnings as diagnostics. The current approximately 636.11 kB chunk warning is not a performance gate and must not be converted into either PASS or FAIL without an approved budget.

## Job 3 — Rust-owned contracts and compatibility

Purpose: prove deterministic TS/JSON Schema/fixture/manifest generation and v1 compatibility independently of the frontend build.

```powershell
cargo run -p encounter-forge-application --bin export-s0-contracts --locked -- --check
cargo test -p encounter-forge-application --test s0_contract_compat --locked
```

The drift check compares 12 generated artifacts byte-for-byte without writing them. Compatibility coverage includes Unicode tagged payloads, signed 32-bit JSON integers, malformed/version/size rejection, checked fixtures, and unknown-field rejection. Serde runtime behavior and schemars `additionalProperties: false` are required because ts-rs ignores `deny_unknown_fields` when generating TypeScript.

Generation without `--check` is a reviewed local maintenance action, not an unattended CI rewrite.

## Job 4 — SQLite integration and failure paths

Purpose: retain visible storage diagnostics and real transaction failure evidence separately from general headless tests.

```powershell
cargo test -p encounter-forge-persistence-sqlite --test s0_sqlite --locked -- --nocapture
```

Required observations include bundled SQLite version, per-connection `foreign_keys=ON`, `journal_mode=WAL`, `synchronous=FULL` (`2`), 5000 ms busy timeout, Unicode close/reopen/read, statement rollback, genuine deferred-FK failure at COMMIT (extended code 787 in the current fixture), no false success ACK, no-write validation failures, WAL failure rejection, and newer-schema rejection.

This job does not prove crash-after-ACK, power loss, disk-full behavior, network-filesystem durability, backup/replay, production migrations, AT-33, or AT-34.

## Job 5 — Windows workspace and Tauri build

Purpose: compile/lint/test the complete current workspace and produce the native executable without claiming runtime WebView evidence.

```powershell
pnpm.cmd install --frozen-lockfile
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --locked
pnpm.cmd --filter @encounter-forge/desktop exec tauri build --no-bundle
```

Artifact:

```text
target/release/encounter-forge-desktop.exe
```

Record its SHA-256. `tauri build --no-bundle` does not create or validate an installer. The placeholder `apps/desktop/src-tauri/icons/icon.ico` must remain available to `tauri-build` unless a later approved change replaces the resource strategy.

A hosted `windows-latest` runner may prove only what its actual image and commands establish. It is **not** proof of Windows 11 Pro build 26300, an integrated GPU, hardware WebGL, native IPC behavior, or §15.1 performance.

## Job 6 — Native Windows 11 WebView smoke

Status: **Manual functionality observed; formal Q3 handoff incomplete; not automated in S0**. Run on an identified Windows 11 x64 host with a recorded WebView2 runtime and the exact release artifact from Job 5.

Use the manual Q3 procedure in `docs/development.md`: background launch with PID, explicit 15-minute deadline, separate stdout/stderr logs, native IPC success/error checks, Unicode save, normal close/relaunch/load of the same ID, explicit WebGL diagnostics, pan/zoom/resize/DPR/remount, RU/EN keyboard/focus, native screenshots, copied machine-readable JSON, normal close, and recorded-tree cleanup.

Manual native Release smoke passed all 10 checks on 2026-11-29. Production CSP enforcement was confirmed by REJECTED_BY_CSP. Native CI automation remains NOT_VERIFIED.

A future Tauri WebDriver or other native harness requires separate approval, dependency review, and proof that it drives the real native WebView. No such dependency or workflow is approved here.

## Job 7 — Controlled-device performance observations

Run only after G1–G3 pass and keep it separate from build and native-smoke verdicts. Use a controlled, inventoried device; for §15.1 reference comparison, that means the proposed 4 physical cores, 16 GB RAM, integrated WebGL GPU, SSD, and 1920×1080 environment or an explicitly documented different configuration.

The current development host (6 physical cores, 31.61 GB RAM, discrete RTX 4060 Ti) is not that reference. A generic `windows-latest` runner is not a controlled integrated-GPU device.

S0 permits only lightweight release-mode observations: the existing 100×100 geometric grid and 100 token placeholders, a short pan/zoom sequence, raw frame intervals, generated-IPC latency, FULL commit and close/reopen/read timing, and separate main/WebView memory. Record raw values and method; do not add a complex benchmark harness or long repetition campaign.

The current S0 UI does not expose frame/IPC/SQLite timing or memory metrics. Those measurements are therefore NOT_VERIFIED until an approved method/instrumentation exists. No full §15.1 workload, 100-active-effects/4096×4096-map acceptance run, or AT-34 claim is authorized by this plan.

## Proposed dependency order

```text
Headless Rust ─┐
Frontend ──────┼─> Workspace/Tauri build ─> Native Windows WebView smoke ─┐
Contracts ─────┤                                                          ├─> Optional controlled-device observations
SQLite ────────┘                                                          ┘
```

The diagram expresses evidence dependencies, not an installed pipeline. Final S0 verification still requires frozen-candidate QA and independent review/audit. No downstream S1 task or release publication is unlocked by this document alone.
