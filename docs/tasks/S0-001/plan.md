# S0-001 — Plan

Status: APPROVED
Date: 2026-11-26
Task: Compatibility spike and toolchain bootstrap

Final scope/design approval was given by the operator on 2026-11-26. `/implement S0-001` authorizes only this approved plan, including the explicitly named bootstrap dependencies and write scope below. Any fallback generator, additional dependency, live CI workflow, stack change, or broader scope requires a revised plan. Automatic transition to S1-001 is prohibited.

## Operator pre-approvals and diagnostic status — 2026-11-26

The operator has preliminarily agreed to the architecture and explicitly approved:

- the named bootstrap dependency set, including `ts-rs` and `schemars`, conditional on compatible stable versions;
- manual native smoke evidence when compatible automation is unavailable or disproportionate;
- CI documentation only, with no GitHub Actions workflow in S0;
- keeping additional performance measurements subordinate to mandatory compatibility checks;
- the explicit exclusion of `opencode.jsonc` and `.opencode/dcp.jsonc` from S0 implementation scope and any future S0 commit/staging;
- the rule that S0 evidence does not pass AT-33 or AT-34 and does not implement a production game engine.

The resumed read-only diagnosis and subsequent operator-provided system preparation are recorded below with separated evidence sources. Direct commands now confirm the required Rust/Node/pnpm tools and observed MSVC/SDK locations. No known environment-inventory blocker remains. This is not evidence of a successful build, dependency compatibility or native WebGL execution.

### Final approval amendments

1. Long-running Tauri processes must use non-blocking/background execution, explicit deadlines/timeouts, controlled termination of only the started process tree, and persistent logs under `target/s0-evidence/logs/` or the approved temporary evidence directory. Do not leave orphaned Tauri/WebView processes.
2. OpenCode control may be remote by phone/ZeroTier. If native smoke needs manual window interaction, pause at Q3 and give the operator exact launch, interaction, evidence, close and log-collection instructions. Never substitute browser evidence.
3. Developer/QA write permissions were checked before delegation. Developer paths are allowed or `ask` as documented. QA frontend tests are restricted to `apps/desktop/src/*.test.ts`, `apps/desktop/src/*.test.tsx`, corresponding `.spec` variants, and `apps/desktop/tests/**`; nested feature-folder test writes are not assumed. Rust integration tests and S0 fixtures match QA permissions. Any further conflict requires an operator configuration decision, never a bypass.
4. Root `package.json` must record `"engines": { "node": "24.18.1" }`, matching the directly verified supported development runtime. Root `packageManager` records pnpm `11.23.0`.
5. Minimal standard local Tauri resources, including placeholder icons under `apps/desktop/src-tauri/icons/**`, are approved only when needed for a successful build. They add no dependency or functionality.
6. Use the existing architecture; no repeated full architecture pass.
7. Additional performance measurements remain after all mandatory compatibility checks and must not overcomplicate the spike.
8. Commit and push to `origin/main` are approved only after every mandatory gate passes and the independent review/audit workflow succeeds. Publication prerequisites must still be checked by the orchestrator.
9. Do not start S1-001 automatically.

## 1. Validated task, prerequisites, and baseline

- `docs/backlog.json:6-34` contains the exact ID `S0-001`, stage `S0`, and `depends_on: []`. There are no task prerequisites and no linked gameplay acceptance IDs.
- Normative sources: `docs/spec/product-spec.md` §§1.5, 12.1–12.3, 13.3–13.6, 14.1, 15.1–15.4, 17 S0, and 18.2; requirement references ADR-001, ARCH-03, ARCH-06, STORE-01, NFR-01, and NFR-04.
- `docs/tasks/S0-001/spec.md` contains proposed task scope and four task gates. It is unchanged.
- Approved implementation baseline HEAD: `3391cdfba3703780e9f7948926accb392893a138` (recorded at `/implement S0-001`; previous diagnostic baseline `0a785f29fb8e366916f6470889ca30b2d96468f7`).
- `opencode.jsonc` and `.opencode/dcp.jsonc` remain tracked and absent from the uncommitted diff. The staged diff is empty. Current `git status --short` contains only this task's `plan.md` and `progress.md`.
- Previously observed untracked `.idea` files no longer appear in Git status. No untracked or unrelated modified file is currently reported; scope exclusions still apply if such files reappear.
- Baseline-impact check only: the current `opencode.jsonc` change is a development-plugin deny policy, and `.opencode/dcp.jsonc` configures dynamic context pruning and protected context files. They do not change the normative product specification, proposed application/workspace boundaries, bootstrap dependencies, implementation write scope, verification commands, or S0 gates. No architectural reanalysis or plan redesign is required; both configuration files remain outside S0 implementation scope and must be excluded from every future S0 commit/staging operation.
- Remote publication was not independently checked. Final publication prerequisites must still be re-evaluated after task verification under `docs/workflow.md`.
- Explore found only agent/documentation infrastructure and placeholder boundary READMEs. There is no `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, root/application `package.json`, `pnpm-workspace.yaml`, `pnpm-lock.yaml`, product Rust/TypeScript source, application test suite, or CI workflow.
- `scripts/check-bootstrap.mjs` validates static starter-kit invariants only; it is not an application build or test gate.
- Actual direct and OPERATOR_PROVIDED diagnostic results are recorded below with explicit evidence sources. No runtime or toolchain result is inferred from the environment label.
- Rules-researcher is not relevant: S0-001 contains no new or disputed D&D mechanics.

## Environment diagnostics — actual results

Diagnostics were read-only. The orchestrator performed no installation, ExecutionPolicy change, system configuration change or implementation command; system preparation was performed separately by the operator.

| Component | Observed result and evidence source | Planning consequence |
|---|---|---|
| Windows | **OPERATOR_PROVIDED:** Windows 11 Pro, `10.0.26300`, build `26300`, 64-bit, from `Get-CimInstance Win32_OperatingSystem`. | Primary OS/architecture inventory is satisfied by operator evidence; native application execution remains unverified. |
| CPU / RAM | **OPERATOR_PROVIDED:** AMD Ryzen 5 7500F, 6 physical / 12 logical cores; 31.61 GB RAM. | Record environment; this differs from the proposed §15.1 reference and is not performance acceptance. |
| GPU/driver | **OPERATOR_PROVIDED:** NVIDIA GeForce RTX 4060 Ti, driver `32.0.16.1088`, status `OK`. | Discrete GPU is not the §15.1 integrated-GPU reference. Hardware WebGL still requires native smoke. |
| Rust | **DIRECT_COMMAND:** `rustc 1.100.0 (0ef1bc386 2026-11-09)`, host `x86_64-pc-windows-msvc`, LLVM `23.1.5`; matches OPERATOR_PROVIDED. | Stable MSVC compiler is available; no crate has been compiled. |
| Cargo / rustup | **DIRECT_COMMAND:** Cargo `1.100.0 (3acc79c0c 2026-11-05)`; rustup `1.29.3`; active/default `stable-x86_64-pc-windows-msvc`, target `x86_64-pc-windows-msvc`; matches OPERATOR_PROVIDED. | Toolchain inventory is satisfied; dependency resolution/build remains NOT_VERIFIED. |
| Clippy / rustfmt | **DIRECT_COMMAND:** `clippy 0.1.100`; `rustfmt 1.11.0-stable`, both `0ef1bc3860 2026-11-09`; matches OPERATOR_PROVIDED. | Tools exist; no lint/format check has run. |
| Node.js | **DIRECT_COMMAND:** `v24.18.1`; matches earlier direct observation. | Present; exact Vite/Tauri compatibility still needs verification before pinning. |
| pnpm / npm | **DIRECT_COMMAND:** `pnpm.cmd --version` → `11.23.0`; `npm.cmd --version` → `11.16.0`; matches OPERATOR_PROVIDED. | Use `.cmd` on Windows without changing ExecutionPolicy. No install/build has run. |
| OpenCode CLI | **DIRECT_COMMAND:** `opencode.cmd --version` → `opencode v2.2.5`; matches OPERATOR_PROVIDED. | Environment inventory only. |
| WebView2 Runtime | **DIRECT_COMMAND (prior read-only check):** found `…\EdgeWebView\Application\158.0.4370.33\msedgewebview2.exe`; path-derived version `158.0.4370.33`. | Runtime executable is present; native WebView compatibility still requires smoke. |
| MSVC Build Tools | **DIRECT_COMMAND:** `vswhere.exe` found in the standard Installer directory; `cl.exe` found for x64/x86 under MSVC `14.44.35207`. **OPERATOR_PROVIDED:** `vswhere -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64` returned `C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools`. | Required C++ workload and compiler locations are observed; no compiler/linker invocation or native build has run. |
| Windows SDK | **DIRECT_COMMAND:** found `C:\Program Files (x86)\Windows Kits\10\Include\10.0.26100.0\um\winver.h`; **OPERATOR_PROVIDED** directory listing also shows `10.0.26100.0`. | SDK inventory is satisfied; actual compile/link compatibility remains NOT_VERIFIED. |
| Git / GitHub CLI | **DIRECT_COMMAND:** Git `2.46.0.windows.1`; GitHub CLI `2.105.0 (2026-11-17)`. | Available; not build evidence. |
| General build readiness | Required tool inventory is available from direct and OPERATOR_PROVIDED evidence. | No known environment-inventory blocker after final approval. Actual build, dependency, IPC, SQLite and WebGL gates remain NOT_VERIFIED. |

Evidence labels are intentional: **DIRECT_COMMAND** means the orchestrator executed the read-only command; **OPERATOR_PROVIDED** means the operator supplied the quoted manual command output in the task conversation and it was not independently rerun by the orchestrator. The direct Rust/Node/pnpm/npm/OpenCode results match the supplied manual output.

No additional permission is currently required for basic tool inventory. Earlier `.ps1` ExecutionPolicy failures are resolved operationally by using the existing `.cmd` shims; ExecutionPolicy was not changed. Earlier missing-tool observations are superseded by the operator's system preparation and the direct checks above.

## 2. Proposed scope and explicit non-goals

### In scope

1. Inventory actual stable toolchain and native Windows environment; create minimal Cargo/pnpm workspaces and versioned lockfiles.
2. Build a headless application/service boundary and a separate SQLite adapter, without Tauri/DOM/WebView dependencies in headless crates.
3. Define versioned spike-only Rust DTOs; generate TypeScript and JSON Schema from those Rust types; check fixtures and generation drift.
4. Exercise the same application service headlessly and through a thin Tauri IPC adapter, including structured success and error responses.
5. Prove a SQLite WAL + `synchronous=FULL` transaction, close/reopen, rollback, and no success ACK on validation/statement/commit failure.
6. Render a geometric Pixi map/token placeholder scene using explicit WebGL in the native Windows 11 WebView; record renderer and texture-limit evidence.
7. Configure and review least-privilege Tauri capabilities/CSP, bounded IPC input, safe errors, and keyboard/text-accessible RU/EN spike controls.
8. Record reproducible local commands, native smoke evidence, limited baseline measurements, ADR-001 evidence, and a CI proposal.

### Non-goals

- No combat/domain rules, dice, turns, pathfinding, content catalog, autonomous controller, AI, networking, or executable plugins.
- No production command envelope/event journal, replay, snapshots, undo/redo, pending decisions, backup, import, or destructive/production migration.
- No claim of AT-30, AT-31, AT-33, AT-34, or any other gameplay/release AT. All remain NOT_VERIFIED in the immutable baseline.
- No production save format: the spike DB and `s0_` tables are explicitly disposable compatibility fixtures.
- No WebGPU/Canvas/browser fallback for the required native WebGL gate. Browser tests may only provide supplemental evidence.
- No macOS/Linux support claim, installer/signing/notarization, SBOM/release audit, or actual `.github/workflows/*` in S0.
- No changes to original specification, acceptance matrix, backlog, AGENTS, agent configuration, `scripts/check-bootstrap.mjs`, unrelated placeholder crates, or the excluded OpenCode files.

## 3. Atomic obligations and evidence map

| ID | Source / requirement | S0 obligation and required evidence |
|---|---|---|
| S0-O01 | §§1.5, 12.1, 18.2; ADR-001 | Record actual stable Rust, Node, pnpm, Tauri, WebView2, OS/target and resolved dependency versions; retain Cargo/pnpm lockfiles. No secondary OS claim. |
| S0-O02 | §§12.2–12.3 | Minimal modular-monolith workspace; application and persistence crates build/test without Tauri, DOM, or WebView. |
| S0-O03 | §13.3; ARCH-03 | One spike service is callable headlessly and via Tauri. This proves adapter replacement only, not full headless combat acceptance. |
| S0-O04 | §§13.3, 13.5–13.6; ARCH-03/06 | Versioned Rust-owned DTOs, generated TS/JSON Schema, deterministic drift check, v1 fixtures, native roundtrip, malformed/version rejection, structured errors. |
| S0-O05 | §§13.6, 14.1; ARCH-06, STORE-01 | Successful SQLite commit precedes `committed: true`; validation/statement/commit failures return errors and never false success. |
| S0-O06 | §14.1; STORE-01 | Bundled rusqlite, local spike DB, foreign keys, verified WAL/FULL per connection, schema v1, save/close/reopen, statement rollback and genuine commit-failure tests. |
| S0-O07 | §§15.1, 17 S0, 18.2; NFR-01 | Native Windows 11 Pixi WebGL map proof; record WebGL version/vendor/renderer where available, texture limit, DPR, resize and lifecycle results. |
| S0-O08 | §§13.6, 15.2; ARCH-06 | Narrow local-window capabilities and validated CSP; no remote navigation, arbitrary shell, direct SQL, broad filesystem access, or unnecessary Tauri plugins. Negative security checks. |
| S0-O09 | §15.3 | Spike controls have keyboard operation, textual status, RU/EN keys, and recorded DPR/resize behavior. Full product accessibility remains later work. |
| S0-O10 | §§15.1, 17 S0; NFR-01 | Repeatable release-mode native baseline method for frame, IPC, SQLite commit/reopen and memory measurements. Explicitly not AT-34 or full §15.1 budget acceptance. |
| S0-O11 | §15.4; NFR-04 | Executed local headless/frontend/build/contract/SQLite checks; native smoke separate; build instructions and proposed CI matrix. |
| S0-O12 | §§17 S0, 18.2; ADR-001 | ADR-001 records generator comparison/choice, exact resolved versions, native/storage/GPU/security evidence and limitations. It remains PROPOSED until operator acceptance. |

## 4. Proposed architecture and exact write scope

All product paths below are proposed new implementation paths, except existing documentation/report paths. No symbol listed here is claimed to exist now.

### Root workspace

- `Cargo.toml`
- `Cargo.lock`
- `rust-toolchain.toml`
- `package.json`
- `pnpm-workspace.yaml`
- `pnpm-lock.yaml`

Only three Cargo packages are planned: `encounter-forge-application`, `encounter-forge-persistence-sqlite`, and desktop package `encounter-forge-desktop`. Do not create implementations/manifests for domain, spatial, rules, combat-engine, content, or test-support placeholders.

### Headless application crate

- `crates/application/Cargo.toml`
- `crates/application/src/lib.rs`
- `crates/application/src/s0/mod.rs`
- `crates/application/src/s0/contract.rs` — spike DTOs, independent contract version, validation, safe errors.
- `crates/application/src/s0/service.rs` — deterministic orchestration and repository port; no SQLite/Tauri/OS RNG/wall clock.
- `crates/application/src/bin/export-s0-contracts.rs` — write and `--check` generation modes.
- `crates/application/tests/s0_contract_compat.rs`

The request contains a contract version, bounded request ID and a tagged payload exercising Unicode and JSON-safe integers. Response matches version/request ID, echoes the payload and reports committed success only after storage commit. Errors contain stable safe codes/messages, not SQL text or internal paths. Avoid ambiguous 64-bit JavaScript numbers.

### SQLite adapter

- `crates/persistence-sqlite/Cargo.toml`
- `crates/persistence-sqlite/src/lib.rs`
- `crates/persistence-sqlite/src/s0.rs`
- `crates/persistence-sqlite/tests/s0_sqlite.rs`

The adapter implements the application-owned spike port and depends on application, not vice versa. The desktop composition root constructs both. Only disposable `s0_` schema v1 objects are allowed. No SQL text or arbitrary DB path crosses IPC.

### Desktop and generated contracts

- `apps/desktop/package.json`
- `apps/desktop/index.html`
- `apps/desktop/vite.config.ts`
- `apps/desktop/tsconfig.json`
- `apps/desktop/eslint.config.js`
- `apps/desktop/src/main.tsx`
- `apps/desktop/src/App.tsx`
- `apps/desktop/src/styles.css`
- `apps/desktop/src/s0/ipc.ts` — thin invoke adapter consuming generated DTOs; no duplicate DTO definitions.
- `apps/desktop/src/s0/smoke.ts` — native smoke/measurement orchestration.
- `apps/desktop/src/renderer/spikeMap.ts` — explicit Pixi WebGL lifecycle and geometric sample scene.
- `apps/desktop/src/generated/s0/**` — generated only, never hand-authored.
- `apps/desktop/src-tauri/Cargo.toml`
- `apps/desktop/src-tauri/build.rs`
- `apps/desktop/src-tauri/tauri.conf.json`
- `apps/desktop/src-tauri/capabilities/s0.json`
- `apps/desktop/src-tauri/src/main.rs`
- `apps/desktop/src-tauri/src/s0_ipc.rs`
- `apps/desktop/src-tauri/icons/**` — only minimal standard build-required placeholder resources explicitly approved by the operator.
- `apps/desktop/src/*.test.ts`, `apps/desktop/src/*.test.tsx`, corresponding `.spec` variants, and `apps/desktop/tests/**` for QA-owned frontend tests, matching actual QA permissions.
- `packages/contracts/s0/v1/*.schema.json`
- `packages/contracts/s0/v1/fixtures/*.json`
- `packages/contracts/s0/v1/manifest.json`

Blocking SQLite work must run off the GUI event loop using the verified facility of the pinned Tauri runtime; do not add a direct async runtime dependency without a revised plan.

### Documentation and reports

- `docs/adr/ADR-001-stack.md`
- `docs/development.md` — actual setup/build/run/native evidence instructions.
- `docs/ci-plan.md` — proposed CI only.
- `docs/testing.md` — replace planned/actual command statements with factual S0 evidence.
- `docs/project-map.md`, `docs/architecture.md`, `README.md` — factual post-bootstrap navigation only.
- `docs/open-decisions.md` — record evidence-backed D-01/D-02/D-03/D-04 outcomes; D-08 remains open unless separately decided.
- `docs/tasks/S0-001/plan.md`, `progress.md`, `verification.md`.

No changes under `scripts/` or `.github/` are authorized by this plan.

## 5. Generator decision gate

Use **ts-rs-first**, with `schemars` for JSON Schema and a deliberately thin handwritten invoke adapter. Generated DTOs/schemas are the contract; command names and transport glue remain adapter code and must be covered by native/drift tests.

Before acceptance of this choice:

1. Resolve a stable release compatible with the selected stable Rust/Tauri 2 stack; no Git, nightly, alpha, beta, RC, or unreleased patch dependency.
2. Prove Serde renaming, tagged enum generation, optional/nullable policy, safe numeric representation, structured errors and deterministic output.
3. Generate TS and JSON Schema from the same Rust source; check in v1 request/response/error fixtures and a manifest.
4. Implement `--check` as a non-mutating byte-for-byte drift gate.
5. Deserialize all v1 fixtures in Rust; reject unsupported versions before storage; define the unknown-field compatibility policy in tests.
6. Pass frontend typechecking and the real native WebView success/error roundtrip.
7. Record resolved version, license and adapter limitation in ADR-001.

If this gate fails, stop generator work and propose a revised plan. Specta/tauri-specta is not an automatic fallback and is not approved by this plan.

## 6. Required SQLite and native proofs

### SQLite

Every connection must enable and verify `foreign_keys=ON`, request and verify `journal_mode=WAL`, and set and verify `synchronous=FULL`; use a bounded busy timeout and one serialized writer. Record `sqlite_version()` from the bundled library. Reapply per-connection settings after reopen and reject unknown newer schema versions.

Tests must prove:

1. Unicode/tagged payload commits, all connections close, reopen reads identical data and expected row counts, with integrity/foreign-key checks.
2. A later statement failure in a multi-write transaction rolls back every header/child row; close/reopen confirms absence.
3. A genuine commit-time failure, preferably via a deferred foreign-key fixture through the same finalization path, returns an application/IPC-facing error, emits no success ACK and leaves no committed rows after reopen.
4. Invalid input/unsupported contract version creates no rows.
5. Failure to obtain WAL is an error, never silent fallback.

This is not power-loss, disk-full, crash-after-ACK, backup, replay or AT-33 evidence. Network-filesystem durability is not claimed.

### Native WebView and Pixi

The native application must explicitly select WebGL and make fallback initialization fail visibly. Draw only geometric grid/token placeholders; exercise pan, zoom, resize, DPR, unmount/remount and renderer destruction. Assert an actual WebGL/WebGL2 context and record available version/vendor/renderer, `MAX_TEXTURE_SIZE`, DPR, window size, WebView2 and GPU/driver details.

Required evidence: native launch/build command, Windows 11 environment record, machine-readable smoke result, native screenshot and save/close/relaunch result. Browser/Playwright evidence cannot substitute. If WebGL or the native target is unavailable, the corresponding gate is NOT_VERIFIED and final task status is BLOCKED.

### Security and UX

Use one local `main` window capability with no remote entries. Grant only permissions demonstrated as necessary for the pinned Tauri version; do not add broad defaults merely to silence errors. Start from a self-only CSP with `object-src 'none'`, no remote origins and no `unsafe-eval`; validate the final directives against actual Tauri IPC/Pixi needs. Development HMR exceptions must not appear in production configuration.

Negative checks cover undeclared commands, unsupported version, malformed/oversized input, attempted remote navigation/fetch, and absence of direct SQL/shell APIs. Diagnostics exclude payload contents, secrets, SQL statements and internal paths. Spike controls expose textual RU/EN status and keyboard operation.

## 7. Named bootstrap dependencies proposed for approval

Exact stable versions are selected only after inventory/compatibility checks, then fixed in `rust-toolchain.toml`, the root `packageManager` field, manifests and lockfiles.

### Rust

- `serde` with derive support
- `serde_json`
- `ts-rs`
- `schemars`
- `rusqlite` with `bundled`
- `tauri`
- `tauri-build`
- `tempfile` (test-only)

### Frontend runtime

- `react`
- `react-dom`
- `pixi.js`
- `@tauri-apps/api`

### Frontend development/build

- `@tauri-apps/cli`
- `typescript`
- `vite`
- `@vitejs/plugin-react`
- `vitest`
- `eslint`
- `typescript-eslint`
- `eslint-plugin-react-hooks`
- `globals`
- `@types/react`
- `@types/react-dom`
- `@types/node` (major version 24; test/build typing only; explicitly approved by the operator on 2026-11-29)

Not approved: Specta/tauri-specta, tauri-driver, Playwright, Zustand, Radix, Tailwind, Zod, Testing Library, proptest, insta, direct Tokio, UUID/time libraries, or any Tauri plugin. Rust, Node, pnpm, MSVC Build Tools/Windows SDK and WebView2 are prerequisites to inventory, not permission for silent installation.

## 8. Ordered execution after approval

One writer at a time; the orchestrator inspects each child report and actual diff. Before delegation, actual Developer/QA permissions were compared with this scope; no configuration conflict remains under the restricted QA test paths above.

Every long-running Tauri dev/application process must be launched non-blockingly with its PID/process handle, deadline and log path recorded. Use controlled termination for that specific process/tree after evidence collection or timeout; do not use broad process kills. Builds/tests use explicit timeouts and captured logs. Logs go to `target/s0-evidence/logs/` or `C:\Users\user\AppData\Local\Temp\opencode\S0-001\logs\` and are not committed.

**Prerequisite P0 — environment inventory satisfied:** direct commands confirm stable Rust/Cargo/rustup, clippy/rustfmt, Node, `pnpm.cmd`, MSVC `14.44.35207` locations and Windows SDK `10.0.26100.0`; OPERATOR_PROVIDED evidence records Windows 11 x64, CPU/RAM/GPU and the required MSVC workload. Before each relevant implementation/QA slice, rerun the documented version checks against the actual candidate environment. No system installation is authorized or needed by the current inventory. This does not waive any build/native gate.

1. **Developer D1 — workspace/contracts:** root manifests/toolchain, application crate, generated TS/JSON Schema/fixtures. Return stable tool inventory, lockfiles, contract tests and drift-gate evidence. Stop on generator-gate failure.
2. **Developer D2 — SQLite:** persistence crate and only necessary application port adjustments. Return WAL/FULL, reopen, rollback, commit-failure/no-false-ACK and bundled SQLite version evidence.
3. **Developer D3 — desktop:** React/Pixi/Tauri shell, generated-type IPC path, native smoke UI, capabilities/CSP. No browser substitution.
4. **Developer D4 — documentation:** only listed documentation paths; record actual commands/results and unresolved limitations. ADR remains PROPOSED pending operator acceptance.
5. **QA Q1 — headless/contracts/storage:** only listed Rust integration tests and contract fixtures; inline Rust changes go back to developer serially. Execute all applicable checks with exact exit codes.
6. **QA Q2 — frontend:** only `apps/desktop/src/*.test.ts(x)`/`.spec.ts(x)` and `apps/desktop/tests/**`; execute lint/typecheck/test/build and generated-code consumption checks.
7. **QA Q3 — native Windows 11:** runtime evidence only under `target/s0-evidence/` or `C:\Users\user\AppData\Local\Temp\opencode\S0-001\`; execute native IPC success/error, save/relaunch, WebGL/limits and security checks. Run Tauri processes non-blockingly with logs/deadlines/controlled termination. If manual window work is needed in the remote phone/ZeroTier context, stop here and provide exact operator instructions; do not mark G2 or publish. Browser automation is not a substitute. Only after mandatory gates may lightweight baseline measurements run.
8. **Freeze and independently review:** reviewer and spec-auditor inspect actual files/evidence in parallel. Fixes invalidate affected evidence; maximum three repair cycles. Only the orchestrator may issue final VERIFIED status and follow publication protocol.

## 9. Exact verification gates and commands

No command in this section was executed during analysis. Execution-dependent gates remain NOT_VERIFIED until actual logs and exit codes are recorded in `docs/tasks/S0-001/verification.md`.

### Gate G1 — toolchain, lockfiles, headless and frontend builds

PASS requires actual stable-version inventory, both lockfiles, successful frozen install, headless Rust tests/clippy/fmt, contract drift/fixtures, frontend lint/typecheck/test/build, and full workspace/Tauri build. Missing tools or unexecuted commands are NOT_VERIFIED, not PASS.

Local Windows commands intentionally use the observed `pnpm.cmd` shim because the `.ps1` shim was blocked by ExecutionPolicy. Its version and permission must be confirmed before use; this does not authorize changing ExecutionPolicy. CI documentation must use the appropriate pinned invocation for its runner.

Inventory:

```powershell
git status --short
git rev-parse HEAD
rustc --version --verbose
cargo --version
rustup show active-toolchain
node --version
pnpm.cmd --version
Get-CimInstance Win32_OperatingSystem | Select-Object Caption,Version,BuildNumber,OSArchitecture
Get-CimInstance Win32_VideoController | Select-Object Name,DriverVersion
```

Record WebView2 Runtime and native Rust target in `docs/development.md`; verify selected Vite/Tauri engine requirements rather than assuming the starter script's Node requirement is sufficient.

Checks, after the initial approved dependency resolution creates lockfiles:

```powershell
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

Every referenced package script must really exist and execute; nonexistent scripts must not be skipped with success flags.

### Gate G2 — native Windows 11 IPC and map/GPU smoke

PASS requires an actual Windows 11 x64 native run using the generated DTO path, structured success and error roundtrips, real WebGL map proof, renderer/limits/environment records, native screenshot and measured smoke output. Browser-only evidence is FAIL as a substitute; unavailable target/tools means NOT_VERIFIED and final BLOCKED.

Development/native smoke launcher:

```powershell
pnpm.cmd --filter @encounter-forge/desktop exec tauri dev
```

Run the documented native smoke controls and save/close/relaunch check. Launch long-running Tauri processes in the background with explicit log paths, deadlines and controlled cleanup. If remote operation prevents the required manual window interaction, stop at this gate and issue exact operator instructions; G2 remains NOT_VERIFIED and no publication is allowed. Performance uses the executable produced by `tauri build --no-bundle` only after mandatory checks; record its exact path and launch command in `docs/development.md` once built. If an automated native harness is later proposed, its dependency and exact command require a revised plan.

### Gate G3 — SQLite transaction/reopen/failure

PASS requires the G1 SQLite commands plus executed test output proving verified WAL/FULL/foreign keys, committed close/reopen, later-statement rollback, genuine commit failure with no success ACK, invalid-input no-write and bundled SQLite version. A unit test that merely mocks a commit error is insufficient for the genuine commit-failure case.

### Gate G4 — ADR, security, baseline plan and CI/check documentation

PASS requires ADR-001 to contain actual generator/version/IPC/SQLite/GPU evidence and limitations; security/capability review and negative checks; reproducible local commands; native baseline results or explicitly NOT_VERIFIED environmental gaps; and `docs/ci-plan.md`.

The baseline uses a release native build and actual hardware/environment inventory, but only after mandatory compatibility checks G1–G3. Use lightweight measurements already available from the native smoke: a 100×100 geometric grid and 100 token placeholders, a short scripted pan/zoom sequence, raw frame intervals, separate generated-IPC and FULL-commit timing, close/reopen/read timing, and available main/WebView memory metrics. Do not add a benchmark harness, dependency, lengthy repetition campaign or full §15.1 workload in S0. Additional measurements are optional and must not complicate or delay the required IPC, SQLite, WebGL, build and security checks. G4 requires a documented repeatable measurement plan and truthful recording of any collected baseline or gaps; optional measurements are not release acceptance. This cannot mark AT-34 PASS.

The CI proposal must separate headless Rust, frozen frontend checks, contract drift/fixtures, SQLite integration/failure, Tauri native build, native Windows 11 WebView smoke and controlled-device GPU/performance jobs. `windows-latest` must not be assumed to prove Windows 11 integrated-GPU compatibility. Signing/SBOM/release jobs remain future proposals.

### Final task verdict

VERIFIED requires all four S0 gates PASS on the frozen candidate, no unresolved critical/high findings, and independent reviewer/spec-auditor evidence. Partial headless/frontend progress without the native gate is not VERIFIED. No gameplay AT or release verdict is inferred.

## 10. Evidence and measurement reporting

For every executed command record command text, exit code, date/time, environment, candidate HEAD/diff and log/artifact path in task `verification.md`. Keep generated/native artifacts out of Git unless they are the explicitly listed checked-in contracts. Record failed commands and missing tools verbatim. Do not convert missing evidence into PASS or rewrite expected criteria.

Baseline performance results are compatibility observations only. Record CPU physical cores, RAM, GPU/driver, storage type, power mode, Windows/WebView2 builds, resolution/DPR and dependency versions. Do not claim the §15.1 budgets are met without the full later acceptance workload.

## 11. Unresolved questions and approval interpretation

The environment inventory is sufficient to propose implementation after final approval. No known system-tool or planning blocker remains from the observed prerequisites. The following are verification gates, not claimed successes:

1. Resolve and pin exact stable dependency versions; prove `ts-rs`/`schemars` compatibility. No nightly/Git/prerelease fallback or silent Specta switch.
2. Execute real headless/frontend/Tauri builds and tests. Installed compilers and SDKs do not prove that the workspace builds or links.
3. Execute native Windows 11 IPC success/error and explicit WebGL smoke. Windows 11, NVIDIA GPU and WebView2 inventory do not prove WebView/WebGL compatibility.
4. Use `pnpm.cmd`/`npm.cmd`/`opencode.cmd` on this Windows host without changing ExecutionPolicy.
5. Manual native smoke is pre-approved. New automated harness dependencies require a revised plan. If native execution fails, G2 and final S0 completion remain BLOCKED/NOT_VERIFIED.
6. CI documentation only is pre-approved; provider/runners/signing remain open. Additional performance work must not delay mandatory compatibility checks.
7. The observed 6-core/31.61 GB/discrete-RTX environment differs from §15.1's proposed 4-core/16 GB/integrated-GPU reference. Do not generalize spike measurements into budget acceptance.

The operator gave final scope/design approval and issued `/implement S0-001` on 2026-11-26. Implementation is authorized only within this plan and must execute every required build/native gate; environment inventory is not verification evidence. Publication requires VERIFIED plus the workflow's Git checks. S1-001 is not authorized.

## 12. Next unblocked task

`S0-001` is the only backlog task with no dependencies and is the recommended next task. All other tasks directly or transitively depend on it. S1-001 must not start until S0-001 is VERIFIED; a partial or blocked spike does not unlock downstream work.
