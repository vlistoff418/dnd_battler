# S2-003: Vertical UI and basic persistence

Status: proposed task scope, not an approved implementation plan. Source of truth: ../../spec/product-spec.md.

## Prerequisites
S2-002

## Source sections
3.1–3.4, 4.1, 13.6, 14.1, 14.3, 15.3

Requirement references: UI-01, UI-02, UI-03, UI-04, UI-05, UI-06, UI-07, UI-08, ARCH-06, STORE-01, STORE-03. Read all applicable source text, including unnamed obligations.

## Scope
Setup and combat views, tokens, initiative/actions, drag preview, roll dialogs, log; save/reopen one round via gateway. RU/EN and accessibility basic path.

## Task gates (proposed)
- Same headless/UI fixture events/hash; save/reopen and native smoke; no duplicate JS rules.

## Linked original acceptance scenarios
- AT-01 (P0): Импорт карты, калибровка, 2×2 токен, zoom — 5 ft сохраняются; footprint и snap не зависят от zoom
- AT-07 (P0): ManualTotal 17 при бонусе +5 — Итог остаётся 17; при неизвестной натуральной грани запрашивается уточнение
- AT-30 (P0): Headless и UI исполняют один fixture — Одинаковые факты и canonical state hash
- AT-35 (P0): UI без сети, keyboard navigation, zoom 200% — Основные сценарии доступны, нет обязательного облака

AT links are planning aids; only mark PASS with complete executed evidence. Do not modify original spec or reclassify requirements. Out of scope: all other stages, unrelated refactors, autonomous game control. Clarify ambiguities with the operator.
