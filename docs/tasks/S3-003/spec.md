# S3-003: Damage, life state and conditions

Status: proposed task scope, not an approved implementation plan. Source of truth: ../../spec/product-spec.md.

## Prerequisites
S3-002

## Source sections
8.4–8.6, 5.3

Requirement references: DMG-01, DMG-02, COND-01. Read all applicable source text, including unnamed obligations.

## Scope
P0 damage defenses/temp HP, death saves and life state, all typed standard conditions; unsupported condition behavior explicit.

## Task gates (proposed)
- Typed damage rounding, death-save natural faces, independent condition sources and life state tests.

## Linked original acceptance scenarios
- AT-08 (P0): Два типа урона, resistance, temp HP — Защита по типам, корректное округление, temp HP поглощаются первыми
- AT-21 (P0): Death saves: natural 1, natural 20, критический урон при 0 HP — Два провала, 1 HP, два провала соответственно в независимых случаях
- AT-25 (P0): Два независимых источника Poisoned — Истечение одного не снимает второй

AT links are planning aids; only mark PASS with complete executed evidence. Do not modify original spec or reclassify requirements. Out of scope: all other stages, unrelated refactors, autonomous game control. Clarify ambiguities with the operator.
