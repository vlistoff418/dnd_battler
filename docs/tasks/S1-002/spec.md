# S1-002: Dice, initiative and turn machine

Status: proposed task scope, not an approved implementation plan. Source of truth: ../../spec/product-spec.md.

## Prerequisites
S1-001

## Source sections
6.1–6.6, 7.1–7.3, 13.3–13.4

Requirement references: COM-01, COM-02, COM-03, COM-05, COM-06, ROLL-01, ROLL-02, ROLL-03, ARCH-04. Read all applicable source text, including unnamed obligations.

## Scope
Implement scripted/auto/manual inputs, initiative, turn lifecycle, resource economy, typed pending roll/decision and replay; simple headless battle.

## Task gates (proposed)
- Deterministic fixture reproduces same events/hash; actual tests of initiative, roll policy and reaction refresh.

## Linked original acceptance scenarios
- AT-03 (P0): Ничья инициативы, группа монстров, surprised — Выбранный порядок стабилен; отдельные ходы; реакции surprised после первого хода
- AT-06 (P0): Преимущество + два источника помехи — Обычный d20; натуральные 1/20 атак отличаются от saves
- AT-07 (P0): ManualTotal 17 при бонусе +5 — Итог остаётся 17; при неизвестной натуральной грани запрашивается уточнение
- AT-10 (P0): Реакция использована в чужом ходе — Не восстанавливается в начале раунда, только в начале своего хода
- AT-31 (P0): Прочитать legal actions/targets без GUI — Достаточно данных для выбора намерения; ядро отклоняет незаконную команду независимо от источника

AT links are planning aids; only mark PASS with complete executed evidence. Do not modify original spec or reclassify requirements. Out of scope: all other stages, unrelated refactors, autonomous game control. Clarify ambiguities with the operator.
