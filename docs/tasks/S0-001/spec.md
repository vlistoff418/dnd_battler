# S0-001: Compatibility spike and toolchain bootstrap

Status: proposed task scope, not an approved implementation plan. Source of truth: ../../spec/product-spec.md.

## Prerequisites
None (first task)

## Source sections
12.1–12.3, 13.3–13.6, 14.1, 15.1–15.4, 17 S0, 18.2

Requirement references: ADR-001, ARCH-03, ARCH-06, STORE-01, NFR-01, NFR-04. Read all applicable source text, including unnamed obligations.

## Scope
Create minimal real workspace and desktop spike, generated IPC contract roundtrip, SQLite transactional save/reopen, Pixi WebGL map proof. Record exact stable versions, lockfiles, supported OS and commands. No game mechanics, full catalog, AI or production event sourcing. Set up real local check commands and proposed CI after approval.

## Task gates (proposed)
- Toolchain and lockfiles recorded; real headless build/test and frontend build execute successfully.
- Native Windows 11 WebView IPC roundtrip and map/GPU smoke measured on actual target; if unavailable record NOT_VERIFIED/BLOCKED, never substitute browser.
- SQLite transaction persists and reopens expected sample; failure path recorded.
- ADR-001 records generator choice and evidence; security/capabilities reviewed; baseline budget measurement plan and CI/check commands documented.

## Linked original acceptance scenarios
No gameplay AT is claimed by the S0 compatibility spike.

AT links are planning aids; only mark PASS with complete executed evidence. Do not modify original spec or reclassify requirements. Out of scope: all other stages, unrelated refactors, autonomous game control. Clarify ambiguities with the operator.
