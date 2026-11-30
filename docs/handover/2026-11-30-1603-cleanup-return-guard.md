## 2026-11-30: a dungeon cleanup never starts a trip to town (#1603)

The owner asked whether #1593's loop could happen with other objects, then
for a general guard ("do a general guard").

**Found.** The loop's shape: a dungeon cleanup removes something a
return-to-town rule counts. The Borg goes back, buys it again, and the cleanup
removes it again. #1602 closed it for healing potions only, through the
restock minimum. `borg_must_return_to_town` also returns for a supply check
(`borg_prepared::restock`):
- light and fuel;
- food;
- Phase Door;
- the per-depth cure counts, which can ask for more than the restock minimum;
- Heal and *Healing*;
- the kit restock.

The cleanups' own guards (the exploration reserve) measure these differently
from the checks, or not at all. No loop other than #1593's is recorded.

**Done.** `junk_keep_return_supplies` (compiled 0, shipped 1):
- `borg_prepared::supply_return` runs `restock`'s static checks and the kit's
  at the current depth, read only. It skips `borg_must_return_to_town`'s
  time-on-level wait and honors a deferred or held healing trip.
- Every cleanup that prices a stack by simulating its removal asks it with the
  removal in place: `borg_drop_junk`, `borg_drop_hole`, `borg_drop_slow`.
  `borg_drop_hole`'s make-way pick gets a simulation of its own.
- A stack whose removal would send the Borg home, when nothing does now, is
  skipped (`borg_junk::sends_home`). When a check already fails, the cleanups
  are unchanged.
- The healing restock's own minimum stays with `junk_keep_restock_potions`.

Unit test: `a_removal_that_would_start_a_supply_return_is_seen`. Light, food,
Phase Door and a cure potion at DL6, each taken away, start a return.

**Checked.** CI's cargo commands. The smoke suite, the native fixtures and
the replay of #1593's save are reported in the PR.

**Not checked.**
- The guard in a live loop for a supply other than healing: none is recorded.
- No zoo measurement (RULES 14).
- `borg_consume` drinks one copy of the stack the scan chose. The scan
  simulated removing the whole stack (or one copy, in `borg_drop_junk` and
  `borg_drop_slow`). Removing fewer copies never makes a count lower, so the
  guard holds for it.

## Review of #1605 at `67b6cd20`: three P2 fixes

- **Charge split.** A one-copy drop of a staff or wand left its charges in the
  simulated stack. `sends_home` now reads the traits with the engine's split
  (`charges_left`, `obj-util.c:960-979`). Test:
  `a_dropped_staff_takes_its_share_of_the_charges`.
- **Dynamic formulas.** `supply_return` now runs `restock` itself, the same
  active rule as the live decision (static checks or dynamic formulas, and the
  kit). The unit test goes through `supply_return_by` with the static checks,
  because the test binary has no engine for the formulas.
- **Full-pack spare.** `borg_drop_hole`'s early drop of an inferior spare or a
  partly used torch had no guard. The chosen spare now gets
  `removal_sends_home` (remove, read, check, restore) before it is dropped or
  stepped toward.

## Re-review of #1605 at `6d147ba0`: two P2 fixes

- **Weight cleanup.** With `town_shop_overloaded: 2` (shipped),
  `borg_drop_slow` drops `surplus_drop`'s pick before the guarded scan, and
  that picker has its own supply targets. Its pick (slot and copies) now goes
  through `removal_sends_home` first. When it would send the Borg home, the
  cleanup drops nothing this turn. The other `surplus_drop` callers are in town.
- **Preparedness mark.** `restock` set `ready_morgoth` from -1 to 0 on every
  call, including the guard's hypothetical ones. The mark stays in `restock`
  (the live decision), and the guard asks `restock_rule`, the same evaluation
  without it. Checked by inspection: a unit test of `restock_rule` would link
  the dynamic formulas, which need the engine.
