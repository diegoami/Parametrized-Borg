## 2026-12-03: A staircase before a stuck Recall (#1725)

P8, as a fix of the death of Rogue 997402916 (Half-Troll), from borg-zoo run
47013395228, specimen `4.2.6-reborn-rust-trackp-d6a9412c`. Owner, 2026-12-03;
RULES 28.

## Done

- `recall_stairs_first` (new, shipped 1) and `recall_stairs_first_max_steps`
  (new, 30), in `borg_flow_stairs::recall_stairs_first`. Before three
  Recalls that get the Borg off a level it is stuck on, it uses a staircase
  if it can. The three are the twitch fallback, the bored "Recalling to town
  (no stairs)" and the breeder-level Recall (#722). The gate applies only
  when the caller would try Recall: a Recall carried, none counting down,
  descent not forced. The Borg then does the first of these that applies:
  1. On an up staircase, it presses `<`.
  2. On a down staircase, it makes a #1705 stair bounce: `>`, with
     `stair_bounce_from` set. This needs connected stairs, and it is refused
     when the Borg is hungry, weak or low on food, or when `more_refused`
     refuses the bounce (a held sale, light, Recall). The leave-level spells
     come first, as in #1174.
  3. With light, it walks to the nearest staircase on its map. The owner's
     rule: "within 30 steps, clean path only". Every grid of the route is
     known, has no known monster on it or next to it, and has no danger.
     There is no fight-through and no flight danger rule. The targets come
     from the map, because the jumpstart wipes the stair lists. The walk is
     committed as an ordinary flow (`borg_flow::commit_planned_stair_path`),
     so `borg_flow_old(GOAL_BORE)` continues it on later thinks. On arrival,
     the next stuck think takes the staircase under 1 or 2.
  4. If none of these applies, it reads Recall as before.
- The other Recalls are unchanged: trips home, flights from danger, the
  leash, recoveries and the town's Recall down.
- Review of #1731 (Codex, GPT-6; owner-requested), two P2 findings, both
  fixed:
  1. The walk's steps were checked only when planned. Now, while the walk's
     flow is the committed one (`RecallWalk`: target, level, flow
     `commit_seq`), `borg_flow_old` checks each next step clean again
     (`recall_walk_step_clean`). A monster on or beside it ends the walk,
     with a note, and the next stuck think decides again.
  2. Arrival depended on a stuck Recall branch being reached again, and
     caution could take `>` first from a stale `stair_more`, with no return.
     Now the dungeon think, before caution, takes the staircase the walk
     went to (`recall_walk_arrived`). A down staircase is taken as a bounce,
     under the same conditions as underfoot.
  The fixture gained both cases (a monster beside, then onto, the next step;
  a 3-step walk to a down staircase with a stale `stair_more`, through the
  full dungeon think, to `>` and the return `<`). With either fix disabled,
  the matching case fails. The fixture now runs at DL2, since the engine's
  level cannot change in the process and the return is checked with the
  bounce recorded one level up.
- Re-review of #1731 (Codex), one P2, fixed: a goal cancelled between the
  last step and the arrival think (poison on the last step: `borg_update`
  clears `goal.type_0`) changed neither the flow nor the level, so the
  arrival still took the staircase, perhaps casting a leave-level spell
  before caution's poison cure. The walk is now the Borg's only while
  `GOAL_BORE` is the active goal, and a cancelled walk's record is dropped.
  The fixture's case 7b covers it, and it fails without the check.
- 0 is the earlier play. It is kept in `harness/pborg-legacy-defaults.yaml`.
  The `recall_` prefix maps to `borg_flow_stairs.rs` in the params registry
  test.
- Tests:
  - unit tests in `borg_flow_stairs::recall_stairs_first_tests`;
  - the engine fixture `RecallStairsFirstTest` (`recall-stairs-first`,
    registered in `.github/scripts/test-engine.sh`). It covers six cases:
    up underfoot; the bounce; a hungry Borg walking 30 steps, continued by
    the next think; 31 steps refused; a corridor beside a floating eye
    refused; the detour around that eye in the open taken. The fixture fails
    with the switch at 0.

## Found

- Replays with `harness/run.sh` at this branch, using the zoo cell's settings
  (seed 997402916, race 7, class 6, 100,000 turns, exact):
  - At 0, `keys.log` is byte for byte the zoo's, and the Rogue dies to the
    floating eye at 14,659.
  - At 1, it logs "# Taking the up staircase underfoot instead of Recall
    (#1725)" at 11,471. It then goes up to town, comes straight back down
    to a new DL1 with its Recall kept, and lives to the cap at CL7 (max
    DL2).
  - These are named cases, not a measurement.
- Druid 1954553879 (#1705's case), at the shipped settings: identical keys at
  0 and 1. It never reaches these Recalls.
- Smoke: 4/4 identical to `smoke-borg-rs`, so no re-record.
- CI's `test_stranded_no_upstair` (#1711) plays seed 325's Mage to 93,000
  turns at shipped settings, and expects a bounce at 91,307. At 1 the Mage
  takes the up staircase underfoot at 59,591 instead of reading Recall, so
  the game differs from there and that bounce never comes. The test now
  plays that seed with `recall_stairs_first` 0, the game it was recorded on;
  its other two cases are unchanged.
- In this container, the suite and `run.sh` first failed after play, at the
  death export: the sibling `borg-cemetery` was not at `death-tools-pin.txt`.
  `scripts/setup.sh` fixed it. The play itself was unaffected.

## Left, and for the owner

- Not measured (RULES 14). The zoo should count the Recalls read at these
  three sites, and the staircases taken instead, at 0 and 1.
- The walk branch has run only in the fixture, never in a recorded game.
  After the review fixes, the Rogue replay, smoke and #1711's test give the
  same results as before.
- A clean route means danger 0 on every grid, which is strict. A ranged
  monster in view can refuse every walk, and the Borg then reads Recall as
  before.
- If something else on the stuck path undoes the walk's steps, the next
  stuck think plans the walk again rather than reading Recall. The loop
  breaker (#1153) is the net under that. No such loop has been seen.
- A Borg with no Recall at these sites is unchanged: the gate requires a
  Recall carried, so the jumpstart and twitch go on as before. Taking a
  staircase there too would be a separate decision.
