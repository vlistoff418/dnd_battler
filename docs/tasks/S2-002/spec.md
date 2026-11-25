# S2-002: Profile, weapon attack and basic damage

Status: proposed task scope, not an approved implementation plan. Source of truth: ../../spec/product-spec.md.

## Prerequisites
S1-002, S2-001

## Source sections
5.1–5.5, 7, 8.1, 8.4

Requirement references: DATA-01, DATA-02, DATA-03, ATK-01, DMG-01. Read all applicable source text, including unnamed obligations.

## Scope
Implement P0 combat profiles, independent instances, weapon attack resolution and typed damage/basic HP. Defer advanced states/attack sequences to S3.

## Task gates (proposed)
- Headless weapon attack round with explicit rolls and typed damage; independent participant state.

## Linked original acceptance scenarios
- AT-02 (P0): Два гоблина из одного шаблона — Урон/ресурс одного не меняет второго и каталог
- AT-06 (P0): Преимущество + два источника помехи — Обычный d20; натуральные 1/20 атак отличаются от saves
- AT-08 (P0): Два типа урона, resistance, temp HP — Защита по типам, корректное округление, temp HP поглощаются первыми

AT links are planning aids; only mark PASS with complete executed evidence. Do not modify original spec or reclassify requirements. Out of scope: all other stages, unrelated refactors, autonomous game control. Clarify ambiguities with the operator.
