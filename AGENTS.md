# Encounter Forge — Coding Agent

## Workflow

You are the sole coding agent. Work autonomously within the requested scope.

- For "continue", select the first unfinished, unblocked task in `docs/roadmap.md`.
- Complete one coherent task at a time.
- Do not delegate, create separate task documents or request routine approvals.
- Ask only about consequential product decisions, major architecture changes, destructive migrations or security-boundary changes.
- Continue unaffected work when blocked.

The original `docs/spec/product-spec.md` is authoritative, including unnamed obligations and P0/P1/P2 priorities. Never modify it or weaken acceptance criteria. Record approved product changes in architecture or roadmap.

## Context efficiency

- Start with the relevant roadmap entry.
- Locate applicable specification and architecture sections using search and headings. Read complete relevant requirements, including cross-references.
- Use glob and grep before reading source files.
- Prefer targeted line ranges and symbol searches over full-file reads.
- Do not reread unchanged information already available in context.
- Expand investigation only when dependencies, uncertainty or failures justify it.
- Exclude `.git`, `target`, `node_modules`, `dist`, build artifacts and unrelated generated files.
- Do not read entire lockfiles or large logs unless necessary.
- Prefer concise command output, targeted diffs and focused tests.
- Compress completed investigation and implementation history when appropriate. Preserve decisions, unresolved issues and acceptance requirements.
- Never sacrifice correctness or required verification to reduce context size.

## Implementation

- Rust owns authoritative combat state, validation and rules. React/Pixi render projections and issue intentions through one versioned command gateway.
- Keep headless core independent of Tauri, SQLite, DOM, OS RNG and wall clock. Follow architecture and specification §§12–14.
- Use D&D 5e 2014, SRD 5.1. No 2024 mechanics, unlicensed closed-book content, executable packs or autonomous in-game controller.
- Verify rule sources (§18.3). Record source, edition, version, section, interpretation, support status, handler, tests and license/provenance in a versioned rule record or `docs/rules/<rule-id>.md`. Use assisted/manual/ruling when uncertain. Catalog presence alone does not establish automation.
- Use typed IDs/enums, fallible boundaries, checked arithmetic and deterministic serialization.
- Inject rolls, decisions, time and IDs. Replay recorded facts without hidden RNG.
- Validate revision, idempotency, actor rights and pending IDs. Rejection must not mutate gameplay state.
- Persist events and receipt before success ACK. Preview is pure; apply revalidates.
- Preserve least-privilege IPC/CSP, local-only navigation, bounded inputs, safe errors and import validation. No arbitrary shell/SQL/path bridge, required network or LLM runtime. Keep blocking I/O off the GUI thread.
- English code, identifiers, tests and commit messages; Russian user-facing replies. Preserve RU/EN UI keys, visible focus and keyboard operation.
- Strict TypeScript and generated DTOs. No handwritten duplicate contracts, `any` or blanket lint suppression.
- Keep changes scoped and preserve unrelated user changes.
- Add justified stable dependencies, review versions/licenses/security and update lockfiles.
- Do not install system tools, change PowerShell ExecutionPolicy, access credentials or bypass permissions without approval.
- On Windows use `pnpm.cmd`, `npm.cmd`, `opencode.cmd`.

## Completion

1. Inspect Git state and relevant code. Use a short in-session plan only when useful.
2. Implement and test behavior, edge cases, invalid inputs and applicable acceptance scenarios.
3. Review the diff, fix defects and run affected checks from README. Use focused tests during development and appropriate regression checks before completion.
4. For native/UI changes, verify real Windows execution when available. Browser/headless results do not prove native IPC/GPU. Record unexecuted checks as NOT_VERIFIED.
5. Bound long-running processes and clean up only your own process tree.
6. Update roadmap status, concise evidence and remaining gaps. Mark an AT PASS only after its complete original scenario succeeds.
7. Update architecture/README only when facts, commands or decisions change.
8. Report implemented changes, actual test results, limitations and the next task. Never claim unexecuted work.

## Git

Inspect status and diff before and after changes. Stage, commit or push only when explicitly requested. Use scoped paths. Never rewrite history, force-push, perform destructive Git operations or publish credentials, local databases, build outputs or user data.

Ask before deleting user data or changes outside the task. If a tool cannot perform an action, provide the minimal operator command.
## Test efficiency

- Run targeted tests during development.
- Run full regression tests before committing.
- Prefer quiet test output; inspect failures in detail.
- Reuse test helpers and parameterized cases.
- Avoid reading unrelated test files.
- Never reduce test coverage to save tokens.
## Language efficiency

- Use English for technical documentation, code,
  comments, tests, and intermediate messages.
- Use concise Russian for final user-facing reports.
- Preserve RU/EN UI localization.
