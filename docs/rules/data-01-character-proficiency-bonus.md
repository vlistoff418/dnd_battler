# DATA-01 — Character proficiency bonus

- **Edition / ruleset:** D&D 5e 2014, `dnd-5e-2014`, ruleset version 1.
- **Source:** product specification §5.3; R1/R5, SRD 5.1 and Basic Rules 2014, [Step-by-Step Characters](https://www.dndbeyond.com/sources/dnd/basic-rules-2014/step-by-step-characters), [Classes](https://www.dndbeyond.com/sources/dnd/basic-rules-2014/classes), and [Using Ability Scores](https://www.dndbeyond.com/sources/dnd/basic-rules-2014/using-ability-scores).
- **Source check:** 2026-11-29. Official 2014 class tables were retrieved and checked at levels 1/4/5/8/9/12/13/16/17/20; the proficiency rules confirm level-based PB and no repeated addition to one roll/number.
- **Interpretation:** sum class levels and require a total character level of 1–20. PB is +2 at 1–4, +3 at 5–8, +4 at 9–12, +5 at 13–16, and +6 at 17–20. Monster CR-derived PB is not automated here; monster fixed/override data remains explicit.
- **Support:** automated only for total-level validation and the character PB lookup. Multiclass prerequisites and progression choices are not inferred.
- **Handler:** `CharacterProfile::total_level` and `CharacterProfile::proficiency_bonus` in `crates/domain/src/creature.rs`.
- **Tests:** `crates/domain/src/lib.rs`, `character_proficiency_uses_total_level_and_checks_bounds`, covering every boundary and invalid zero/over-20 totals.
- **License / provenance:** rules facts from SRD 5.1, CC BY 4.0 (R1/R9); no closed-book text or artwork is copied. No affiliation with Wizards of the Coast is claimed.
