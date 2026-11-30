## 2026-11-30: cornered boost no longer recasts sub-level Heroism (#883)

The owner pointed at #883: priests caught casting Heroism again and again at
full HP. Two live cases: Dunadan Priest 399497898 (CL6, five casts, SP 11 to
1, "Hard breeder fight") and Half-Elf Priest `Borg261130012454` (CL16, 45
attempts, "Phase rule boost", borg-cemetery#185).

**Found.** The priest's Heroism sets HERO only from CL20 (Paladin CL15):
its duration is `B+dS` with `B = S = PLAYER_LEVEL - 19` (`- 14`),
`lib/gamedata/class.txt:767-777, 1293-1303`. Below that it heals 10 HP and
cures fear. `cornered_boost` (`borg-core/src/borg_caution.rs`) queued
`Boost::Heroism` while `!temp.hero`, so it cast every think. All three
callers go through it: "Cornered", "Hard breeder fight" and the Phase Door
fallback "Phase rule boost" (`borg_escape.rs`, `phase_rule_act`). The other
Heroism callers (`borg_defend_aux_hero`, the perm prep, the stairs prep)
already gate on `borg_heroism_level`; `cornered_boost` was the one that did
not.

**Done.** In `cornered_boost` the Heroism spell is a boost only at
`CL >= borg_heroism_level` (`heroism_spell_boosts`, unit-tested); the potion
is unchanged. The spell is added last to the fear cure (after the potions and
the mushroom), since it cures fear at any level and fear then clears, so it
cannot loop.

**Checked.** fmt, clippy, `cargo test --workspace --exclude borg-core`,
`cargo test --release -p borg-core` (1175 passed). Smoke on the default
(borg-rs) core: 4 of 4 identical to `smoke-borg-rs`, so no re-record; the
smoke priest is CL3 and never reached a cornered boost.

**Not checked.** Neither live case was replayed with the fix; the zoo has not
measured it. The CL16 case's other half, retreat and rest returning the
priest to the same unchanged doorway (danger 136, 100 of it regional fear),
is not addressed here: without Heroism to spend the mana on, whether it still
oscillates is unknown. That is left for a new issue.
