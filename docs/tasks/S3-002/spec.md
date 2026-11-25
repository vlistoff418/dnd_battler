# S3-002: Reactions and interruptible resolution

Status: proposed task scope, not an approved implementation plan. Source of truth: ../../spec/product-spec.md.

## Prerequisites
S3-001

## Source sections
4.4, 6.6, 7.3, 13.4

Requirement references: COM-06, ROLL-03, ARCH-04, MAP-02…06. Read all applicable source text, including unnamed obligations.

## Scope
Typed reaction windows, OA movement interruption, actor vs active turn, guard/revalidate and safe stack; persistence full recovery later S5.

## Task gates (proposed)
- Test before-step reaction, death stops path, disengage, duplicate/stale decision.

## Linked original acceptance scenarios
- AT-05 (P0): Opportunity attack при выходе из reach — Окно до шага; при смерти дальнейшее движение прекращается; Disengage исключает обычную OA
- AT-10 (P0): Реакция использована в чужом ходе — Не восстанавливается в начале раунда, только в начале своего хода
- AT-27 (P0): Save/close/reopen в окне реакции — Тот же pending ID, состояние, не повторяется расход

AT links are planning aids; only mark PASS with complete executed evidence. Do not modify original spec or reclassify requirements. Out of scope: all other stages, unrelated refactors, autonomous game control. Clarify ambiguities with the operator.
