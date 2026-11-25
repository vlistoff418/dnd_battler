# S1-001: Domain and versioned command contracts

Status: proposed task scope, not an approved implementation plan. Source of truth: ../../spec/product-spec.md.

## Prerequisites
S0-001

## Source sections
5.1–5.3, 6.1, 12.3, 13.1–13.5

Requirement references: DATA-01, COM-01, ARCH-01, ARCH-02, ARCH-03, ARCH-04, ARCH-05. Read all applicable source text, including unnamed obligations.

## Scope
Build headless domain, versioned definitions/instances, commands/events, revision and idempotency, explicit ports and continuation types. Establish architecture boundaries early.

## Task gates (proposed)
- Headless core compiles independently of Tauri; tests show accepted/rejected/duplicate/stale semantics; named ATs may be partial until later integration.

## Linked original acceptance scenarios
- AT-02 (P0): Два гоблина из одного шаблона — Урон/ресурс одного не меняет второго и каталог
- AT-29 (P0): Повтор command ID, устаревшая revision — Нет двойного эффекта; stale команда отклонена
- AT-31 (P0): Прочитать legal actions/targets без GUI — Достаточно данных для выбора намерения; ядро отклоняет незаконную команду независимо от источника

AT links are planning aids; only mark PASS with complete executed evidence. Do not modify original spec or reclassify requirements. Out of scope: all other stages, unrelated refactors, autonomous game control. Clarify ambiguities with the operator.
