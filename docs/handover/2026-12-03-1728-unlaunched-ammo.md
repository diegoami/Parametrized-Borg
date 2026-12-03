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
    shell. It takes only a stack whose drop frees a slot (`quiver_frees_slot`);
  - **dungeon, weight:** `surplus_drop` once the load is past the slack. That
    covers the slowed drop and the town's departure trim. The legacy slowed
    drop also takes it first;
  - **town, weight:** the arrival unload, before the unvalued copies and the
    planner's own disposals;
  - **town, a pack slot:** `allocation_trim` gives the stack up first to a
    purchase that has no slot. `LivePlan::slot_value` is now computed while
    kept stacks exist.
- **Take flow:** it does not go to more ammunition while the kept copies are
  at the cap.
- **With a launcher:** the dump is unchanged. The pebbles become a sling's
  ordinary ammunition; any other ammunition is dumped as before.
- Setting row in `params.rs`, `harness/pborg.yaml` (40),
  `harness/pborg-legacy-defaults.yaml` (0), and docs/CALIBRATION.md, "Keep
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
- **Not checked:** the town hooks (the arrival unload and the allocation trim)
  have no native case; they reuse `drop_surplus` and the existing
  `DROP_SURPLUS` action.

## Left, and for the owner

- Not measured (RULES 14). The cap (40) is a hypothesis.
- The cap counts whole stacks. A single stack larger than the cap is dumped
  whole. A quiver slot holds at most 40, so this never happens at the shipped
  value.
- **For the owner:** the kept ammunition is never thrown. The throw attack
  (`borg_fight_attack`) scans the pack slots only, and quivered shots are not
  in the pack. Throwing pebbles before a sling is found would be a new
  capability (P9), not part of this fix. Should it be filed?
