# 2026-12-07: a stuck Borg tries Phase Door (`escape_phase_stuck_twitches`)

Owner request after the release-candidate death reports (borg-cemetery#221,
case 5, Hobbit Rogue 917392404, starvation at game turn 427,600).

**What was found.** The Rogue cast its untried Phase Door spell in town at
230,627 (`Testing untried spell/prayer`) and landed in a closed pocket of 9
floor and rubble grids walled by granite and permanent rock. The stair flow
returned false at every think (no path), the think fell through to
`borg_twitchy` 19,252 times, and the 31 Phase Door scrolls were refused by
#584's rule ("no enemy on an adjacent square: no Phase Door"). It starved
197,000 game turns later. (Replay with debug notes on a scratch build; the
landing itself is not logged.)

**What was done.** `escape_phase_stuck_twitches` (compiled and shipped 30,
0 = earlier play): `borg_twitchy` counts consecutive twitchy thinks (a gap of
more than 3 Borg turns starts a new run); on the 30th, and every 30th after,
the Phase rule's veto does not apply to the twitchy move's Phase Door
(`phase_stuck_bypass`, `borg_escape.rs` `phase_door`). The landing check
(15 scary grids of 100), the teleport-block, the never-seen gate and the
other gates still apply. docs/PHASE-DOOR.md has the row.

**Review of #1777 (Codex), fixed.** The stuck path counts a Phase Door spell
as available up to the 40% failure rate it casts with (`has_phase`, the trait
credits only 3%); on this path only Phase Door itself is tried (spell,
activation, scroll), not Portal, Shadow Shift or a long teleport, which the
radius-10 landing check says nothing about; the run of twitchy thinks is
cleared on a new level and after the Phase Door it paid for. Short steps
within the same pocket still count (a gap of more than 3 Borg turns ends the
run), so the Rogue replay is unchanged.

**Second review of #1777 (Codex), fixed.** The run follows the depth
(`twitchy_depth`), not the level update's `old_depth`, which is also a
map-refresh flag set in town after 800 Borg turns (so a large threshold
could never fire in a town pocket); the Phase Door-only cast list is used only
when the bypass lifted a veto the rule would have kept (`phase_bypass_used`:
with the rule off, or an adjacent fight judged lost, the ordinary list
stands); the run starts over after any twitchy Phase Door, not only the stuck
one.

**Checked.** fmt, clippy, `cargo test --release -p borg-core` (new
`stuck_phase_tests`). Replay of the Rogue from birth: the 30th twitchy think,
at game turn 231,547, casts Phase Door ("Twitchy: 30 thinks in a row ...",
"Phase (twitchy move): done"); alive at game turn 430,000 (CL9, max DL3),
where the zoo game starves at 427,600. The other five starts of the
release-candidate deaths replay with keys identical to the zoo cells (the
rule never fires). `smoke-borg-rs` and `smoke-borg-rs-defaults` 4/4 identical
(no re-record). One start each, replayed once: a hypothesis for borg-zoo,
not a measurement (RULES 14).

**Not checked / left.** Whether the town generator makes sealed pockets by
itself, or only the Phase Door's landing does: not established. A Borg that
lands in a pocket again after the Phase Door tries again 30 thinks later; no
other way out (digging, Deep Descent) was added. The town "Testing untried
spell" Phase Door that started it is unchanged. No zoo comparison.
