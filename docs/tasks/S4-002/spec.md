# S4-002: Spell model, targeting and AoE

Status: proposed task scope, not an approved implementation plan. Source of truth: ../../spec/product-spec.md.

## Prerequisites
S4-001

## Source sections
9.1–9.4, 9.6–9.7, 7.3

Requirement references: SPELL-01, SPELL-02, SPELL-03, SPELL-04. Read all applicable source text, including unnamed obligations.

## Scope
Implement limited typed IR, spell sources/slots, casting ledger 2014, targeting and shared AoE damage; supported starter effects, rule records.

## Task gates (proposed)
- Both bonus-spell orders, shared roll per target, no double footprint hit, source and support evidence.

## Linked original acceptance scenarios
- AT-15 (P0): Fireball по 3 целям, один save успешен, другая с сопротивлением — Один общий бросок; разные последствия; нет двойного попадания большой цели
- AT-18 (P0): Healing Word и Fireball в обоих порядках на одном ходе — Несовместимая последовательность блокируется; cantrip 1 action разрешён
- AT-19 (P0): Два action spells через Action Surge без bonus spell — Допустимо при остальных условиях редакции 2014

AT links are planning aids; only mark PASS with complete executed evidence. Do not modify original spec or reclassify requirements. Out of scope: all other stages, unrelated refactors, autonomous game control. Clarify ambiguities with the operator.
