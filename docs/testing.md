# Verification strategy and current S0 evidence

Original product spec §15–16 and the immutable acceptance matrix remain normative. This page separates historical D1–D3 evidence from operator-provided regression and native results on 2026-11-29. **S0-001 is not VERIFIED; formal Q3 handoff, AT-33, AT-34, and all gameplay/release ATs remain NOT_VERIFIED.** No production combat engine or production save system is claimed.

## 1. Executed local commands

The following commands are the actual reproducible S0 gates. On the current Windows host, use `pnpm.cmd`; do not change PowerShell ExecutionPolicy. `Cargo.lock` and `pnpm-lock.yaml` must remain present and locked/frozen modes must not be bypassed.

```powershell
# Static starter-kit validation only.
node scripts/check-bootstrap.mjs

pnpm.cmd install --frozen-lockfile
cargo fmt --all -- --check
cargo test -p encounter-forge-application -p encounter-forge-persistence-sqlite --locked
cargo clippy -p encounter-forge-application -p encounter-forge-persistence-sqlite --all-targets --locked -- -D warnings
cargo run -p encounter-forge-application --bin export-s0-contracts --locked -- --check
cargo test -p encounter-forge-persistence-sqlite --test s0_sqlite --locked -- --nocapture
pnpm.cmd --filter @encounter-forge/desktop lint
pnpm.cmd --filter @encounter-forge/desktop typecheck
pnpm.cmd --filter @encounter-forge/desktop test
pnpm.cmd --filter @encounter-forge/desktop build
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --locked
pnpm.cmd --filter @encounter-forge/desktop exec tauri build --no-bundle
```

Every frontend script exists in `apps/desktop/package.json`; no nonexistent-script success flag is used.

### D1–D3 evidence summary

These are developer-reported exit results with final logs inspected by the orchestrator during D1–D3 handoff. They are not a substitute for Q1/Q2 frozen-candidate QA, Q3, or independent review/audit.

| Command / area | Recorded result | Local ignored evidence |
|---|---|---|
| `node scripts/check-bootstrap.mjs` | Exit 0; original-spec/task/AT/agent/command/skill invariants passed | `target/s0-evidence/logs/d3/final-bootstrap-check.log` |
| `pnpm.cmd install --frozen-lockfile` | Exit 0; lockfile already up to date | `target/s0-evidence/logs/d3/pnpm-frozen-install.log` |
| `cargo fmt --all -- --check` | Exit 0; no diff output expected | `target/s0-evidence/logs/d2/cargo-fmt-all-check.log`; D3 final combined headless log |
| Headless two-crate `cargo test ... --locked` | Exit 0; 14 application + 7 SQLite tests | `target/s0-evidence/logs/d3/final-headless-test.log` |
| Headless two-crate Clippy | Exit 0 with visible ts-rs attribute warning | `target/s0-evidence/logs/d3/final-headless-clippy.log` |
| Contract exporter `--check` | Exit 0; 12 files matched byte-for-byte | `target/s0-evidence/logs/d3/final-contract-drift.log` |
| SQLite `s0_sqlite --nocapture` | Exit 0; 7 tests; SQLite `3.54.1`, FK `1`, WAL, FULL `2`, timeout `5000`, deferred-FK COMMIT code `787` | `target/s0-evidence/logs/d3/final-sqlite-integration-nocapture.log` |
| Frontend lint / typecheck | Both exit 0 | `target/s0-evidence/logs/d3/final2-frontend-lint.log`, `final2-frontend-typecheck.log` |
| Frontend test | Exit 0; 1 file, 2 tests | `target/s0-evidence/logs/d3/final2-frontend-test.log` |
| Frontend build | Exit 0; 765 modules; main chunk 620.49 kB / 186.62 kB gzip and >500 kB warning | `target/s0-evidence/logs/d3/final2-frontend-build.log` |
| Full-workspace Clippy | Exit 0 | `target/s0-evidence/logs/d3/final-workspace-clippy.log` |
| Full-workspace test | Exit 0; 21 Rust tests, zero failures; desktop has no Rust unit tests | `target/s0-evidence/logs/d3/final-workspace-test.log` |
| Full-workspace build | Exit 0 | `target/s0-evidence/logs/d3/final-workspace-build.log` |
| Tauri `build --no-bundle` | Background record exit 0; release executable produced | `target/s0-evidence/logs/d3/final3-tauri-build.log`, `final3-tauri-build-monitor.log`, `final-release-artifact.log` |
| Static native security config inspection | `STATIC_SECURITY_CONFIG_PASS`; runtime probes explicitly NOT_VERIFIED | `target/s0-evidence/logs/d3/final-static-security-check.log` |

`node scripts/check-bootstrap.mjs` remains **starter-only**: it does not compile or test the Rust/React application, OpenCode runtime, game rules, native WebView, or any AT.

The ts-rs warning that `deny_unknown_fields` is ignored during TS generation is expected and visible in test/build logs. Serde unknown-field rejection and schemars `additionalProperties: false` have executed tests. Suppressing the warning would remove useful contract evidence.

The recorded D3 release artifact was `target/release/encounter-forge-desktop.exe`, SHA-256 `D36236D45BE6FFE4EF0E6746C0FBF0129F2970B05C674B6B257725FF5E779153`. A successful build is not a native launch result.

### Operator-provided regression and native results — 2026-11-29

- Bootstrap, 12-file drift check, headless and workspace builds/tests/Clippy, rustfmt, frozen install, frontend lint/typecheck/test/build and Tauri Release build passed in the reported sessions. Frontend: 7/7 in three files; Rust: 21/21. Final frontend build: 773 modules, 636.11 kB main chunk (190.42 kB gzip).
- Release native IPC: 10/10, including `REJECTED_BY_CSP`. WebGL 2.0 on RTX 4060 Ti via ANGLE/D3D11; texture limit 16384, DPR 1, 100×100 grid and 100 tokens. Save/relaunch/load, resize/remount and keyboard operation were reported successful.
- Final Release SHA-256: `3C97A16E1377EB43DE34A5DB9891C6877A9F99680E149941D36D4079A802FA17` (operator-provided).
- Missing formal Q3 process/log bundle, final native screenshots/checklist, mixed-DPI and full RU/EN focus evidence are not inferred. Independent reviewer/spec-auditor and candidate Git capture remain pending. The frozen install preceded final security edits; the frontend dependency graph was not reported changed afterward.

## 2. What the current tests establish

### Headless and contracts

- The application and persistence crates execute without Tauri, DOM, or WebView dependencies. This is adapter-boundary evidence for the spike, not the §13.3 full headless-combat acceptance scenario.
- Rust owns five generated TS DTO files, three JSON Schemas, three v1 fixtures, and one manifest. The exporter drift check is non-mutating and byte-for-byte.
- Tests cover Unicode tagged payloads, safe signed 32-bit numbers, fixtures, deterministic output, unknown fields, malformed/unsupported/oversized input, bounded IDs/payload/raw JSON, safe errors, and typed reads.
- The handwritten invoke adapter has two Vitest tests for JSON and error recognition. They do not invoke a real Tauri backend.

### SQLite

Seven integration tests use real bundled SQLite and prove the disposable S0 schema's WAL/FULL/FK configuration, Unicode commit and close/reopen/read, statement rollback, genuine deferred-FK failure at COMMIT without a success response, validation no-write behavior, WAL failure rejection, newer-schema rejection, and safe read errors.

They do **not** prove power loss, crash-after-ACK, disk-full handling, network-filesystem durability, backup, replay, production migrations, multi-process singleton behavior, or production event/receipt/snapshot semantics.

### Build and security configuration

The workspace and unbundled native executable compile. Static inspection confirms a local `main`-only empty-permissions capability, no plugins/global Tauri object, and production CSP without remote origins, `unsafe-eval`, or `unsafe-inline`. Development HMR exceptions are confined to `devCsp`.

Static inspection alone does not prove runtime behavior. The updated Release smoke confirms enforced connect-src rejection (`REJECTED_BY_CSP`); Dev manually confirmed external navigation and new-window denial. Direct Release navigation denial was not exercised.

## 3. Native Q3 — functional checks passed; formal handoff pending

The following are the full Q3 checklist and require evidence from the real Windows 11 native WebView and must not be replaced by Vitest, Vite, a browser, or Playwright:

- native generated-DTO IPC success and structured-error roundtrips, including every implemented on-screen smoke check;
- manual Unicode save, normal close, release relaunch, and typed load of the same ID/payload;
- actual explicit WebGL/WebGL2 context, version/vendor/renderer availability, `MAX_TEXTURE_SIZE`, 100×100/100-token scene, and context-loss state;
- pan, zoom, resize, DPR, renderer unmount/remount/destruction, and native screenshots;
- RU/EN keyboard/focus behavior in the spike;
- runtime undeclared-command/shell/SQL/remote-fetch checks with enforced CSP attribution;
- clean process exit and absence of orphans from the recorded Tauri/WebView process trees.

Use `docs/development.md` §4 exactly. It defines background launch, PID and 15-minute deadline, `target/s0-evidence/logs/native/` stdout/stderr/process logs, native JSON/screenshot paths, remote phone/ZeroTier operator handoff, normal close, and last-resort cleanup of only the recorded process tree. Release GUI stdout/stderr may be empty; on-screen JSON and screenshots are mandatory.

If manual native work cannot be performed, STOP at Q3 and return precise operator instructions. Missing execution/artifacts means NOT_VERIFIED; an executed failed check means FAIL. Neither is PASS, and neither permits a VERIFIED task claim or publication.

## 4. Performance observations — not acceptance

No native performance baseline has been executed. Additional lightweight measurements are allowed only after G1–G3 pass and must not delay compatibility work or introduce a complex benchmark harness.

Planned observations use the release executable and the existing 100×100 grid/100 tokens with a short scripted pan/zoom sequence. Record raw frame intervals, generated-IPC latency, FULL commit and close/reopen/read timing, and main-process/WebView memory separately, together with hardware, storage, power mode, Windows/WebView2, resolution/DPR, and executable hash.

The current S0 UI does **not** expose raw frame intervals, IPC/SQLite timings, or memory metrics. Those values are NOT_VERIFIED; no instrumentation may be invented in documentation. Any additional product instrumentation or harness needs a separately approved scoped change.

The observed test host has 6 physical cores, 31.61 GB RAM, and a discrete RTX 4060 Ti. Product spec §15.1 proposes a different reference: 4 physical cores, 16 GB RAM, integrated WebGL GPU, SSD, 1920×1080. `windows-latest` is not evidence for that controlled device. No 100-active-effects/4096×4096-map workload, §15.1 budget, or AT-34 conclusion is established. The final Vite 636.11 kB chunk warning is only a build-size observation.

## 5. Future test method and evidence discipline

Later gameplay work must use scripted dice, deterministic IDs/time, and golden scenarios containing initial state, commands, decisions/rolls, expected events, and final hash. Add formula/guard units, property ranges, idempotency, path legality, replay, save pending decision, undo/redo with unchanged rolls, corrupt import/path traversal, disk-full and migration tests. UI work needs preview-purity, keyboard, RU/EN, accessibility, offline, and separate native-WebView coverage. A coverage target (≥85% lines in core/rules) never replaces mandatory branches and acceptance scenarios.

For every check record exact command, exit code, environment, timestamp, log/fixture, candidate revision/diff, and requirement/AT IDs. Generated/native artifacts under `target/s0-evidence/` are ignored local evidence, not checked-in acceptance proof. Full expected ATs remain in `docs/acceptance-matrix.md`; live task results belong in orchestrator-owned task verification reports after actual QA.
