# S5-002: Durable history, imports and recovery

Status: proposed task scope, not an approved implementation plan. Source of truth: ../../spec/product-spec.md.

## Prerequisites
S5-001

## Source sections
13.2–13.4, 14.1–14.5, 15.2

Requirement references: ARCH-02, ARCH-04, STORE-01, STORE-02, STORE-03, STORE-04, NFR-02. Read all applicable source text, including unnamed obligations.

## Scope
Transactional journal/receipts, branches, snapshots, persisted decisions, undo/redo, backup/export/import and safe limits; inspect actual §14 requirements.

## Task gates (proposed)
- Crash after ACK and pending reopen, same rolls redo, corrupt/unsafe import rejection, migration/backup evidence.

## Linked original acceptance scenarios
- AT-27 (P0): Save/close/reopen в окне реакции — Тот же pending ID, состояние, не повторяется расход
- AT-28 (P0): Undo/redo после критической атаки и реакции — Восстановление состояния и тех же граней; новая команда создаёт ветку
- AT-29 (P0): Повтор command ID, устаревшая revision — Нет двойного эффекта; stale команда отклонена
- AT-32 (P0): Импорт zip traversal, повреждённый JSON и огромная текстура — Без исполнения/выхода из sandbox, ясная ошибка
- AT-33 (P0): Прерывание процесса после ACK — Последний подтверждённый batch и pending state восстановлены

AT links are planning aids; only mark PASS with complete executed evidence. Do not modify original spec or reclassify requirements. Out of scope: all other stages, unrelated refactors, autonomous game control. Clarify ambiguities with the operator.
