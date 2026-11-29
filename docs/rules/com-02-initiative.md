# COM-02 — Initiative, ties and surprise

- **Edition / ruleset:** D&D 5e 2014, `dnd-5e-2014`, ruleset version 1.
- **Source:** product specification §§6.1–6.2; R2, official Basic Rules 2014, [Combat](https://www.dndbeyond.com/sources/dnd/basic-rules-2014/combat), “The Order of Combat”, “Surprise”, and “Initiative”.
- **Source check:** 2026-11-29. Official 2014 text was retrieved and checked: surprise prevents movement/actions on the first turn and reactions until that turn ends; initiative is a Dexterity check; identical creatures may share one roll; order is highest to lowest and remains between rounds.
- **Interpretation:** every participant needs a recorded initiative roll before `StartEncounter`; identical pinned definitions may share a grouped roll. Equal totals require an explicit `InitiativeOrder` ruling; no hidden UUID tie-break is used. Surprise is assigned before start and expires after that participant's first turn.
- **Support:** automated for setup validation, grouped/individual rolls, tie ruling, ordering, round/turn transitions and first-turn economy suppression. Optional Stealth-vs-passive-Perception helper is not automated.
- **Handler:** `engine/planner.rs` initiative commands and `engine.rs` reducer (`InitiativeRecorded`, `EncounterStarted`, `TurnStarted`, `TurnEnded`).
- **Tests:** `crates/application/tests/combat_turns.rs`, `scripted_auto_and_manual_initiative_run_a_deterministic_two_turn_battle` and `grouped_initiative_ties_and_surprise_follow_the_2014_turn_flow`.
- **License / provenance:** rules facts from SRD 5.1 / Basic Rules 2014, CC BY 4.0 (R1/R2/R9); no closed-book text or artwork is copied. No affiliation with Wizards of the Coast is claimed.
