# Encounter Forge — architecture

Source of truth: [original product specification](spec/product-spec.md), especially §§12–14, 18. The specification takes precedence; this document records implementation boundaries and decisions, not a second specification.

## Accepted stack (ADR-001, 2026-11-29)

| Layer | Decision |
|---|---|
| Core | Stable Rust 1.100.0, edition 2024, Cargo workspace |
| Desktop | Tauri 2.12.7 (tauri-build 2.7.6) |
| UI | React 19.3.1, TypeScript 5.9.3 strict, Vite 8.4.0, pnpm 11.23.0, Node 24.18.1 |
| Rendering | PixiJS 8.23.0, explicit WebGL baseline |
| Persistence | rusqlite 0.43.0 bundled, SQLite 3.54.1 |
| Contracts | serde + serde_json, ts-rs 12.0.1 for TS, schemars 1.2.3 for JSON Schema; thin handwritten invoke adapter |

Operator accepted ADR-001 on 2026-11-29 after successful S0 compatibility checks. Use manifests and `Cargo.lock`/`pnpm-lock.yaml` as exact version authority. The generator is Rust-first, not Specta; Electron and egui/Slint are alternatives considered but not benchmarked. Keep generated DTOs and schema/fixtures synchronized; `--check` compares 12 S0 artifacts without writing them. ts-rs ignores Serde `deny_unknown_fields` for TS generation; Serde rejection and schemars `additionalProperties: false` are tested. TS is not a runtime validator. Generator license metadata review remains open (no license/SBOM release audit claimed).

## S0 baseline (historical)

- `apps/desktop/src-tauri`: composition root, only `s0_commit`/`s0_load`, local fixed DB path, `spawn_blocking` and an in-process writer mutex.
- `crates/application`: `S0Service`, bounded Rust-owned v1 DTOs, validation, structured errors, repository ports, exporter and headless tests. No Tauri or SQLite dependency.
- `crates/persistence-sqlite`: implements application ports, disposable schema-v1 `s0_` tables. Every connection verifies FK=ON, WAL, FULL, busy timeout 5000 ms; no silent WAL fallback; reject unknown newer schema. ACK only after commit. No production event store yet.
- `apps/desktop/src`: React smoke UI, thin IPC adapter, generated types, explicit Pixi WebGL renderer with geometric 100×100 grid, 100 tokens, camera/resize/remount diagnostics. Uses `import "pixi.js/unsafe-eval"` for CSP-compatible operation; production CSP does not allow `unsafe-eval`.
- `packages/contracts/s0/v1`: generated JSON Schema, fixtures and manifest; do not hand-edit. Smoke report is diagnostic, not game state.
- Security: one local `main` capability, empty permissions, `withGlobalTauri: false`, no plugins, production CSP self + local IPC only, no unsafe-eval/unsafe-inline, separate dev HMR exceptions. Window is created with trusted-origin navigation (Windows release `http://tauri.localhost`, dev `http://localhost:1420`) and denies new windows; DevTools disabled. No remote/shell/SQL/path API.

## S1 baseline (historical)

- `crates/domain`: bounded typed IDs and versions, immutable `CreatureDefinition` revisions, independently owned `EncounterParticipant` HP/resources, compositional character/monster data, centralized effect values, typed rule/handler references and provenance. Ability modifier and total-level proficiency bonus are the only automated rule calculations; their source/support records are in `docs/rules/`.
- `crates/combat-engine`: versioned command/event DTOs, `Setup`/`InitiativeSetup`/`Active`/`Paused`/`Finished`, typed pending continuations (depth 32), pure event reduction, deterministic SHA-256 gameplay hash and replay. Event IDs are injected through `EventIdFactory`; the reducer has no RNG, I/O or clock. S1-002 adds typed dice requests/resolutions, grouped/individual initiative, explicit tie rulings, surprise, turn order, reaction/resource refresh and multi-event turn batches. Ordinary combat actions, attacks, spells and damage automation are not implemented.
- `crates/application::combat`: `CombatCommandPort`/`CombatReadPort`, explicit controller rights, canonical payload hashes, duplicate/stale/conflict handling, injected `DiceProvider` and per-kind/per-participant `RollPolicy`, plus an atomic `CombatRepository` batch (state + events + receipt before ACK). `InMemoryCombatRepository` is headless test infrastructure, not production durability; SQLite combat journaling remains S5-002.
- `packages/contracts/combat/v1`: 16 generated JSON Schema/fixture/manifest artifacts from `export-combat-contracts`; combat TypeScript DTOs are intentionally not published until consumed by the UI. In S1, movement/target queries returned explicit `RequiresRuling`/`UnsupportedRule`, never fabricated legality (movement became real in S2-001).
- AT-02, AT-29 and AT-31 have focused headless evidence only. Full original acceptance scenarios remain open; no UI, production persistence or release acceptance is implied.

## Current S2 implementation

- `crates/spatial`: headless grid geometry — Chebyshev/footprint distances, unit-step validation (bounds, blocked cells, wall edges, diagonal corner-cut ban, swept footprint), difficult-terrain costs that never stack, occupancy pass-through (non-hostile allowed, hostile only with two size categories of difference, no voluntary ending in occupied space), budgeted Dijkstra that lists only endable cells, deterministic A* (fixed neighbor order plus sequence tie-break), eight-direction quantized cone/line plus sphere/cube/rectangle/cell-set areas under the explicit `center_in_area` policy, and a conservative integer-DDA cover ray. No pixel coordinates, RNG or I/O.
- `crates/domain::map`: `MapDefinition` (5 ft grid fixed for P0, dimensions capped at 1000 cells/side, optional asset reference and display calibration including two-point derivation, difficult/blocked cell sets and wall edges stored independently of any image), milli-feet `WorldPoint`, normalized `GridEdge`, `CoverDegree` data.
- `crates/combat-engine`: commands `SetMap`/`PlaceParticipant` (Setup, placement legality), `Move` (explicit anchor path, walk only; other modes are rulings) and `Dash` (action for walk speed); events `MapSet`, `ParticipantPlaced`, `MovementCompleted`, `Dashed`. `engine::movement` is the single legality source used by the planner, revalidated by the reducer, and reused by read-side previews. Movement spends the per-turn feet budget; BeginInitiativeSetup requires legal positions on mapped scenes. Hostility defaults conservatively to faction equality until the §2.4 relation matrix is modeled.
- `crates/application::combat`: `reachable_cells` runs the real Dijkstra for the active participant, `preview_move` is a pure UI-04 preview (steps, costs, budget, reason codes; never mutates), and `estimate_cover` returns `Unknown` with explicit reasons (`RayCrossesObstruction`, `NoMapData`, `MissingPosition`) or `NoObstructionDetected` — never a fabricated degree (AT-39). New rejection codes: `MapNotSet`, `InvalidMap`, `MovementBlocked`, `InsufficientMovement`.
- `packages/contracts/combat/v1`: S2-001 baseline had 18 artifacts (13 schemas including `MovementPreview`/`CoverEstimate`, 4 fixtures, manifest); S2-003 expanded the drift gate and published combat TypeScript DTOs (see below).
- AT-01, AT-04 and AT-39 have headless evidence only; UI rendering and drag preview are implemented in S2-003, but native WebView/GPU smoke and on-screen zoom independence remain NOT_VERIFIED. Reaction interruption of movement is S3-002. Rule records: `docs/rules/map-01-map-grid.md`, `map-02-06-movement.md`, `map-07-cover.md`, `map-08-areas.md`.

### S2-003 vertical slice (2026-11-30)

- TypeScript contracts: ts-rs derives on the whole combat DTO surface (domain/combat-engine/application) emit 170 same-directory `.ts` files into `apps/desktop/src/generated/combat/`; the exporter writes schemas, fixtures and TS in one run, so one drift gate covers all 193 artifacts. The canonical `ui-round` fixture (19 envelopes → revision 19, round 2) is the shared scenario: the desktop session test replays it through the IPC composition root and vitest rebuilds its envelopes field-for-field with the UI command builder.
- `crates/application`: port extensions `CombatRepository::create` (rejects existing IDs), shared `validate_commit` used by both adapters, read-port `events` (journal backs the UI log and reopen), `EncounterSummary`; `CombatGateway::repository_mut`; dice providers are `Send`. `application::demo` is the only built-in content until S5-001: SRD 5.1 goblin (CC-BY-4.0, Nimble Escape not automated), original CC0 hero and a 12×12 demo map; `demo_participant` builds unplaced participants so the UI never constructs instance state itself.
- `crates/persistence-sqlite::combat`: durable store in its own `combat.sqlite` (tables `combat_encounters`/`combat_events`/`combat_receipts`, WAL + synchronous FULL + foreign keys + busy 5000 ms, `user_version` schema gate). One commit = port validation + a single transaction (UPDATE guarded by expected revision, journal and receipt inserts); a success ACK is returned only after COMMIT. `load` verifies projection revision, continuous event sequence and receipt/command-key agreement.
- `apps/desktop/src-tauri`: `combat_ipc` session = one `Mutex<Option<CombatGateway<CombatSqliteRepository, …>>>` opened lazily from the app data dir; all handlers run in `spawn_blocking`. `OsDiceProvider` rolls unbiased faces from `getrandom` (rejection sampling), `RandomEventIds` mints 128-bit hex event IDs, policy is a single human `local-operator` with full rights. Twelve typed `combat_*` commands; query DTOs (`ActionQuery`, `MovementQuery`, …) arrive as typed Tauri arguments, mutations only via `combat_submit` envelopes; `combat_demo_participant` is a pure query whose DTO still enters the scene through `AddParticipant`.
- `apps/desktop/src`: React owns view state only — `combat/ipc.ts` (typed invokes + error guards), `combat/commands.ts` (envelope builder, `crypto.randomUUID` IDs, human `local-operator` source), `EncounterView` (phase-driven setup/combat panels), `PendingDialog` (auto dice or recorded manual faces; decision choices/decline), `CombatLog` (renders the committed journal only), `renderer/combatMap.ts` (Pixi projection: grid/terrain/walls/tokens/HP bars/reachable tint/path preview; pan/zoom, token drag, keyboard cursor with Enter/Escape). The UI computes no rules: movement paths are drawn cell-by-cell and validated by the pure `preview_move`; targets, legal actions and reachable cells come from read ports; rolls resolve only through `SubmitRoll`.

### S2-004 targeted stabilization (2026-12-01, verification BLOCKED)

- `engine::attack::check_attack` aggregates the range-imposed disadvantage with declared sources before choosing the roll mode. Only explicit STR/DEX choices are allowed for Finesse. Fixed attack bonuses and model-defined abilities without an explicit choice are unchanged. Planner and reducer still share this one legality function; no event/DTO schema changes. Old events accepted under the defective rules may fail revalidation; compatibility migration is not part of this stabilization.
- Spatial entry points validate the domain 5-ft grid/1–1000 cells per side and the existing 1–32 cells per side mover limit. A* and Dijkstra reject invalid, blocked or occupied endpoints before queue insertion; zero-length paths are allowed only at valid positions. `validate_path` rejects occupied starts and ends, while `validate_step` retains permitted intermediate pass-through. Bounded valid grids prevent neighbor/cost overflow without changing search ordering. General footprint geometry (also used for placement) uses the domain map-size limit, rejects unrepresentable footprints with an empty set or a distance sentinel, and saturates unrepresentable numeric distances/centers rather than wrapping. Area queries validate shape and grid before evaluating cells. Cover rays reject invalid grid/endpoints and stop at exact boundary cells; the application maps invalid data to existing `Unknown` reasons. `StartOccupied` and `InvalidInput` are non-serialized spatial error variants; existing command rejection codes and IPC DTOs remain unchanged. Raw occupancy construction still relies on caller-validated participant data; full state invariant validation is deferred to S3-002.
- `.github/workflows/checks.yml` is the proposed Windows x64 CI implementation: exact toolchain versions, frozen pnpm install, frontend lint/typecheck/test/build before workspace Rust checks, headless checks, both exporter drift checks and SQLite diagnostics. Configured, not yet executed. The Linux patch environment has no Rust tools, Node 22.16.0, and DNS failure fetching pinned pnpm; task checks and native smoke remain NOT_VERIFIED. The roadmap blocks S3-001 pending verification.
- Deferred: S3-002 EncounterState invariants and interrupted transitions; S3-003 combat property-based tests; S5 fault injection, fuzzing and load testing. Review controller authorization and command receipt reissue before multi-controller support. Read-model, canonical-hash and pathfinding optimizations require profiling evidence.

## Target boundaries (incrementally implement)

```text
React UI / HumanController -> Tauri IPC -> Application / command gateway
                                            -> Combat engine -> Rules 2014
                                                             -> Domain / spatial
                                            -> Repository / dice / clock ports
SQLite / RNG / assets adapters ------------> Ports
Application read models -> IPC -> React / Pixi view
```

Logical modules/crates per §12.3: `domain` (typed IDs, values, immutable definitions and scene instances); `spatial` (grid, footprints, paths, targeting, no pixel coordinates); `rules-api` (versioned rule/effect contracts); `rules-5e2014` (edition-specific handlers, no application dependency); `combat-engine` (resolution state machine, reducer, continuations); `application` (command gateway, rights, ports and projections); `persistence-sqlite` (transactions, migrations, receipts, journal/snapshots); `content` (static pack schemas, validation, safe import/index); `test-support` (scripted rolls and deterministic fixtures). Create crates only when useful; logical dependency direction matters more than number of packages. Other planned boundaries are not implemented yet.

- Domain/spatial/engine remain headless; no UI, SQLite, random OS APIs or wall clock. UI only submits intentions and renders read models. Pixi owns camera/layers/geometry display; React owns selection/panels/view state, not combat rules. RU/EN keys, keyboard/focus and accessible text remain required.
- Production command envelope per §13 includes command ID, encounter ID, expected revision, actor/source/correlation and payload. Validate rights and pending IDs. Duplicate commands do not duplicate effects; stale/illegal commands reject without game-state mutation. Events are facts; durable event batch + receipt before ACK. One authoritative writer per scene; blocking I/O outside GUI. S0 mutex is not proof of multi-process safety.
- Pure preview, revalidate apply, deterministic reducer/replay. Explicit scripted/auto/manual rolls and decisions; serializable typed PendingResolution with handler version/stack. Persist continuations, restore exact pending decision/rolls, no reroll on reopen/undo/redo. Canonical state hashes; undo/redo branches. Version ruleset/content/schema/DTO independently; pin definitions and ruleset to scene.
- Local-first, no required network/LLM, executable packs, arbitrary shell/SQL or arbitrary file import. Validate bounds, paths, archive traversal, assets and untrusted data; use safe structured errors. Maintain production security boundaries as features are added.
- Rules: 2014 only; SRD 5.1 provenance/CC BY 4.0 attribution and lawful source review before distribution. No closed-book copied content or art. Every automated rule needs its own concise record (source ID R1–R9 / edition / exact section / URL or lawful local source / interpretation / timing / costs / triggers / exclusions / rounding / support / handler / test refs / provenance). Use explicit assisted/manual/unsupported or ruling when uncertain; record multiple effect sources and independent resource pools. Follow spec §§2–11 and §18.3, not memory or 2024 defaults.

## Decisions and open issues

- D-01: primary Windows 11 x64 verified for S0 functionality; secondary OS, older Windows matrix, installer/signing unverified/open.
- D-02: stack and Rust-first generator accepted above.
- D-03: WebGL 2 works on tested discrete RTX 4060 Ti; WebGPU optional later; integrated GPU/performance reference not verified.
- D-04: S0 WAL/FULL proof accepted. Production schema, snapshot interval, backup/migrations, crash/power loss/disk-full recovery open; AT-33 not verified.
- D-05: exact P0 catalog membership/P1 breadth and licensing open (spec §§5.6, 9.7).
- D-06: unresolved 2014 edge-case interpretations (Magic Missile, invisible, AoE, simultaneous effects) use ruling until resolved.
- D-07: product UX/design system and additional UI libraries open. S0 uses minimal CSS, not proof of full accessibility.
- D-08: GitHub Actions Windows runner and pinned check workflow configured in S2-004; first run remains unverified. Signing, release licensing/SBOM, real Windows smoke and controlled hardware performance remain open. Hosted build is not native GPU proof.
- D-09/D-10: OpenCode V2 built-in build agent, no project custom roles or task-report protocol; normal requests authorize scoped development. This changes development workflow only, not product requirements.

Performance baseline plan (§15.1): after compatibility checks use release native 100×100/100-token scene, short repeatable pan/zoom sequence, raw frame intervals, separate IPC and FULL-commit and close/reopen/read timings, main/WebView memory separately. Record host, storage, power mode, OS/WebView2/GPU driver, resolution/DPR, artifact hash and method. S0 UI lacks timing/memory instrumentation; no measured budget or AT-34 pass. Reference device is 4 physical cores/16 GB/integrated WebGL GPU/SSD/1920×1080; do not infer its performance from the tested discrete GPU. Full workload and production acceptance are later tasks.

Historical detailed ADR and S0 evidence: Git `f32d00b` (`docs/adr/ADR-001-stack.md`, `docs/tasks/S0-001/verification.md`). Current status and remaining gaps: [roadmap](roadmap.md).
