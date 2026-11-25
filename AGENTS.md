# Encounter Forge — repository instructions

## Authority and scope
- Read `docs/spec/product-spec.md` (original Russian specification, v1.0) by relevant section; it overrides summaries, task drafts and implementation plans. Approved user changes must be recorded explicitly; do not edit the original spec.
- Read `docs/project-map.md`, `docs/architecture.md`, and the active task under `docs/tasks/<ID>/` before any edits. Read `docs/domain.md` for game rules and `docs/testing.md` for verification.
- P0 is MVP; P1 is release 1.0; P2 is later. Unspecified priority is P1 per §1.2. Do not expand scope or implement an autonomous game controller. Development agents are not game agents.
- If requirements conflict, stop affected work, cite both sections, ask the operator, and record the decision. Never resolve product ambiguity silently.
- Use English for code, identifiers, tests and commits; user reports in Russian by default; UI labels RU/EN via keys.

## Architecture invariants (§12–14)
- Rust is authoritative; React/Pixi render read models, never duplicate combat rules. One command gateway for UI and headless tests; no direct UI mutation or SQL.
- Edition `dnd5e-2014`, SRD 5.1 only. No 2024 mechanics or copyrighted non-SRD content in packages. Every automated rule has source, edition, support status and tests.
- Domain and spatial are independent of UI, persistence, OS RNG and wall clock. Engine uses explicit decisions/rolls/time; reducer and replay are deterministic.
- Commands are intentions; events are facts. Check revision, idempotency, actor rights and pending decision IDs. Reject without game-state mutation; persist event batch + receipt before ACK.
- Preview is pure; apply revalidates. Persist typed continuations; save/reopen and undo/redo never reroll. One authoritative writer per scene.
- Use exact feet/grid and documented spatial policy; uncertain visibility is Unknown/ruling, not fabricated certainty. Keep source links for effects and independent resource pools.
- Local-first; no required network, LLM runtime, cloud, executable content packs, arbitrary IPC shell/SQL. Validate paths, inputs, asset size and imports.

## Task protocol
1. Use `/analyze ID` to inspect and propose plan; `/implement ID` authorizes the current reviewed plan, not unrelated work. If no approved plan, stop after planning.
2. Orchestrator delegates discovery and design; one writer at a time. Send explicit task ID, requirements, scope, baseline, files and expected evidence to each child.
3. Follow `docs/workflow.md`. Record progress and blockers in task files. On resume inspect current diff, actual state and evidence; do not trust old summaries alone.
4. Never change original requirements, acceptance scenarios, agent configuration, CI/check policy or tests to conceal failures. Approval required for dependency additions, stack changes, public contracts, destructive migrations and policy changes; S0 plan may explicitly authorize named bootstrap dependencies.
5. Use smallest scoped change; inspect existing implementations. Do not overwrite user changes. Only the orchestrator may stage, commit and push an accepted task according to docs/workflow.md. Do not use destructive Git commands or disclose credentials in reports.
6. Before completion run relevant checks; independent reviewer and spec auditor must evaluate the actual changes. Missing tools or checks = NOT_VERIFIED, not PASS. Stop after three repair cycles or unresolved blockers.

## Definition of done
- Task requirements and applicable AT IDs trace to code, rule records and executed tests; new behavior includes negative/edge cases and localization where applicable.
- Record exact commands, exit results, environment, file/symbol evidence and remaining gaps. A partial task or prerequisite spike is not release acceptance.
- All task gates pass, no unresolved critical/high or mandatory failure. Update progress and verification; no false release claims.
