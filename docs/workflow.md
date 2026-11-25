# Development workflow

## State machine
NOT_STARTED → PLAN_PROPOSED → APPROVED → IN_PROGRESS → VERIFIED. BLOCKED can occur at any stage; resume requires inspecting actual evidence. A changed plan requires renewed approval. VERIFIED is a task-level status, never a release verdict. If candidate changes after verification, affected evidence is stale.

1. **Analyze:** inspect working tree, prerequisites, original sections and ATs; explore and architect; rules-researcher for disputed or new D&D mechanics. Record affected files, atomic obligations, tests, dependency changes and open decisions. Write plan; ask user to resolve blockers. No source edits.
2. **Approval:** `/implement ID` explicitly approves the current proposed plan if not stale or blocked. Record approval, baseline HEAD (or unborn), existing changed files and allowed write scope. Changes outside scope require a new plan. Only one active writer; never overwrite user work.
3. **Implement:** developer reads original and plan; send the handoff below. Inspect code/diff after child reports. QA adds tests in scope and runs approved gates. Separate QA changes from implementation; if QA needs inline tests, delegate to developer serially.
4. **Verify:** freeze candidate. Reviewer and spec-auditor independently inspect it. Require actual QA execution, map each obligation to evidence, include failures. For S0 only check the spike's explicit gates, not future ATs. If fixes occur, rerun checks and re-review affected evidence. Maximum three repair cycles then BLOCKED.
5. **Report:** write progress.md and verification.md. A user can review/commit manually; no remote actions. Follow prerequisites and move to next task only by explicit request. Never automatically launch the entire roadmap.

## Handoff template
- Task ID and exact paths: spec, approved plan, progress, original product spec sections.
- Objective, requirement IDs and ATs; priority and explicit non-goals.
- Baseline HEAD/current diff, allowed files, existing user modifications, read-only paths.
- Expected result: proposed design, implementation, test evidence or audit report.
- Constraints: no code outside scope, no shell bypass, no undocumented decisions.
- Return changed files, actual commands and results, source references, blockers and remaining gaps. Child context is fresh: pass all relevant references, not just “implement the plan”.

## Gate and release accounting
PASS requires executed evidence for an execution-dependent requirement. FAIL is observed violation; PARTIAL is incomplete; NOT_VERIFIED is missing evidence. Out of scope is not PASS. `docs/acceptance-matrix.md` is immutable baseline, not a live status dashboard; live results in task verification.md. For release consolidate evidence for all P0/P1 from current candidate (rerun stale tests); only explicitly approved P1 exceptions count at 1.0. No agent may change expected criteria to make implementation pass.
