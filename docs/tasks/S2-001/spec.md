# S2-001: Map, footprints and movement

Status: proposed task scope, not an approved implementation plan. Source of truth: ../../spec/product-spec.md.

## Prerequisites
S1-002

## Source sections
4.1–4.6, 3.4

Requirement references: MAP-01, MAP-02…06, MAP-07, MAP-08, UI-01, UI-03, UI-04. Read all applicable source text, including unnamed obligations.

## Scope
Implement grid/calibration, A*/Dijkstra, terrain, footprint, movement legality, pure preview and conservative cover. Reaction interruption final integration S3.

## Task gates (proposed)
- Geometry and movement tests; UI portions verified in S2-003; no fabricated visibility.

## Linked original acceptance scenarios
- AT-01 (P0): Импорт карты, калибровка, 2×2 токен, zoom — 5 ft сохраняются; footprint и snap не зависят от zoom
- AT-04 (P0): 30 ft движения, сложная местность и диагональ — Стоимость по профилю; нельзя превысить бюджет; Dash корректно добавляет движение
- AT-39 (P0): Неоднозначная видимость/укрытие — Не ложный точный ответ; запрос ведущему с причиной

AT links are planning aids; only mark PASS with complete executed evidence. Do not modify original spec or reclassify requirements. Out of scope: all other stages, unrelated refactors, autonomous game control. Clarify ambiguities with the operator.
