# DATA-01 — Ability modifier

- **Edition / ruleset:** D&D 5e 2014, `dnd-5e-2014`, ruleset version 1.
- **Source:** product specification §5.3; R1, SRD 5.1 CC edition, “Using Ability Scores”; official Basic Rules 2014, [Using Ability Scores](https://www.dndbeyond.com/sources/dnd/basic-rules-2014/using-ability-scores).
- **Source check:** 2026-11-29. The official Basic Rules page was retrieved and its 2014 Ability Scores and Modifiers rules were checked. The exact arithmetic expression is specified by product specification §5.3.
- **Interpretation:** `floor((score - 10) / 2)`. Negative odd differences round toward negative infinity, not toward zero. Base and effective scores are separate inputs; this function does not apply effects.
- **Support:** automated for this arithmetic only. It does not claim automated ability-score modification, checks, saves, or attacks.
- **Handler:** `encounter_forge_domain::AbilityScores::modifier` in `crates/domain/src/creature.rs`; signed intermediate arithmetic uses `i32` and `div_euclid(2)`.
- **Tests:** `crates/domain/src/lib.rs`, `ability_modifier_rounds_negative_values_down`, including 7/8/9/10/11 and the minimum `i16` score.
- **License / provenance:** rules facts from SRD 5.1, CC BY 4.0 (R1/R9); no closed-book text or artwork is copied. Wizards of the Coast attribution remains required for distributed SRD material; no affiliation is claimed.
