# Development workflow

## State machine
NOT_STARTED → PLAN_PROPOSED → APPROVED → IN_PROGRESS → VERIFIED. BLOCKED can occur at any stage; resume requires inspecting actual evidence. A changed plan requires renewed approval. VERIFIED is a task-level status, never a release verdict. If candidate changes after verification, affected evidence is stale.

1. **Analyze:** inspect working tree, prerequisites, original sections and ATs; explore and architect; rules-researcher for disputed or new D&D mechanics. Record affected files, atomic obligations, tests, dependency changes and open decisions. Write plan; ask user to resolve blockers. No source edits.
2. **Approval:** `/implement ID` explicitly approves the current proposed plan if not stale or blocked. Record approval, baseline HEAD (or unborn), existing changed files and allowed write scope. Changes outside scope require a new plan. Only one active writer; never overwrite user work.
3. **Implement:** developer reads original and plan; send the handoff below. Inspect code/diff after child reports. QA adds tests in scope and runs approved gates. Separate QA changes from implementation; if QA needs inline tests, delegate to developer serially.
4. **Verify:** freeze candidate. Reviewer and spec-auditor independently inspect it. Require actual QA execution, map each obligation to evidence, include failures. For S0 only check the spike's explicit gates, not future ATs. If fixes occur, rerun checks and re-review affected evidence. Maximum three repair cycles then BLOCKED.
5. **Report:** write progress.md and verification.md with the final task verdict. Follow prerequisites and move to next task only by explicit request. Never automatically launch the entire roadmap.
6. **Publish:** after VERIFIED and PASS only, the orchestrator publishes the accepted task automatically as part of `/implement ID`. Approval of the plan includes publication to the configured origin/main; analysis, standalone audit, review, status and resume never publish. A failed publication is separate from the task's verification verdict; report it, do not claim push success or retry blindly.

## Git publication protocol
- Only the orchestrator may stage, commit and push. Developer, QA and read-only agents never publish. Never bypass restrictions through shell scripts or other tools.
- Before implementation record baseline HEAD, existing changes and approved scope. Before publishing require a valid original spec, all mandatory task checks and independent reviewer/auditor evidence, and final reports. If anything changed since verification except final report bookkeeping, repeat affected checks and review.
- Require current branch `main`, and both fetch and push URL of `origin` equal `https://github.com/vlistoff418/dnd_battler` (an optional `.git` suffix is acceptable). Require a previously established remote tracking base `origin/main`; inspect `git log origin/main..HEAD --oneline` before committing. If there are pre-existing unpublished commits, staged changes, unrelated modifications, unexpected untracked files, possible secrets, unexpected remote or branch, stop publication and ask the operator. Approved current-task plan/report changes may be included; never sweep up unrelated work.
- Inspect `git status --short` and the actual diff. Stage only explicitly enumerated verified paths with `git add -- <paths>`; never use `git add .` or `git add -A`. Inspect staged names and diff, including newly added files; reject secrets and out-of-scope files. Commit once with `git commit -m "feat: ID - short description"` (choose appropriate commit type). Push only `git push origin HEAD:refs/heads/main`. No force, tags, other remotes, rebase, reset or automatic conflict resolution. If push fails, report the local commit hash and exact failure; operator resolves it separately. If no changes need committing, do not create an empty commit.
- Return commit hash, branch, push result, task verification status and blockers to the operator in Russian. Do not modify tracked task reports after commit merely to mark push success; report publication in chat.

## Handoff template
- Task ID and exact paths: spec, approved plan, progress, original product spec sections.
- Objective, requirement IDs and ATs; priority and explicit non-goals.
- Baseline HEAD/current diff, allowed files, existing user modifications, read-only paths.
- Expected result: proposed design, implementation, test evidence or audit report.
- Constraints: no code outside scope, no shell bypass, no undocumented decisions.
- Return changed files, actual commands and results, source references, blockers and remaining gaps. Child context is fresh: pass all relevant references, not just “implement the plan”.

## Gate and release accounting
PASS requires executed evidence for an execution-dependent requirement. FAIL is observed violation; PARTIAL is incomplete; NOT_VERIFIED is missing evidence. Out of scope is not PASS. `docs/acceptance-matrix.md` is immutable baseline, not a live status dashboard; live results in task verification.md. For release consolidate evidence for all P0/P1 from current candidate (rerun stale tests); only explicitly approved P1 exceptions count at 1.0. No agent may change expected criteria to make implementation pass.
