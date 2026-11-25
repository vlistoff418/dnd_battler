# Roadmap S0–S7

Предложенная декомпозиция §17 без сроков. Зависимости проверяются по actual evidence. Этапы S7 — эпики, их нужно разбить перед выполнением. Не запускать всю цепочку одной командой. P0/P1 определяет исходное ТЗ, а не эта таблица. AT может связывать несколько задач; частичная работа не означает PASS.

| Задача | Назначение | Зависимости |
|---|---|---|
| S0-001 | Compatibility spike and toolchain bootstrap | — |
| S1-001 | Domain and versioned command contracts | S0-001 |
| S1-002 | Dice, initiative and turn machine | S1-001 |
| S2-001 | Map, footprints and movement | S1-002 |
| S2-002 | Profile, weapon attack and basic damage | S1-002, S2-001 |
| S2-003 | Vertical UI and basic persistence | S2-002 |
| S3-001 | Attack sequences and action economy | S2-003 |
| S3-002 | Reactions and interruptible resolution | S3-001 |
| S3-003 | Damage, life state and conditions | S3-002 |
| S4-001 | Resource model and class basics | S3-003 |
| S4-002 | Spell model, targeting and AoE | S4-001 |
| S4-003 | Concentration, reaction spells and starter effects | S4-002 |
| S5-001 | Monster resources and catalog validation | S4-003 |
| S5-002 | Durable history, imports and recovery | S5-001 |
| S6-001 | MVP acceptance and Windows packaging | S5-002 |
| S7-001 | P1 rules, classes and spell breadth | S6-001 |
| S7-002 | P1 map, UX, data and OS support | S6-001 |
| S7-003 | Release 1.0 audit | S7-001, S7-002 |

Начать: `/analyze S0-001`. Этапы S1–S6 требуют закрытия предыдущих зависимостей. S7 планировать отдельными задачами.
