# S4-001: Resource model and class basics

Status: proposed task scope, not an approved implementation plan. Source of truth: ../../spec/product-spec.md.

## Prerequisites
S3-003

## Source sections
10.1–10.4, 6.3

Requirement references: RES-01, RES-02, CLASS-01, CLASS-02. Read all applicable source text, including unnamed obligations.

## Scope
Model all 12 classes and editable P0 resources, basic automated handlers listed §10.2; ordinary/Pact slots separate, P0 manual totals and rest confirmation.

## Task gates (proposed)
- Resource tests, once-per-turn Sneak Attack, Action Surge, rage and basic handlers; no negative resources.

## Linked original acceptance scenarios
- AT-09 (P0): Extra Attack, Action Surge, bonus action — Несколько атак не превращаются в лишние actions; только одна bonus
- AT-19 (P0): Два action spells через Action Surge без bonus spell — Допустимо при остальных условиях редакции 2014
- AT-23 (P0): Sneak Attack на своём и чужом ходе при условиях — Разрешён один раз на каждый turn ID, не один раз на раунд

AT links are planning aids; only mark PASS with complete executed evidence. Do not modify original spec or reclassify requirements. Out of scope: all other stages, unrelated refactors, autonomous game control. Clarify ambiguities with the operator.
