# S3-001: Attack sequences and action economy

Status: proposed task scope, not an approved implementation plan. Source of truth: ../../spec/product-spec.md.

## Prerequisites
S2-003

## Source sections
6.3–6.5, 8.1–8.3, 11.1

Requirement references: COM-03, COM-04, COM-05, ATK-01, ATK-02, ATK-03, MON-01. Read all applicable source text, including unnamed obligations.

## Scope
P0 action grants, standard actions, Extra Attack, Multiattack, two-weapon, assisted grapple/shove and movement between attacks; full P1 grapple deferred.

## Task gates (proposed)
- Tests of distinct action grants and legal sequence steps; no Multiattack on OA.

## Linked original acceptance scenarios
- AT-04 (P0): 30 ft движения, сложная местность и диагональ — Стоимость по профилю; нельзя превысить бюджет; Dash корректно добавляет движение
- AT-09 (P0): Extra Attack, Action Surge, bonus action — Несколько атак не превращаются в лишние actions; только одна bonus
- AT-11 (P0): Multiattack с разными атаками — Правильные шаги; OA только одна атака

AT links are planning aids; only mark PASS with complete executed evidence. Do not modify original spec or reclassify requirements. Out of scope: all other stages, unrelated refactors, autonomous game control. Clarify ambiguities with the operator.
