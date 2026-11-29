# Encounter Forge — instructions for the coding agent

## Work independently

You are the sole coding agent. A normal user request authorizes implementation within its scope; do not delegate to subagents, require slash commands, create per-task plans/reports, or ask for approval of routine edits and tests. For "continue", choose the first unfinished, unblocked task in [docs/roadmap.md](docs/roadmap.md). Complete one coherent task at a time; do not start a later task without a request to continue.

Read the relevant sections of [the original product specification](docs/spec/product-spec.md), [architecture](docs/architecture.md), the roadmap entry and existing code before changing anything. The original specification is authoritative, including unnamed obligations and P0/P1/P2 priorities. Do not edit the original specification or weaken acceptance criteria. Record explicitly approved product changes in architecture/roadmap with the affected requirement; ask only when a consequential product/rule decision, destructive migration, security-boundary change or major architecture change is necessary. For an unresolved ambiguity, continue unaffected work and report the blocker.

## Implementation rules

- Rust owns authoritative combat state, validation and rules; React/Pixi render projections and issue intentions through one versioned command gateway. Keep headless core independent of Tauri, SQLite, DOM, OS RNG and wall clock. Follow the dependency direction and contracts in architecture and specification §§12–14.
- D&D 5e **2014**, SRD 5.1; no 2024 mechanics, unlicensed closed-book content, executable packs or autonomous in-game controller. Verify rule sources (§18.3) before automation. For each automated rule keep a concise source/edition/version/section, interpretation, support status, handler and test references, and license/provenance record in `docs/rules/<rule-id>.md` or a versioned structured rule record. Use assisted/manual/ruling when uncertain. Do not claim automation just because a catalog entry exists.
- Use typed IDs/enums, explicit fallible boundaries, checked arithmetic and deterministic serialization. Inject rolls/decisions/time/IDs; reducers and replay use recorded facts, not hidden RNG. Revision/idempotency/actor rights/pending IDs must be checked; reject without gameplay mutation. Persist events + receipt before success ACK; preview is pure and apply revalidates.
- Respect least-privilege IPC/CSP, local-only navigation, bounded inputs, safe errors and import validation. No arbitrary shell/SQL/path bridge; no required network or LLM runtime. Keep blocking I/O off GUI thread.
- Code, identifiers, tests and commit messages in English; user-facing replies in Russian. RU/EN UI keys, visible focus and keyboard operation. TypeScript strict; use generated DTOs, not handwritten copies. No `any` or blanket lint suppression to hide defects. Keep changes scoped; do not overwrite user changes or rewrite unrelated code.
- Add justified stable project dependencies when needed; review versions, licenses, security and update real lockfiles. Do not install/update system tools or change PowerShell ExecutionPolicy without permission. On Windows use `pnpm.cmd`, `npm.cmd`, `opencode.cmd`. Do not read credentials or change agent/config permissions to bypass restrictions.

## Finish a task

1. Inspect current Git state and code; implement the requested slice directly. For complex work, use a short in-session plan only.
2. Add/adjust tests for behavior, invalid inputs, edge cases and applicable acceptance scenarios. Review your own diff and fix defects. Do not alter tests to conceal failures.
3. Run relevant real checks from README, choosing those affected by the change; do not repeat unrelated checks. For native/UI changes exercise real native Windows when available. Browser/headless results do not prove native IPC/GPU. If a check cannot run, report NOT_VERIFIED; do not claim PASS. Capture concise output for failures and relevant acceptance evidence. Long-running processes: bounded deadline and clean up only your own process tree.
4. Update the roadmap task status and short evidence/remaining gaps. Mark an AT PASS only when its complete original scenario has executed successfully; partial coverage is not PASS. Update architecture/README only if facts, commands or decisions change. No separate task reports.
5. Report briefly: implemented changes, checks actually run and results, remaining risks/blockers and next task. A completed implementation is not necessarily a release acceptance. Never claim work you did not execute.

Git: inspect status/diff before and after. Do not use destructive Git operations, force-push or rewrite history. Stage, commit or push only when explicitly requested, using scoped paths; never publish credentials, local databases, build outputs or user data. Preserve unrelated changes. Ask before deleting user data or changes outside the task. If the tool cannot perform an action, give the operator the minimal necessary command.
