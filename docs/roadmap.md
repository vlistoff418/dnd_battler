# Encounter Forge — roadmap

Planning decomposition of [original product specification](spec/product-spec.md) §17. P0 = MVP, P1 = release 1.0, P2 = later; unspecified priority is P1 per §1.2. Original requirements and complete AT scenarios remain authoritative; named IDs are navigation, not a substitute for reading applicable sections including unnamed obligations.

Status vocabulary: `NOT_STARTED`, `IN_PROGRESS`, `DONE`, `BLOCKED`, `ACCEPTED_WITH_LIMITATIONS`. `DONE` means task-specific checks actually pass; do not infer full AT PASS from partial work. An explicitly accepted limitation may unblock a dependency without declaring the missing check passed. Update only the current task and affected AT status; add a short note with actual evidence or blocker. For "continue", select the first unfinished task whose dependencies are satisfied; do not implement multiple stages automatically. S7 items are epics and may be split here into smaller slices as needed.

## Current state

**S0-001 — ACCEPTED_WITH_LIMITATIONS** (operator-approved revised acceptance, 2026-11-29; published commit `f32d00b`). ADR-001 accepted. **S1-001 — DONE**; **S1-002 — DONE** (headless dice/initiative/turns, 2026-11-29). **S2-001 — DONE** (headless map/movement, 2026-11-30). **S2-002 — DONE** (headless weapon attacks and typed damage, 2026-11-30). **S2-003 — DONE** (vertical UI and basic durable combat persistence; V1–V3 stabilization quality gate passed, 2026-12-01; final V3 code review pending). **Next: S3-001**, after final review of stabilization. Attack sequences and advanced persistence/recovery remain future work; all 40 original acceptance scenarios remain NOT_VERIFIED.

S0 operator-provided evidence: workspace/headless Rust 21/21, frontend 7/7, native IPC 10/10, drift 12/12, frozen lockfile, typecheck/lint/fmt/Clippy/build and native Release succeeded. SQLite 7/7, version 3.54.1, WAL/FULL/FK and timeout 5000 ms verified on reopen, real deferred-FK COMMIT error 787 and rollback/no false ACK verified. Native Windows 11 Pro x64 build 26300, Ryzen 5 7500F, 31.61 GB RAM, RTX 4060 Ti driver 32.0.16.1088; WebView2 158.0.4370.33 path-derived inventory. WebGL 2 via ANGLE/D3D11, max texture 16384, DPR 1, 100×100/100 tokens, resize/remount and save/close/relaunch/load reported; keyboard operation reported. Release CSP `REJECTED_BY_CSP`; navigation/new-window denial tested in Dev. Final reported executable SHA-256 `3C97A16E1377EB43DE34A5DB9891C6877A9F99680E149941D36D4079A802FA17`.

Limitations accepted: incomplete formal Q3 artifacts/process records, mixed-DPI and full RU/EN focus coverage, direct Release navigation denial not verified, independent reviewer/spec-auditor reports waived, generator license evidence pending, no performance baseline, AT-33/34 or production acceptance. Known warnings: ts-rs `deny_unknown_fields` and Vite 636.11 kB main chunk (190.42 kB gzip). Detailed evidence remains in Git `f32d00b` under `docs/tasks/S0-001/verification.md`; no unrestricted VERIFIED claim.

## Tasks

### S0-001 — Compatibility spike and toolchain bootstrap

**ACCEPTED_WITH_LIMITATIONS** · Depends on: none

Create minimal real workspace and desktop spike, generated IPC contract roundtrip, SQLite transactional save/reopen, Pixi WebGL map proof. Record exact stable versions, lockfiles, supported OS and commands. No game mechanics, full catalog, AI or production event sourcing. Set up real local check commands and proposed CI after approval.

- Spec: 12.1–12.3, 13.3–13.6, 14.1, 15.1–15.4, 17 S0, 18.2; requirements: ADR-001, ARCH-03, ARCH-06, STORE-01, NFR-01, NFR-04.
- Acceptance links: none (spike only).
- Task checks: Toolchain and lockfiles recorded; real headless build/test and frontend build execute successfully. Native Windows 11 WebView IPC roundtrip and map/GPU smoke measured on actual target; if unavailable record NOT_VERIFIED/BLOCKED, never substitute browser. SQLite transaction persists and reopens expected sample; failure path recorded. ADR-001 records generator choice and evidence; security/capabilities reviewed; baseline budget measurement plan and CI/check commands documented.

### S1-001 — Domain and versioned command contracts

**DONE** · Depends on: S0-001

Build headless domain, versioned definitions/instances, commands/events, revision and idempotency, explicit ports and continuation types. Establish architecture boundaries early.

- Spec: 5.1–5.3, 6.1, 12.3, 13.1–13.5; requirements: DATA-01, COM-01, ARCH-01, ARCH-02, ARCH-03, ARCH-04, ARCH-05.
- Acceptance links: AT-02, AT-29, AT-31.
- Task checks: Headless core compiles independently of Tauri; tests show accepted/rejected/duplicate/stale semantics; named ATs may be partial until later integration.
- Evidence (2026-11-29): new `domain`, `combat-engine` and `test-support` crates; application gateway/read ports; 25 new headless tests (5 domain + 20 application integration) covering independent instances, immutable definitions, lifecycle, rights, pending IDs, replay/hash, accepted/rejected/duplicate/stale commands and commit-before-ACK failure. Fourteen combat-v1 generated artifacts have a real exporter/drift gate. Full workspace verification passes: fmt, Clippy `--all-targets -D warnings`, 46 tests, build, S0 drift (12 files) and combat drift (14 files). See `combat_gateway.rs`, `combat_state.rs`, `combat_contract_compat.rs` and `docs/rules/`.
- Remaining after S1-002: no ordinary combat actions, map/target automation or durable SQLite combat journal; movement/target queries explicitly require ruling. AT-02/AT-29/AT-31 evidence is partial headless coverage, so their original scenarios are not marked PASS.

### S1-002 — Dice, initiative and turn machine

**DONE** · Depends on: S1-001

Implement scripted/auto/manual inputs, initiative, turn lifecycle, resource economy, typed pending roll/decision and replay; simple headless battle.

- Spec: 6.1–6.6, 7.1–7.3, 13.3–13.4; requirements: COM-01, COM-02, COM-03, COM-05, COM-06, ROLL-01, ROLL-02, ROLL-03, ARCH-04.
- Acceptance links: AT-03, AT-06, AT-07, AT-10, AT-31.
- Task checks: Deterministic fixture reproduces same events/hash; actual tests of initiative, roll policy and reaction refresh.
- Evidence (2026-11-29): typed `RollRequest`/`RollSubmission`/`RecordedRoll`, injected `DiceProvider`, scripted test provider, `RollPolicy` with per-kind/per-participant modes and request override; individual/grouped initiative, explicit tie order, surprise, round/turn transitions, reaction and StartOfTurn resource refresh; multi-event persisted turn batches and replay. Four focused `combat_turns.rs` tests plus the existing suite pass; combat-v1 exporter now checks 16 artifacts. Final verification: fmt, Clippy `--all-targets -D warnings`, 52 workspace tests, build, S0 drift (12 files) and combat drift (16 files). Rule records: `docs/rules/com-02-initiative.md`, `docs/rules/roll-01-02-dice.md`.
- Remaining: standard actions/attacks/spells, movement/map, reaction interruption mechanics, reroll/min-max dice effect nodes and durable SQLite journal remain later tasks. AT-03/AT-06/AT-07/AT-10/AT-31 have focused headless evidence only and are not marked PASS.

### S2-001 — Map, footprints and movement

**DONE** · Depends on: S1-002

Implement grid/calibration, A*/Dijkstra, terrain, footprint, movement legality, pure preview and conservative cover. Reaction interruption final integration S3.

- Spec: 4.1–4.6, 3.4; requirements: MAP-01, MAP-02…06, MAP-07, MAP-08, UI-01, UI-03, UI-04.
- Acceptance links: AT-01, AT-04, AT-39.
- Task checks: Geometry and movement tests; UI portions verified in S2-003; no fabricated visibility.
- Evidence (2026-11-30): new headless `spatial` crate (Chebyshev/footprint distances, step validation with wall edges and diagonal corner-cut ban, swept footprint, occupancy pass-through, budgeted Dijkstra, deterministic A*, eight-direction cone/line/sphere/cube/rectangle/cell-set areas with center-in-area, conservative integer-DDA cover ray); domain `MapDefinition` (5 ft grid, calibration, terrain/wall layers); engine commands `SetMap`/`PlaceParticipant`/`Move`/`Dash` with planner validation plus reducer revalidation, movement budget and events `MapSet`/`ParticipantPlaced`/`MovementCompleted`/`Dashed`; read ports `reachable_cells` (real Dijkstra), `preview_move` (pure, UI-04) and `estimate_cover` (Unknown + reason, never fabricated). 13 spatial geometry tests and 9 `combat_movement.rs` integration tests cover AT-01/AT-04/AT-39 headless parts, replay/hash determinism and rejection-without-mutation. Full verification: fmt, Clippy `--all-targets -D warnings`, 74 workspace tests, build, S0 drift (12 files), combat drift (18 files). Rule records: `docs/rules/map-01-map-grid.md`, `map-02-06-movement.md`, `map-07-cover.md`, `map-08-areas.md`.
- Remaining: UI portions of AT-01/AT-04/AT-39 and UI-01/03/04 rendering land in S2-003, so the original AT scenarios stay NOT_VERIFIED (partial headless evidence only). Reaction interruption of movement is S3-002; fly/swim/climb/burrow, forced movement, squeezing and the faction-relation matrix are explicit rulings/future tasks; combat TS DTOs are still unpublished.

### S2-002 — Profile, weapon attack and basic damage

**DONE** · Depends on: S1-002, S2-001

Implement P0 combat profiles, independent instances, weapon attack resolution and typed damage/basic HP. Defer advanced states/attack sequences to S3.

- Spec: 5.1–5.5, 7, 8.1, 8.4; requirements: DATA-01, DATA-02, DATA-03, ATK-01, DMG-01.
- Acceptance links: AT-02, AT-06, AT-08.
- Task checks: Headless weapon attack round with explicit rolls and typed damage; independent participant state.
- Evidence (2026-11-30): domain `AttackProfile`/`DamageComponent`/`WeaponProperty` with validation (`crates/domain/src/attack.rs`), `attacks` on `CreatureDefinition`; engine `attack` module shared by planner/reducer (derived-or-fixed bonus with finesse choice, footprint range checks with long-range disadvantage, declared advantage/disadvantage cancellation, ammunition spend, per-component typed damage with immunity/resistance/vulnerability and temp-HP-first application, 0 HP → `Dying`). Command `Attack` opens typed `weapon-attack` roll continuations; events `AttackDeclared`/`AttackHit`/`DamageApplied`/`AttackResolved` are fully revalidated by the reducer from the recorded rolls; damage computability is pre-checked at declaration so a hit cannot wedge the pending window. Read ports: real `valid_targets` for automated weapon attacks and an `Attack` action option. Seven new `combat_attacks.rs` tests cover a full hit round with replay/hash determinism (AT-30 headless part), AT-02 instance independence, AT-06 cancellation and natural 1/20 vs saves, AT-08 two-type resistance + temp HP, crit dice doubling, ammunition spend and rejection-without-mutation. Full verification: fmt, Clippy `--all-targets -D warnings`, 81 workspace tests, S0 drift (12 files), combat drift (18 files). Rule records: `docs/rules/atk-01-weapon-attacks.md`, `docs/rules/dmg-01-damage.md` (sources re-verified 2026-11-30 against the SRD 5.1-derived mirror; dndbeyond timed out).
- Remaining: attack sequences/Extra Attack/Multiattack/off-hand (ATK-02/03) are S3-001; ranged disadvantage within 5 ft of a hostile creature, conditional defenses, non-numeric AC bases and ManualTotal damage are explicit rulings (recorded in the rule records); instant death, death saves, damage at 0 HP and the knock-out choice are S3-003; concentration checks are S4-003. AT-02/AT-06/AT-08 keep NOT_VERIFIED status: only focused headless evidence exists, their complete original scenarios include UI.

### S2-003 — Vertical UI and basic persistence

**DONE** · Depends on: S2-002

Setup and combat views, tokens, initiative/actions, drag preview, roll dialogs, log; save/reopen one round via gateway. RU/EN and accessibility basic path.

- Spec: 3.1–3.4, 4.1, 13.6, 14.1, 14.3, 15.3; requirements: UI-01, UI-02, UI-03, UI-04, UI-05, UI-06, UI-07, UI-08, ARCH-06, STORE-01, STORE-03.
- Acceptance links: AT-01, AT-07, AT-30, AT-35.
- Task checks: Same headless/UI fixture events/hash; save/reopen and native smoke; no duplicate JS rules.
- Evidence (2026-11-30): ts-rs 12 publishes 170 combat TS DTOs to `apps/desktop/src/generated/combat/` (drift gate covers 193 files); application port extensions (`CombatRepository::create`, shared `validate_commit`, read-port `events`, `EncounterSummary`); built-in demo content (`application::demo`: SRD 5.1 goblin CC-BY-4.0, original CC0 hero, 12×12 demo map); canonical ui-round fixture (19 commands → revision 19, round 2, hash `4be3bdcf352a357c…`) in `packages/contracts/combat/v1/fixtures/ui-round-*.json`. `persistence-sqlite` combat store (`combat_encounters/combat_events/combat_receipts`, WAL/FULL/FK/busy-5000, guarded single-transaction commit) with 6 integration tests: pragma diagnostics, create/load roundtrip, SQLite-vs-memory gateway fact equality, drop/reopen snapshot+journal equality, idempotent receipt replay after restart, stale-revision rejection without mutation, unsupported schema version. Desktop `combat_ipc` session (SQLite store, `OsDiceProvider` rejection-sampled OS dice, `RandomEventIds` via getrandom, single `local-operator` human policy, Mutex + spawn_blocking) with 12 typed `combat_*` commands; its integration test replays the ui-round fixture and asserts snapshot/journal payload equality plus reopen and receipt replay. React/Pixi UI: encounter list with create/reopen, phase-driven setup/combat views (add participants, demo map, click/keyboard placement, auto initiative, start), tokens with HP bars, legal-actions panel, reachable-cell highlight, drag/keyboard path drawing with pure `preview_move` cost preview, attack target selection, roll/decision modal dialogs (auto dice or recorded manual faces), localized combat log from the committed journal only, RU/EN dictionary, visible focus, keyboard cursor with Enter/Escape, aria-live status, no network/plugins/dialog plugins. Vitest rebuilds the 19 ui-round envelopes field-for-field from the UI command builder and checks their IPC JSON round trip (7 tests with the security config suite). The S0 spike UI was replaced (S0 evidence stays recorded in S0 entries; `s0_*` IPC commands remain registered). Full verification: fmt, Clippy `--all-targets -D warnings`, 99 workspace tests, S0 drift (12 files), combat drift (193 files), pnpm lint/typecheck/test/build.
- Remaining: AT-01/AT-07/AT-30/AT-35 stay NOT_VERIFIED — their complete original scenarios include interactive UI paths (map import/calibration/zoom independence, ManualTotal clarification prompt, full headless-vs-UI fixture equality, offline/keyboard/200% zoom audit) that this slice covers only partially (ui-round headless/UI snapshot+events equality for AT-30; keyboard/aria-live/local-only base for AT-35). Native Tauri WebView smoke (real GPU + window) NOT_VERIFIED: only the native Rust session stack (SQLite, OS dice, IPC composition) was executed; WebView rendering was not. Drag preview is path-append based (no pathfinding in TS by design); no decision dialogs beyond choices/decline; `estimate_cover` IPC is wired but has no UI surface yet.

- Follow-up defect audit: initiative readiness now derives from recorded rolls; command dispatch is exclusive and recovers acknowledged/unknown writes; tied initiative has an ordering dialog; manual dice, movement previews/drop, pending stack, and stale queries are guarded. SQLite uses selective reads, incremental events, verified journal boundaries and receipt checks; duplicate in-memory create no longer mutates an existing encounter. Added frontend and Rust regression tests. Strict standalone TypeScript compilation and 14 frontend regression cases using Node test runner with mocked transport passed; full frontend dependency-based checks, Rust checks, native WebView and original AT scenarios remain NOT_VERIFIED in the audit environment. Historical evidence above is unchanged.

- Second stabilization follow-up: center-based pointer routes and eight-direction keyboard input; automatic roll dialog suppression; read-only attack preview with pre-commit cancellation; optional multi-dice demonstration encounter; centralized ts-rs warning configuration and lazy combat view. Standalone TypeScript regression tests: 26 passed. Operator verification (2026-12-01, before V3): Clippy, workspace build and 95 Rust tests passed; S0/combat drift passed (12/193 files); pnpm lint/typecheck/test/build passed (33 frontend tests); ts-rs and Vite chunk warnings absent, largest JS chunk 473.07 kB. Targeted manual native V2 acceptance: 33/35, with corner-cutting and ammunition not manually checked (covered by passing headless tests); fmt check passed after subsequent formatting. This is not a full native acceptance of the original AT scenarios.

- Third stabilization follow-up (REV-001/002/003/006): classify definitive pre-commit failures separately from ambiguous writes; retain the exact recovery envelope and confirmed attack submission across encounter views in the same application session; resume only the matching authoritative pending roll; preserve idempotent retry for a lost roll acknowledgement. Legal-action reads expose loading/errors, ignore superseded results, allow explicit retry, and refresh once on a revision conflict. RU/EN diagnostics and safe exit are included. Standalone strict TypeScript compilation and 41 regression cases (including 15 additional V3 cases) passed with Node test runner and mocked transport. No Rust, generated DTO, persistence schema, dependency, or game-rule changes in V3.
- Final V1–V3 operator verification (2026-12-01): automated quality gate PASS (18/18 commands, 0 failed, 0 skipped; elapsed 2m 11s). Frozen pnpm install and locked Cargo fetch, rustfmt, workspace/all-targets check, Clippy `--all-targets --locked -- -D warnings`, workspace tests (95/95) and all-features tests (95/95, repeat suite), debug and release builds passed. S0 and combat contract drift passed (12 and 193 files, respectively). Frontend lint, typecheck, Vitest (48/48 across four files, including 36 combat regression tests and 5 map input tests) and Vite production build passed. Tauri release build produced `target/release/encounter-forge-desktop.exe`; installer generation and execution of this release binary are not verified by the build log. Largest JS chunk: 476.19 kB (139.56 kB gzip); no ts-rs or Vite chunk warnings reported. Initial and final Git diff checks passed with CRLF-to-LF normalization warnings in `combat-regressions.test.ts` and `commandDispatcher.ts`.
- Acceptance disposition: manual V3 acceptance is accepted by the operator without requiring a new execution record; native IPC failure-path testing remains NOT_VERIFIED as separately executed evidence. Final static review of the applied V3 remains pending. Automated quality gate PASS is not a full original AT PASS or unconditional code-review approval. Historical V1/V2 evidence is retained.
- Remaining review items: REV-004 (semantic integrity of stored projections beyond journal/receipt checks; a trusted initial-state design and full replay verification are deferred to persistence work); REV-005 (mounted React/Pixi/modal and native IPC failure-path integration coverage; no new test framework in this patch). Retaining unacknowledged client commands and confirmed faces across a full process restart remains deferred; the V3 recovery cache is session-only. Resource display (FEATURE-004) remains backlog; camera persistence remains deferred. Original AT-01/AT-07/AT-30/AT-35 statuses are unchanged.

### S3-001 — Attack sequences and action economy

**NOT_STARTED** · Depends on: S2-003

P0 action grants, standard actions, Extra Attack, Multiattack, two-weapon, assisted grapple/shove and movement between attacks; full P1 grapple deferred.

- Spec: 6.3–6.5, 8.1–8.3, 11.1; requirements: COM-03, COM-04, COM-05, ATK-01, ATK-02, ATK-03, MON-01.
- Acceptance links: AT-04, AT-09, AT-11.
- Task checks: Tests of distinct action grants and legal sequence steps; no Multiattack on OA.

### S3-002 — Reactions and interruptible resolution

**NOT_STARTED** · Depends on: S3-001

Typed reaction windows, OA movement interruption, actor vs active turn, guard/revalidate and safe stack; persistence full recovery later S5.

- Spec: 4.4, 6.6, 7.3, 13.4; requirements: COM-06, ROLL-03, ARCH-04, MAP-02…06.
- Acceptance links: AT-05, AT-10, AT-27.
- Task checks: Test before-step reaction, death stops path, disengage, duplicate/stale decision.

### S3-003 — Damage, life state and conditions

**NOT_STARTED** · Depends on: S3-002

P0 damage defenses/temp HP, death saves and life state, all typed standard conditions; unsupported condition behavior explicit.

- Spec: 8.4–8.6, 5.3; requirements: DMG-01, DMG-02, COND-01.
- Acceptance links: AT-08, AT-21, AT-25.
- Task checks: Typed damage rounding, death-save natural faces, independent condition sources and life state tests.

### S4-001 — Resource model and class basics

**NOT_STARTED** · Depends on: S3-003

Model all 12 classes and editable P0 resources, basic automated handlers listed §10.2; ordinary/Pact slots separate, P0 manual totals and rest confirmation.

- Spec: 10.1–10.4, 6.3; requirements: RES-01, RES-02, CLASS-01, CLASS-02.
- Acceptance links: AT-09, AT-19, AT-23.
- Task checks: Resource tests, once-per-turn Sneak Attack, Action Surge, rage and basic handlers; no negative resources.

### S4-002 — Spell model, targeting and AoE

**NOT_STARTED** · Depends on: S4-001

Implement limited typed IR, spell sources/slots, casting ledger 2014, targeting and shared AoE damage; supported starter effects, rule records.

- Spec: 9.1–9.4, 9.6–9.7, 7.3; requirements: SPELL-01, SPELL-02, SPELL-03, SPELL-04.
- Acceptance links: AT-15, AT-18, AT-19.
- Task checks: Both bonus-spell orders, shared roll per target, no double footprint hit, source and support evidence.

### S4-003 — Concentration, reaction spells and starter effects

**NOT_STARTED** · Depends on: S4-002

Concentration links, expiry, Shield/Counterspell supported paths and assisted unresolved exceptions, visible rulings; prepare P0 catalog effects.

- Spec: 6.6, 9.2–9.7; requirements: SPELL-02, SPELL-05, COM-06.
- Acceptance links: AT-16, AT-17, AT-36.
- Task checks: Shield before damage, concentration including temp HP, support/ruling evidence; nested Counterspell P1.

### S5-001 — Monster resources and catalog validation

**NOT_STARTED** · Depends on: S4-003

P0 recharge, legendary actions/resistance, editable statblocks, manual environment, SRD 5.1 min 10 creatures/20 spells and basic items, import schema and provenance.

- Spec: 5.5–5.6, 11.1–11.4, 13.5, 14.4; requirements: DATA-03, DATA-04, MON-01, MON-02, MON-03, MON-04, ARCH-05.
- Acceptance links: AT-11, AT-12, AT-13, AT-14, AT-36.
- Task checks: Scripted recharge and legendary windows; count/validate licensed records and support; no closed content.

### S5-002 — Durable history, imports and recovery

**NOT_STARTED** · Depends on: S5-001

Transactional journal/receipts, branches, snapshots, persisted decisions, undo/redo, backup/export/import and safe limits; inspect actual §14 requirements.

- Spec: 13.2–13.4, 14.1–14.5, 15.2; requirements: ARCH-02, ARCH-04, STORE-01, STORE-02, STORE-03, STORE-04, NFR-02.
- Acceptance links: AT-27, AT-28, AT-29, AT-32, AT-33.
- Task checks: Crash after ACK and pending reopen, same rolls redo, corrupt/unsafe import rejection, migration/backup evidence.

### S6-001 — MVP acceptance and Windows packaging

**NOT_STARTED** · Depends on: S5-002

Run all P0 acceptance tests and §16.3 end-to-end demo; offline Windows installer, support matrix, localization and security gates. No claim of P1 completion.

- Spec: 1.2–1.5, 15–16, 17 S6; requirements: NFR-01, NFR-02, NFR-03, NFR-04, QA-01.
- Acceptance links: AT-01, AT-02, AT-03, AT-04, AT-05, AT-06, AT-07, AT-08, AT-09, AT-10, AT-11, AT-12, AT-13, AT-14, AT-15, AT-16, AT-17, AT-18, AT-19, AT-21, AT-23, AT-25, AT-27, AT-28, AT-29, AT-30, AT-31, AT-32, AT-33, AT-35, AT-36, AT-39.
- Task checks: All P0 ATs PASS on current candidate; real demo including save/reopen/undo/import; native installer and offline evidence.

### S7-001 — P1 rules, classes and spell breadth

**NOT_STARTED** · Depends on: S6-001

P1 rule/class progression and multiclass, Ready spell, zones, Haste, grapple/shove, nested reactions, lair and other remaining P1 mechanics; split into approved smaller stories before implementation.

- Spec: 6.4, 8.3–8.6, 9, 10, 11; requirements: ATK-03, COND-01, SPELL-03, SPELL-05, CLASS-01, CLASS-02, MON-04.
- Acceptance links: AT-20, AT-22, AT-24, AT-26, AT-37, AT-38.
- Task checks: Full rule records and AT coverage for approved subset; no P1 exception without user approval.

### S7-002 — P1 map, UX, data and OS support

**NOT_STARTED** · Depends on: S6-001

Remaining P1 map/visibility profiles, catalog, version compatibility, accessibility, performance and validated secondary OS claims. Split before implementation.

- Spec: 3.4, 4, 5.6, 14, 15, 18.2; requirements: UI-09, UI-10, MAP-01, MAP-07, MAP-08, DATA-04, STORE-02, NFR-01, NFR-03, NFR-04.
- Acceptance links: AT-34, AT-40.
- Task checks: Native performance measurements and compatible old saves; verify P1 catalog, UI and supported OS; track approved exceptions.

### S7-003 — Release 1.0 audit

**NOT_STARTED** · Depends on: S7-001, S7-002

Audit all named and unnamed P0/P1 requirements, regression matrix, licensing, security, release packages. Do not implement future autonomous controller or P2.

- Spec: 1.2, 15–18; requirements: QA-01, NFR-04.
- Acceptance links: AT-01, AT-02, AT-03, AT-04, AT-05, AT-06, AT-07, AT-08, AT-09, AT-10, AT-11, AT-12, AT-13, AT-14, AT-15, AT-16, AT-17, AT-18, AT-19, AT-20, AT-21, AT-22, AT-23, AT-24, AT-25, AT-26, AT-27, AT-28, AT-29, AT-30, AT-31, AT-32, AT-33, AT-34, AT-35, AT-36, AT-37, AT-38, AT-39, AT-40.
- Task checks: All P0 and applicable P1 criteria verified or explicit agreed P1 exceptions; current release evidence and no hidden unsupported automation.

## Original acceptance scenarios (status ledger)

The full authoritative scenarios are in specification §16.2. This table retains the original baseline wording and priorities; update only the Status column when complete executed evidence is available. Link tests and evidence in the corresponding task note.

| ID | Проверка | Ожидаемый результат | Приоритет | Статус |
|---|---|---|---|---|
| AT-01 | Импорт карты, калибровка, 2×2 токен, zoom | 5 ft сохраняются; footprint и snap не зависят от zoom | P0 | NOT_VERIFIED |
| AT-02 | Два гоблина из одного шаблона | Урон/ресурс одного не меняет второго и каталог | P0 | NOT_VERIFIED |
| AT-03 | Ничья инициативы, группа монстров, surprised | Выбранный порядок стабилен; отдельные ходы; реакции surprised после первого хода | P0 | NOT_VERIFIED |
| AT-04 | 30 ft движения, сложная местность и диагональ | Стоимость по профилю; нельзя превысить бюджет; Dash корректно добавляет движение | P0 | NOT_VERIFIED |
| AT-05 | Opportunity attack при выходе из reach | Окно до шага; при смерти дальнейшее движение прекращается; Disengage исключает обычную OA | P0 | NOT_VERIFIED |
| AT-06 | Преимущество + два источника помехи | Обычный d20; натуральные 1/20 атак отличаются от saves | P0 | NOT_VERIFIED |
| AT-07 | ManualTotal 17 при бонусе +5 | Итог остаётся 17; при неизвестной натуральной грани запрашивается уточнение | P0 | NOT_VERIFIED |
| AT-08 | Два типа урона, resistance, temp HP | Защита по типам, корректное округление, temp HP поглощаются первыми | P0 | NOT_VERIFIED |
| AT-09 | Extra Attack, Action Surge, bonus action | Несколько атак не превращаются в лишние actions; только одна bonus | P0 | NOT_VERIFIED |
| AT-10 | Реакция использована в чужом ходе | Не восстанавливается в начале раунда, только в начале своего хода | P0 | NOT_VERIFIED |
| AT-11 | Multiattack с разными атаками | Правильные шаги; OA только одна атака | P0 | NOT_VERIFIED |
| AT-12 | Recharge 5–6, scripted 4 затем 6 | Сначала недоступно, затем восстановлено | P0 | NOT_VERIFIED |
| AT-13 | Legendary action cost 2 и остаток 1 | Нет повторной дорогой опции; восстановление в свой ход; не расход reaction | P0 | NOT_VERIFIED |
| AT-14 | Legendary Resistance после провала | Успех без переброса; ресурс уменьшается на 1 | P0 | NOT_VERIFIED |
| AT-15 | Fireball по 3 целям, один save успешен, другая с сопротивлением | Один общий бросок; разные последствия; нет двойного попадания большой цели | P0 | NOT_VERIFIED |
| AT-16 | Shield при обычном попадании | Реакция изменяет AC до урона; натуральный 20 остаётся попаданием | P0 | NOT_VERIFIED |
| AT-17 | Потеря концентрации после урона | DC max(10, half damage), зависимые эффекты удалены | P0 | NOT_VERIFIED |
| AT-18 | Healing Word и Fireball в обоих порядках на одном ходе | Несовместимая последовательность блокируется; cantrip 1 action разрешён | P0 | NOT_VERIFIED |
| AT-19 | Два action spells через Action Surge без bonus spell | Допустимо при остальных условиях редакции 2014 | P0 | NOT_VERIFIED |
| AT-20 | Ready spell, потеря концентрации до выпуска | Слот уже потрачен, эффекта нет | P1 | NOT_VERIFIED |
| AT-21 | Death saves: natural 1, natural 20, критический урон при 0 HP | Два провала, 1 HP, два провала соответственно в независимых случаях | P0 | NOT_VERIFIED |
| AT-22 | Слоты Ranger 4/Wizard 3 и отдельный Warlock | 4/3/2 обычных при данном caster level; pact pool отдельно; нет автознания заклинаний 3 уровня | P1 | NOT_VERIFIED |
| AT-23 | Sneak Attack на своём и чужом ходе при условиях | Разрешён один раз на каждый turn ID, не один раз на раунд | P0 | NOT_VERIFIED |
| AT-24 | Grapple/shove 2014 | Состязание; ничья не меняет состояние; размер ограничен | P1 | NOT_VERIFIED |
| AT-25 | Два независимых источника Poisoned | Истечение одного не снимает второй | P0 | NOT_VERIFIED |
| AT-26 | Haste extra action | Запрещён Fireball через ограниченный grant; разрешена одна weapon attack | P1 | NOT_VERIFIED |
| AT-27 | Save/close/reopen в окне реакции | Тот же pending ID, состояние, не повторяется расход | P0 | NOT_VERIFIED |
| AT-28 | Undo/redo после критической атаки и реакции | Восстановление состояния и тех же граней; новая команда создаёт ветку | P0 | NOT_VERIFIED |
| AT-29 | Повтор command ID, устаревшая revision | Нет двойного эффекта; stale команда отклонена | P0 | NOT_VERIFIED |
| AT-30 | Headless и UI исполняют один fixture | Одинаковые факты и canonical state hash | P0 | NOT_VERIFIED |
| AT-31 | Прочитать legal actions/targets без GUI | Достаточно данных для выбора намерения; ядро отклоняет незаконную команду независимо от источника | P0 | NOT_VERIFIED |
| AT-32 | Импорт zip traversal, повреждённый JSON и огромная текстура | Без исполнения/выхода из sandbox, ясная ошибка | P0 | NOT_VERIFIED |
| AT-33 | Прерывание процесса после ACK | Последний подтверждённый batch и pending state восстановлены | P0 | NOT_VERIFIED |
| AT-34 | Пример из §15.1 | Измерены и задокументированы frame time, latency, memory; выполнены согласованные budgets | P1 | NOT_VERIFIED |
| AT-35 | UI без сети, keyboard navigation, zoom 200% | Основные сценарии доступны, нет обязательного облака | P0 | NOT_VERIFIED |
| AT-36 | Неподдерживаемая способность | Явный assisted/manual статус, управляемый ruling, запись источника | P0 | NOT_VERIFIED |
| AT-37 | Постоянная зона, вход/начало хода и большая цель | Триггеры по тексту, отсутствие дубликатов | P1 | NOT_VERIFIED |
| AT-38 | Вложенный Counterspell | Корректные окна реакций, ресурсы и возврат к исходному разрешению | P1 | NOT_VERIFIED |
| AT-39 | Неоднозначная видимость/укрытие | Не ложный точный ответ; запрос ведущему с причиной | P0 | NOT_VERIFIED |
| AT-40 | Изменение версии шаблона и rules pack | Старая сцена сохраняет прежнюю механику и корректно открывается | P1 | NOT_VERIFIED |
