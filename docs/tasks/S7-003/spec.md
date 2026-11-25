# S7-003: Release 1.0 audit

Status: proposed task scope, not an approved implementation plan. Source of truth: ../../spec/product-spec.md.

## Prerequisites
S7-001, S7-002

## Source sections
1.2, 15–18

Requirement references: QA-01, NFR-04. Read all applicable source text, including unnamed obligations.

## Scope
Audit all named and unnamed P0/P1 requirements, regression matrix, licensing, security, release packages. Do not implement future autonomous controller or P2.

## Task gates (proposed)
- All P0 and applicable P1 criteria verified or explicit agreed P1 exceptions; current release evidence and no hidden unsupported automation.

## Linked original acceptance scenarios
- AT-01 (P0): Импорт карты, калибровка, 2×2 токен, zoom — 5 ft сохраняются; footprint и snap не зависят от zoom
- AT-02 (P0): Два гоблина из одного шаблона — Урон/ресурс одного не меняет второго и каталог
- AT-03 (P0): Ничья инициативы, группа монстров, surprised — Выбранный порядок стабилен; отдельные ходы; реакции surprised после первого хода
- AT-04 (P0): 30 ft движения, сложная местность и диагональ — Стоимость по профилю; нельзя превысить бюджет; Dash корректно добавляет движение
- AT-05 (P0): Opportunity attack при выходе из reach — Окно до шага; при смерти дальнейшее движение прекращается; Disengage исключает обычную OA
- AT-06 (P0): Преимущество + два источника помехи — Обычный d20; натуральные 1/20 атак отличаются от saves
- AT-07 (P0): ManualTotal 17 при бонусе +5 — Итог остаётся 17; при неизвестной натуральной грани запрашивается уточнение
- AT-08 (P0): Два типа урона, resistance, temp HP — Защита по типам, корректное округление, temp HP поглощаются первыми
- AT-09 (P0): Extra Attack, Action Surge, bonus action — Несколько атак не превращаются в лишние actions; только одна bonus
- AT-10 (P0): Реакция использована в чужом ходе — Не восстанавливается в начале раунда, только в начале своего хода
- AT-11 (P0): Multiattack с разными атаками — Правильные шаги; OA только одна атака
- AT-12 (P0): Recharge 5–6, scripted 4 затем 6 — Сначала недоступно, затем восстановлено
- AT-13 (P0): Legendary action cost 2 и остаток 1 — Нет повторной дорогой опции; восстановление в свой ход; не расход reaction
- AT-14 (P0): Legendary Resistance после провала — Успех без переброса; ресурс уменьшается на 1
- AT-15 (P0): Fireball по 3 целям, один save успешен, другая с сопротивлением — Один общий бросок; разные последствия; нет двойного попадания большой цели
- AT-16 (P0): Shield при обычном попадании — Реакция изменяет AC до урона; натуральный 20 остаётся попаданием
- AT-17 (P0): Потеря концентрации после урона — DC max(10, half damage), зависимые эффекты удалены
- AT-18 (P0): Healing Word и Fireball в обоих порядках на одном ходе — Несовместимая последовательность блокируется; cantrip 1 action разрешён
- AT-19 (P0): Два action spells через Action Surge без bonus spell — Допустимо при остальных условиях редакции 2014
- AT-20 (P1): Ready spell, потеря концентрации до выпуска — Слот уже потрачен, эффекта нет
- AT-21 (P0): Death saves: natural 1, natural 20, критический урон при 0 HP — Два провала, 1 HP, два провала соответственно в независимых случаях
- AT-22 (P1): Слоты Ranger 4/Wizard 3 и отдельный Warlock — 4/3/2 обычных при данном caster level; pact pool отдельно; нет автознания заклинаний 3 уровня
- AT-23 (P0): Sneak Attack на своём и чужом ходе при условиях — Разрешён один раз на каждый turn ID, не один раз на раунд
- AT-24 (P1): Grapple/shove 2014 — Состязание; ничья не меняет состояние; размер ограничен
- AT-25 (P0): Два независимых источника Poisoned — Истечение одного не снимает второй
- AT-26 (P1): Haste extra action — Запрещён Fireball через ограниченный grant; разрешена одна weapon attack
- AT-27 (P0): Save/close/reopen в окне реакции — Тот же pending ID, состояние, не повторяется расход
- AT-28 (P0): Undo/redo после критической атаки и реакции — Восстановление состояния и тех же граней; новая команда создаёт ветку
- AT-29 (P0): Повтор command ID, устаревшая revision — Нет двойного эффекта; stale команда отклонена
- AT-30 (P0): Headless и UI исполняют один fixture — Одинаковые факты и canonical state hash
- AT-31 (P0): Прочитать legal actions/targets без GUI — Достаточно данных для выбора намерения; ядро отклоняет незаконную команду независимо от источника
- AT-32 (P0): Импорт zip traversal, повреждённый JSON и огромная текстура — Без исполнения/выхода из sandbox, ясная ошибка
- AT-33 (P0): Прерывание процесса после ACK — Последний подтверждённый batch и pending state восстановлены
- AT-34 (P1): Пример из §15.1 — Измерены и задокументированы frame time, latency, memory; выполнены согласованные budgets
- AT-35 (P0): UI без сети, keyboard navigation, zoom 200% — Основные сценарии доступны, нет обязательного облака
- AT-36 (P0): Неподдерживаемая способность — Явный assisted/manual статус, управляемый ruling, запись источника
- AT-37 (P1): Постоянная зона, вход/начало хода и большая цель — Триггеры по тексту, отсутствие дубликатов
- AT-38 (P1): Вложенный Counterspell — Корректные окна реакций, ресурсы и возврат к исходному разрешению
- AT-39 (P0): Неоднозначная видимость/укрытие — Не ложный точный ответ; запрос ведущему с причиной
- AT-40 (P1): Изменение версии шаблона и rules pack — Старая сцена сохраняет прежнюю механику и корректно открывается

AT links are planning aids; only mark PASS with complete executed evidence. Do not modify original spec or reclassify requirements. Out of scope: all other stages, unrelated refactors, autonomous game control. Clarify ambiguities with the operator.
