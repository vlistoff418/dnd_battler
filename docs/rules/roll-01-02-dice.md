# ROLL-01/ROLL-02 — Dice policies and d20 resolution

- **Edition / ruleset:** D&D 5e 2014, `dnd-5e-2014`, ruleset version 1.
- **Source:** product specification §§7.1–7.3; R2, official Basic Rules 2014, [Combat](https://www.dndbeyond.com/sources/dnd/basic-rules-2014/combat), attack-roll critical hit and advantage/disadvantage rules; [Using Ability Scores](https://www.dndbeyond.com/sources/dnd/basic-rules-2014/using-ability-scores), checks and modifiers.
- **Source check:** 2026-11-29. Official 2014 combat text was retrieved and checked for natural 20 critical hits, advantage/disadvantage selection and d20 checks; the exact input modes and bounds are specified by product specification §7.
- **Interpretation:** `Auto`, `ManualFaces`, `ManualTotal` and test `Scripted` are explicit methods. Auto uses only an injected `DiceProvider`; replay never rerolls. Manual faces are validated by group/count/sides; advantage selects max, disadvantage min. ManualTotal is authoritative and modifiers are not added again. Missing natural d20 data requires a face or confirmed ruling. Natural 1/20 automatic outcomes apply to attack rolls only, not ordinary checks/saves.
- **Support:** automated for typed groups/modifiers, policy selection with per-request manual override, recorded faces/method/outcome and replay. Reroll/min/max effect nodes are not implemented until a concrete rule needs them.
- **Handler:** `crates/combat-engine/src/dice.rs`; gateway policy in `crates/application/src/combat/dice_policy.rs`.
- **Tests:** `crates/application/tests/combat_turns.rs`, `roll_policy_advantage_manual_total_and_natural_face_rules_are_explicit` and `invalid_faces_pending_end_turn_and_reaction_spend_are_rejected_without_mutation`.
- **License / provenance:** rules facts from SRD 5.1 / Basic Rules 2014, CC BY 4.0 (R1/R2/R9); no closed-book text or artwork is copied. No affiliation with Wizards of the Coast is claimed.
