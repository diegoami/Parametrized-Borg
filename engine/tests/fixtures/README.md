# Native P1 tier regression fixture

`warrior-level5.build` is an actual Human Warrior level-5 observation from
seed 101, captured at engine turn 18057. It has native maximum HP 72 and the
observed physical inventory, including awareness flags and consumed light fuel.
The real source recipe and final clean-build provenance are retained by
borg-cemetery's `synthetic/p1-warrior/` catalog at its milestone pin.

This is a declarative tier projection, not a save or a claim of a typical kit.
Tests require capture on/off play parity and independently check its bytes and
native HP calculation. The source health (58/72) is recorded as provenance;
synthetic application explicitly starts healed (72/72).

# Town arrival unload fixture (#1473)

`arrival-supply-surplus.build` is `warrior-level5.build` with Strength 8,
5,000 gold and the consumables of the CL13 Mage in borg-cemetery's
`incidents/2026-11-29-mage-town-recall-churn` (10 Word of Recall, 16 Cure
Light, 11 Cure Serious and 9 Cure Critical Wounds, 18 Phase Door, 2 Remove
Hunger), plus the three spare Books of Magic Spells and the Staff of Detect
Evil that the Mage's planner sold. Only its worn gear, food and torches come
from the observed record; it is a constructed scenario, not an observation.
`test_town_arrival_unload.py` rewrites its Strength for the encumbered (5)
and no-safe-fit (3) cases.
