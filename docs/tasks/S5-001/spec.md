# S5-001: Monster resources and catalog validation

Status: proposed task scope, not an approved implementation plan. Source of truth: ../../spec/product-spec.md.

## Prerequisites
S4-003

## Source sections
5.5–5.6, 11.1–11.4, 13.5, 14.4

Requirement references: DATA-03, DATA-04, MON-01, MON-02, MON-03, MON-04, ARCH-05. Read all applicable source text, including unnamed obligations.

## Scope
P0 recharge, legendary actions/resistance, editable statblocks, manual environment, SRD 5.1 min 10 creatures/20 spells and basic items, import schema and provenance.

## Task gates (proposed)
- Scripted recharge and legendary windows; count/validate licensed records and support; no closed content.

## Linked original acceptance scenarios
- AT-11 (P0): Multiattack с разными атаками — Правильные шаги; OA только одна атака
- AT-12 (P0): Recharge 5–6, scripted 4 затем 6 — Сначала недоступно, затем восстановлено
- AT-13 (P0): Legendary action cost 2 и остаток 1 — Нет повторной дорогой опции; восстановление в свой ход; не расход reaction
- AT-14 (P0): Legendary Resistance после провала — Успех без переброса; ресурс уменьшается на 1
- AT-36 (P0): Неподдерживаемая способность — Явный assisted/manual статус, управляемый ruling, запись источника

AT links are planning aids; only mark PASS with complete executed evidence. Do not modify original spec or reclassify requirements. Out of scope: all other stages, unrelated refactors, autonomous game control. Clarify ambiguities with the operator.
