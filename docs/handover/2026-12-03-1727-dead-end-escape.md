# 2026-12-03: The walk-away dead end: Phase Door, then Recall, melee last (#1727)

Track P, P8. From the Rogue death of borg-zoo run 47013395228 (#756, Track P
`d6a9412c`), cemetery case
`D-9f954f62c3a9d5dd1331868a16af05271419964adb8139cf7a3dd58a5342d9f8`.
Based on `track-p` at `d6a9412c`; `track-p` at `52481052` (#1725, PR #1731)
merged in before the review fixes.

## Found

The Rogue arrived by Word of Recall at (93,18) on DL1. It was in a dead end
whose only way out, (94,18), was next to a floating eye. It had no ammunition,
no flask and no spare dagger. It died beside the eye 3,009 game turns later,
with a Phase Door scroll unread.

**Which flows bypassed the walk-away closure.** `caution_walk_away_immobile`
closes the eye's eight squares to the ordinary flows, but two paths stepped
the Rogue back into them:

1. `borg_flow_direct` (`borg_flow_dark.rs`; the dark flows' "dark-1"/"dark-2"
   direct walk to a nearby goal). It checks only icky and wall grids, not the
   walk-away reach. On arrival, the think after `boost_bravery_3` stepped east
   into the reach through it.
2. The stuck think's "No monsters here" reset (`borg_think_dungeon.rs`). It
   wiped every kill record, the eye's included. With the eye forgotten,
   `borg_twitchy` (`borg_flow_misc.rs`) stepped into its reach ('6'), and
   `walk_away_step` stepped back out ('4'), think after think.

The Phase rule (#584) refused every Phase Door there, with "no enemy on an
adjacent square". After the rule's first fix, the landing check still refused:
the sampler counts a draw that lands on no known floor as scary, and the Rogue
knew no grid around its dead end ("100 scary landing grids of 100, 100 of them
never seen", #1066's gate).

## Done

Two commits, each behind its own switch, shipped on (RULES 28), legacy 0.

1. `caution_walk_away_no_bypass` (the bypass, local to the flows above):
   - `borg_flow_direct` does not walk to, or through, a walk-away reach.
   - `borg_twitchy`'s random step skips such a grid; its all-walls scan counts
     it as a wall (with no other square it rests).
   - The stuck think's reset keeps the records of walk-away monsters
     (`stuck_reset_keeps`) and clears the rest.
2. `caution_walk_away_dead_end` (the owner's rule). It acts only when all
   three hold:
   - the grids the Borg reaches without entering a walk-away reach hold no
     staircase, never-seen grid, closed door or rubble (`dead_end_pocket`);
   - every way out passes a walk-away monster, and leads on: from it, the
     reach grids (the monster's own included) reach an exit or a floor grid
     off the pocket (`leads_on`). A sealed alcove such as `#@.e##` is no dead
     end (review of #1734, finding 4). A staircase, never-seen grid, closed
     door or rubble inside the reach is a way on in itself, so `#@<e##` is
     one (re-review, finding 1);
   - no missile (owner, 2026-12-03, in the session: "carries none, or can't
     shoot from anywhere"):
     - With an attack from where it stands (`borg_attack_estimate`), the
       ordinary attack has already shot and the rule stays out. A ranged
       attack just used and not yet resolved (`successful_target < 0`)
       counts as an attack, so the rule does not read Phase Door in the round
       a miss skips (`missed_before`).
     - With no attack from here but a missile carried
       (`borg_ranged::carries_missile`: the ranged coverage model at any
       damage, that is ammunition for the launcher, oil beyond the lantern's
       reserve, throwable pack ammunition, a reliable attack device, a ready
       activation or spell; plus `carries_surplus_throw`, a spare throwing
       weapon `attack_throw_surplus` would throw, and
       `carries_unlaunched_throw`, #1728's quivered ammunition thrown by hand
       with no launcher: re-review, finding 2), the Borg walks
       (`dead_end_firing_step`, owner: "walk to a firing square") toward the
       grid of the dead end with a line of fire to the blocking monster
       that is nearest it. The walk keeps to the dead end's grids, which are
       out of every walk-away reach, so it never comes next to the monster.
     - A firing grid where the attack still finds no shot (the monster out
       of view, a stale record, a scary level) is remembered
       (`dead_end_no_shot`), and the walk tries the others, ties included
       (finding 3). It is remembered for one search only: this level, this
       blocker at its grid; the search ends, and the grids are forgotten,
       when an attack results, when the order acts (Phase Door, Recall,
       melee), or when the Borg is no longer in a dead end (re-review,
       finding 3); also when the dungeon think's ordinary attack acts
       (`dead_end_fight_changed`) and when the blocker's record is deleted
       (`borg_delete_kill`, whose slot `borg_new_kill` reuses:
       `dead_end_kill_forgotten`; re-review at `8ecb58fa`).
     - Only when no grid of the dead end has a line of fire, or every one
       has been tried, is the missile unusable and the order below
       applies.

   It runs once the dungeon think's ordinary actions found nothing, before the
   bravery boosts and the twitchy step. Then, in order:
   - Phase Door, as its own site `walk-away dead end` (docs/PHASE-DOOR.md):
     neither #584's rule, nor a landing check, nor #1066's never-seen gate
     vetoes it, as in C's twitch phase. A landing back inside is tried again
     at the next think, while scrolls last.
   - Word of Recall. A Recall counting down counts as an escape, so no
     melee starts while it is pending (finding 1).
   - **Never Deep Descent** (owner, 2026-12-03, after the review: "deep
     descent is a dead sentence, this does not change, discard it again").
     #470's discard runs as on `track-p`, and the rule neither reads a
     Scroll of Deep Descent nor counts one as an escape. The review's
     finding 1 asked for the opposite; the owner decided against it.
   - Melee as the last resort, as soon as no escape item is left (owner,
     2026-12-03: no wait for the HP to fall), with no other monster seen this
     think. It steps through the pocket to a way
     out next to the monster, then strikes ('+' and a direction). It is
     re-checked every think, and ends if another monster appears, an escape
     comes back, or the level changes. `walk_away_step` does not step away
     from that melee (`dead_end_melee_holds`), but a staircase underfoot
     comes first: the approach can land on one (finding 2).

## Checked

- Unit tests (`dead_end_tests`, borg_caution.rs): the Rogue's map is a dead
  end with one way out; a clean way out (staircase, never-seen grid, closed door, rubble) is
  none; a closed room and a Borg standing in the reach are none; a larger
  pocket counts every way out; condition 3 (an attack from here, a missile
  carried with or without a grid to shoot from); melee only as the last
  resort; the rule sits after the ordinary think and before the
  twitch; a sealed alcove is none (`a_sealed_alcove_is_not_the_case`).
  1359 borg-core tests pass (after merging #1726 and #1728).
- Engine fixtures (`BORG_TEST_DEAD_END`, `engine/tests/test_dead_end.py`, in
  `test-engine.sh --fixtures`), on the shipped profile and the engine's own
  races and kinds:
  - `no-missile`: Phase Door is read.
  - `missile`: with a launcher and arrows the rule stays out, and the
    ordinary attack shoots at the eye from out of its reach. In the next
    think a miss is pending, and the rule still stays out.
  - `mobile-threat`: a hasted kobold in view, a threat by #736's test. The
    attack shoots the kobold first, acting every think. With the kobold dead,
    it shoots the eye.
  - `no-line-of-fire`: with arrows, standing on the dead end's firing grid
    nearest the eye, the eye out of view: the missile is unusable, so
    condition 3 holds and Phase Door is read.
  - `walk-to-fire`: round a corner with no line of fire. Without a missile,
    Phase Door at once. With a bow, one step a think toward (40,20), each
    landing grid asserted out of the eye's reach and no Phase Door on the
    way; there the rule stays out and the attack shoots the eye.
  - `second-angle`: the nearest firing grid finds no shot; the walk tries
    the other angle at the same distance, never in the eye's reach, and
    shoots from there.
  - `no-ray`: rubble on the way out blocks every ray; with a bow, Phase Door.
  - `pebbles`: Rounded Pebbles in the quiver, no launcher (#1728): no ranged
    coverage, yet the Borg walks round the corner to the firing grid, never
    into the reach, and throws at the eye.
  - `new-blocker`: the grids tried end with the Phase Door read; a fresh
    search tries the nearest grid again; when the eye's record is deleted
    (`borg_delete_kill`) the search ends, and a second eye in the same
    slot gets a fresh one.
  - `attack-resets`: the dungeon think's ordinary attack shoots the eye
    and ends the search.
  - `deep-descent`: through `borg_think_dungeon`, a Scroll of Deep Descent,
    the only item, is discarded (#470), never read, and is no escape; the
    next think starts the melee.
  - `stair-melee`: the melee approach lands on a down staircase in the
    eye's reach; the walk-away step takes it ('>').
  - `clean-way`: a staircase in the pocket; nothing changes.
  - `melee`: no missile, no escape: a step to the way out at once, then a
    blow. A second monster ends the melee.
- PR #1167's eye fixtures of #1139/#1150 (unmerged), run locally on this
  branch on `pborg.yaml`, both switches on and off: all 8 cases pass in both
  arms. They are not committed here; they stay #1167's.
- Smoke (borg-rs core, shipped settings): 4/4 runs identical to
  `smoke-borg-rs`. No re-record. (Run on the first version; CI reruns it on
  every head.)
- Replays (`rerun-death.py --any-build`; the local rustc gives another binary
  hash, but the original key stream reproduces):
  - Rogue 997402916: at turn 11,651, its first think in the dead end, it
    notes the case, reads its only Phase Door and leaves. It is alive at
    the 100,000-turn cap at CL6 (the recorded game died at CL3). With only
    the first commit, it is also alive at the cap, but at CL3, sitting at
    (93,18) for about 88,000 turns.
  - Necromancer 453254028 (#1125, cemetery
    `D-88768638033650b62916128147e2e9ee8ce6e53590c6d119d2d538df88f09e08`):
    alive at the case's stop (78,336 turns, CL6; the recorded game died to
    a floating eye at 77,923). The dead-end rule never fires. The key
    stream is identical with both switches set to 0, so this play is
    unchanged.
  - After the merge of #1725 and the review fixes: the Rogue's case
    replays with its retained `pborg.yaml`, so #1725's
    `recall_stairs_first` takes its embedded default, 1. The Rogue then
    plays differently before the dead end and never comes to it: alive at
    the cap at CL7, no "Dead end" note. With
    `borg_param_recall_stairs_first: 0` added to a scratch copy of the case,
    the rule fires at turn 11,651 as before (one grid, one way out, no
    missile) and reads Phase Door, and the Rogue is alive at the cap at CL6.
    The Necromancer's key stream is still identical with both switches set
    to 0.

## Pseudocode and settings

Each think, `borg_think_dungeon` runs the ordinary actions first (attack,
flows, waiting for a Recall). #470's discard of Deep Descent runs early in
the same think. Then, before the bravery boosts and the twitchy step:

```
walk_away_dead_end():
  if not caution_walk_away_immobile or depth == 0 or not caution_walk_away_dead_end:
      return no
  if a melee was committed:                      # dead_end_melee_target
      if same level, the monster still at its grid, no other monster seen
         this think, and no escape left:
          return melee_step(monster)
      else: end the melee, note it
  pocket = flood fill from the Borg over the grids in no walk-away reach
  if pocket holds a staircase, never-seen grid, closed door or rubble: return no
  ways = reach grids next to the pocket that lead on: a staircase, unseen
         grid, door or rubble in the reach, or reach grids (the monster's own
         included) that get to an exit or a floor off the pocket
  if no ways, or the Borg stands in a reach (walk_away_step decides): return no
  blocker = the walk-away monster next to the first way
  if a ranged attack is pending, or an attack results from here:
      note once; return no                       # the ordinary attack shoots
  carries = a missile (launcher ammo, spare oil, throwables, attack device,
            ready activation or spell), a spare throwing weapon
            (attack_throw_surplus), or quivered ammunition thrown with no
            launcher (attack_throw_unlaunched_ammo, #1728)
  if carries:
      grids = pocket grids with a line of fire to the blocker, in range,
              not tried in this search (a grid the Borg stood on with a line
              of fire and still no attack is marked tried; the search is
              this level and this blocker, and ends when an attack results,
              the order acts, or the dead end is gone)
      if grids: step toward the nearest to the blocker, through the
                pocket only; return yes
  note once: "Dead end ... no missile" / "no grid with a line of fire"
  if Phase Door (activation, scroll, or the spell at fail <= caution_walk_away_phase_fail),
     with no landing check, no never-seen gate, no #584 veto: return yes
  if no Recall counting down and Word of Recall (rod, activation, spell at
     fail <= escape_recall_fail, scroll): return yes
  # Deep Descent: never read, never an escape (#470 discards it)
  if no Phase Door, no Recall, no Recall counting down, and no other monster
     seen this think:
      commit the melee on the blocker; return melee_step(blocker)
  return no                                      # e.g. Recall counting down

melee_step(m):
  next to m: '+' and the direction (a blow; the think is cornered)
  else: one step through the pocket toward a way out next to m

walk_away_step (next to a walk-away monster, #1147), in order:
  staircase underfoot: take it
  committed melee holds: stay (cornered, the blow is allowed)
  otherwise: step out of the reach, or #1147's cornered Phase Door
```

`caution_walk_away_no_bypass` (local to three moves):

```
borg_flow_direct (dark-1/dark-2): no path to, or through, a walk-away reach grid
borg_twitchy: the random step skips reach grids; its all-walls scan counts
              them as walls (with no other square it rests)
stuck think's "No monsters here" reset: keeps walk-away monsters' records,
              clears the rest (with none to keep, C's reset)
```

| Setting | Shipped (`pborg.yaml`) | Legacy | Role here |
|---|---|---|---|
| `caution_walk_away_dead_end` | 1 | 0 | the rule (new) |
| `caution_walk_away_no_bypass` | 1 | 0 | the bypass fixes (new) |
| `caution_walk_away_immobile` | 1 | 0 | prerequisite: walk-away monsters and their closed reach (#1147) |
| `caution_walk_away_unlisted` | 1 | 0 | a never-moving monster on no list is walk-away too (#1703) |
| `caution_walk_away_phase_fail` | 30 (default) | 30 | the Phase Door spell's fail ceiling |
| `escape_recall_fail` | 60 (default) | 60 | the Word of Recall spell's fail ceiling |
| `attack_throw_surplus` | 1 | 0 | a spare throwing weapon counts as a missile |
| `attack_throw_unlaunched_ammo` | 1 | 0 | #1728: quivered ammunition thrown with no launcher counts as a missile |
| `recall_stairs_first` | 1 | 0 | #1725: with it, the Rogue's game never comes to the dead end |

## Left, and for the owner

- **Not measured** (RULES 14). After the merge, a zoo comparison on eyes-x8,
  `caution_walk_away_dead_end` and `caution_walk_away_no_bypass` on against
  off. It does not gate; it is to be filed as a zoo request.
- Owner decisions (2026-12-03, in the session, after the first version):
  - Condition 3 is "carries no missile, or no grid of the dead end can
    shoot"; with a missile and a firing grid, walk there.
  - The dead-end Phase Door has no landing check and no never-seen gate.
    With one, the Rogue's Phase was refused: it knew no grid around it.
  - The last-resort melee starts as soon as the escapes run out, not after
    the HP falls.
  - After the review: Deep Descent stays discarded, never read and never an
    escape ("a dead sentence").
- Junk potions `attack_throw_junk_potions` would throw do not count as a
  missile.
- `walk_away_step`'s cornered Phase site (#1147) keeps its landing check.
  Only the dead-end site drops it.
