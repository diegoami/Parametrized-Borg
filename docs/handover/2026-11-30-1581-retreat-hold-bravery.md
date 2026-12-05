## 2026-11-30: a bravery boost no longer reopens a held retreat grid (#1581)

The owner asked for the fix to #1581 (the CL16 Priest `Borg261130012454`
going back through the same doorway after every rest, borg-cemetery#185),
with the second sub-CL20 Heroism leak folded in.

**Found.** From the owner's reading of the live trace: after the rest,
ordinary stair routing failed and `boost_bravery_2` raised the avoidance
from 110 to four times the max HP, 440. The #932 retreat hold
(`active_retreat_grids`, `borg_flow.rs`) let a held grid go once its danger
fell to `retreat_danger_threshold` (avoidance / 3). Under the boost the
cutoff rose from 36 to 146, above the doorway's 136, so the up-stair route
went back through it. A replay of the save (fresh Borg memory: the
`checkpoint.map` dump cannot be loaded) never reached `boost_bravery_2` on
either build, so the loop itself was not reproduced. Results are on #1581.
The replay also showed that the stairs prep (`borg_flow_stairs.rs`, "Cast
heroism if above level") called `borg_spell_fail(HEROISM)` before its level
test, so it cast the heal-only prayer below CL20 and then went on to the next
buff: 15 casts in 50,000 game turns with #1582.

**Done.**
- `retreat_hold_threshold` (`borg_caution.rs`) is the hold's own cutoff,
  `min(avoidance, current HP) / caution_retreat_danger_divisor`. A boost no
  longer moves it. The strategic retreat decision keeps
  `retreat_danger_threshold`, and while boosted the Borg's `no_retreat` still
  governs it. Unit tests use the live numbers: HP 110, avoidance 110, 220,
  440 or 30000, and the doorway's danger 136 stays held. Danger 30 opens it.
- The stairs prep tests the level before it casts.

**Checked.** fmt, clippy, `cargo test --workspace --exclude borg-core`,
`cargo test --release -p borg-core` (1194 passed), parameter citations.
Smoke on the default (borg-rs) core: 4 of 4 identical to `smoke-borg-rs`, no
re-record. The save replayed for 50,000 game turns: Heroism casts 19 on the
live build `057165e9`, 15 with #1582, 0 with this change. Alive at the cap.

**Not checked.** The live loop itself, since no replay reaches the boosted state.
How a Borg whose only exit is the held grid fares: the hold keeps it shut for
`caution_retreat_reentry_ticks` while the stuck think moves on to its later
escapes. No zoo measurement.

**Left.** A borg-zoo comparison of #883 and #1581 against the control, if
the owner wants these measured.
