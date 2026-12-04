## 2026-12-03: Keep ammunition before a launcher is found; drop it first when space is needed (#1728)

P8, a fix from the Rogue death of borg-zoo run 47013395228 (#756, Track P
`d6a9412c`, borg-cemetery#213). Owner, 2026-12-03: keep the ammunition, "but
then we would have to make sure that he does dump them first when he still has
not found the weapon and he needs the space". Based on `track-p` at `d6a9412c`.

## Done

- `junk_keep_unlaunched_ammo` (count, shipped 40, 0 = the dump before #1728;
  RULES 28). While no launcher is wielded (`BI_AMMO_TVAL` unset),
  `borg_dump_quiver` keeps up to that many shots, arrows and bolts:
  - uncursed and not known to be negatively enchanted;
  - whole stacks, because a dump inscribes the whole stack (#1652);
  - throwable ones first (`THROWING`: every shot), then by quiver position.

  40 is one quiver allocation (`carry-cap:quiver-slot-size`).
- **First to go** (`borg_junk::unlaunched_ammo_drop`, through `drop_surplus`,
  inscribed `borg ignore surplus`, so it is not picked up again, #1626). The
  last kept stack goes first:
  - **dungeon, full pack:** `borg_drop_hole`, right after an empty lantern
    shell. It takes a stack whose drop frees a slot (`quiver_frees_slot`).
    When kept stacks free one only together (19 pebbles and 12 arrows in one
    allocation), the last kept stack goes first and the next thinks drop the
    rest (`unlaunched_slot_drop`, review of #1733);
  - **dungeon, weight:** `surplus_drop` once the load is past the slack. That
    covers the slowed drop and the town's departure trim. The legacy slowed
    drop also takes it first;
  - **town, weight:** the arrival unload, before the unvalued copies and the
    planner's own disposals;
  - **town, a pack slot:** `allocation_trim` gives the stack up first to a
    purchase that has no slot. `LivePlan::slot_value` is now computed while
    kept stacks exist.
- **Take flow:** with no launcher, it does not go to a pile of ammunition
  that the keep pass would not keep once picked up (`unlaunched_take_full`,
  reviews of #1733). `unlaunched_pile_kept` plays the pickup with the pile's
  seen count. The pile joins a plain stack of its kind, or else takes its
  place in the engine's quiver order (`player-calcs.c:earlier_object`:
  decreasing tval, then increasing sval). Unknown enchantment counts as none.
  So a pile that comes first may displace kept arrows (the dump then takes
  them), and a pile that does not fit beside the kept throwables is passed.
  Past one quiver stack (40, `object_mergeable`), the pile fills the matching
  stack and the rest starts a stack of its own (`object_absorb_partial`). The
  walk is worth it when any copy of the pile lands in a kept stack.
- **Thrown** (`attack_throw_unlaunched_ammo`, shipped 1; owner, 2026-12-03:
  "add it to the possible attacks"). Each kept quiver stack is a throw
  candidate of `borg_attack_aux_object`, beside the surplus weapons and the
  junk potions, and is rated the same way:
  - the engine's thrown damage, with the THROWING multiplier for a shot. A
    Rounded Pebble does about 3 a hit;
  - the throwing skill's hit chance and the native range.

  The throw keys are `v`, `|` and the quiver digit. The throw prompt's
  reaction (`borg_messages_react`) no longer answers `/` when the next queued
  key is `|`. With nothing in the pack or the equipment, `/` rang the bell
  (`ui-object.c:963-975`), which flushed the throw (review of #1733). The pebbles are not a
  ranged means for the caution (`ranged_means`), so the stair-walk and Recall
  choices are unchanged.
- **With a launcher:** the dump is unchanged. The pebbles become a sling's
  ordinary ammunition; any other ammunition is dumped as before.
- Setting rows in `params.rs`, `harness/pborg.yaml` (40 and 1),
  `harness/pborg-legacy-defaults.yaml` (0 and 0), and docs/CALIBRATION.md, "Keep
  ammunition before a launcher is found".

## Found

- **Before this change, the quiver dump was the only path that threw the
  pebbles away.**
  - The town planner never sells, stores or drops a quivered stack. Its kit is
    the pack's (`borg_town_shadow::kit_of`).
  - The supply drops give non-matching ammunition no rows
    (`borg_town_capability::discard_copies`).
  - The legacy junk passes are off in town.
- **No kind is excluded for a class.** Every class can wield every launcher;
  class.txt sets only the starting kit. So the issue's "a launcher kind its
  class never uses" matches nothing in 4.2.
- **The direct hook in `borg_drop_slow` is dead as shipped.** With
  `town_shop_overloaded = 2`, the unload branch returns first through
  `surplus_drop`, which carries the hook. The direct hook covers the setting
  at 0.

## Checked

- CI's checks pass: `cargo fmt --check -p borg-reborn-rs`, `cargo clippy
  --workspace --all-targets -D warnings`, `cargo test --workspace --exclude
  borg-core`, and `cargo test --release -p borg-core` (1,339 passed).
- `check-param-citations.py` and `borg-core-vendor.py check` pass.
- Unit test `unlaunched_ammunition_keeps_whole_stacks_throwable_first`
  (`borg_junk`).
- Native fixture `CursedSparesTest.test_unlaunched_ammo_is_kept_then_dropped_first`
  passes at 40 and at 0. The game is the `test-cursed-spares` build. The
  fixture covers four cases:
  - no launcher: 40 keeps the pebbles, 0 dumps them;
  - a sling: they are its ammunition;
  - a bow: they go;
  - a full pack at 40: they are the first drop, whole and inscribed.
- **Smoke** (rustc 1.100.1, the zoo's): 4/4 games identical to
  `smoke-borg-rs`, so the reference is not re-recorded. No smoke game carries
  ammunition without a launcher.
- **The named case, replayed from birth on this build** (rustc 1.100.1). This
  is one game, a sanity check and not a measurement. Rogue 997402916,
  Half-Troll, shipped settings, 100,000 turns:
  - **Setting 0:** the zoo game exactly. It dumps the 19 pebbles at 6,836,
    wields the Sling of Power at 9,513, and dies to the floating eye at 14,659
    (6,228 keys).
  - **Setting 40:** it keeps the 19 pebbles at 6,835. They are still in the
    quiver through its town visits, and it wields a Sling at 21,917. The game
    diverges after 6,835, so the turn-9,502 Sling of Power never appears. From
    25,062 it fires the pebbles, and it picks up more. At 34,885 it wields a
    Sling of Power (x2) (+7,+18). Alive at the cap, CL6. None of the "first to
    go" drops fired in this game.
- **The named case with throwing on** (the second commit; rustc 1.100.1, one
  game, not a measurement). With `attack_throw_unlaunched_ammo` 0 the game is
  identical, key for key, to the setting-40 arm above. With 1:
  - it throws pebbles 42 times, the first at turn 6,956 (a white worm mass at
    3 grids), and picks the thrown pebbles up again (19 again at 7,006);
  - at 59,148, arriving in town, the arrival unload drops its 40 pebbles
    first to shed weight;
  - it finds no sling in this game, picks up 23 pebbles (+3,+2) later, and is
    alive at the 100,000-turn cap at CL6.
- **Native throw test:** `JunkConsumablesTest.test_unlaunched_pebbles_are_thrown`.
  A Warrior with no launcher throws a pebble from quiver slot 0 at a mouse 5
  grids away and has 18 left. With `attack_throw_unlaunched_ammo` 0 it does
  not throw. The rest of the junk-consumables suite (16 tests) still passes.
- **Seeded-game tests pinned** (CI failed them on the first push). The tests
  are `StairHandoffTest.test_desperate_fallback_makes_way_for_recall` and the
  two seeded cases of `test_stranded_no_upstair.py` (seed 321's Rogue, seed
  325's Mage). They replay games found before this change, and keeping or
  throwing pebbles plays those games differently. They now pin both new
  settings at 0, as `PINNED_TOWN_SETTINGS` already does for later changes.
  With rustc 1.100.1 (CI's), CI's two engine test sets both pass locally:
  `.github/scripts/test-engine.sh` and `--fixtures`.
- **Review of #1733 (Codex), three findings, all fixed:**
  - throw prompt: `test_unlaunched_pebbles_are_thrown_with_nothing_else_carried`
    (a Warrior with no equipment and an empty pack, 19 pebbles in the quiver).
    It fails on the build before the fix (the bell, then a second throw) and
    passes after;
  - shared allocation: a unit case in
    `unlaunched_ammunition_keeps_whole_stacks_throwable_first`, and the
    native fixture's full pack with 19 pebbles and 12 arrows, where the
    arrows go first. The town's allocation trim reads the same function;
  - take flow: the native fixture checks that 40 kept arrows do not stop a
    walk to pebbles, and that 40 kept pebbles stop both kinds.
- **Second Codex re-review, at `89318d35`, one finding (P3), fixed:** at the
  cap, any throwable pile was admitted while a kept stack was not
  throwable. Behind 20 kept pebbles, 25 Iron Shots do not fit, so the dump
  dropped them whole. The take flow now plays the pickup (above). A unit
  case and the native fixture cover the reviewer's example: with 20 arrows and
  20 pebbles, 25 Iron Shots are passed and 15 are taken. This rule also
  applies below the cap: a pile too big to keep is no longer walked to.
- **Third Codex re-review, at `bb08b351`, one finding (P3), fixed:** the
  estimate treated 20 kept pebbles plus a pile of 21 as one stack of 41 and
  passed the pile. The engine fills the stack to 40 and leaves 1 apart, so
  the 20 that joined are kept. The estimate now plays that partial combine.
  The unit case and the native fixture take 21 pebbles; with 40 pebbles kept,
  a pile of 5 is still passed (no copy of it would be kept).
- **Rerun after the take-flow fixes** (rustc 1.100.1): smoke 4/4 identical
  to `smoke-borg-rs` on a build from `e6a7d9c4`; the 21 targeted native tests
  and both engine test sets pass on `aa2965f3`.
- **After merging `track-p` (#1725) and the review fixes** (rustc 1.100.1,
  built from `f4773682`): CI's cargo checks pass (1,343 borg-core tests), smoke
  4/4 identical to `smoke-borg-rs` (not re-recorded), and both engine test sets
  pass (`.github/scripts/test-engine.sh`, 9; `--fixtures`, 11). The
  `test-cursed-spares` and `test-junk-consumables` suites pass (21).
- **Not checked:** the town hooks (the arrival unload and the allocation trim)
  have no native case; they reuse `drop_surplus` and the existing
  `DROP_SURPLUS` action.

## Left, and for the owner

- Not measured (RULES 14). The cap (40) is a hypothesis.
- The cap counts whole stacks. A single stack larger than the cap is dumped
  whole. A quiver slot holds at most 40, so this never happens at the shipped
  value.
- **For the owner:** thrown pebbles do not count as a ranged means for the
  caution. Counting them would change the stair walk and the Recall choices on
  a 3-damage missile. Say if you want them counted.
