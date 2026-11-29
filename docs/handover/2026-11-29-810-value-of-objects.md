## 2026-11-29: briefing for #810, the value of objects overall

For whoever takes #810 ("Middle-game inventory audit: keep a usable trip kit
across pack, quiver and Home"). It is the open issue that asks the owner's
question: does the shopping plan keep adding consumables after their value has
fallen, while passing over useful supplies and upgrades? Its example is FBorg, a
CL11 Ranger at DL2 with 7,899 gold, 64 Cure Light Wounds and 50 Phase Door and no
light or Recall. Related: #863 (the variety design, closed), #895 (devices,
closed), #1198 (the first affordable Cure Critical Wounds, in progress), #1433
(Cure Critical and Serious Wounds toward the next gate; open), #1251 (a shopping
list, deferred), borg-zoo#839 (the measurement request, see below).

### How the planner decides today (read from the code, not measured)

- **One valuation.** `borg_town_capability.rs` builds a model of curves, one row
  per need (`NAMES`, 87 rows), and `solve_cash` (`borg_town_solve.rs`) picks the
  purchases with the most total value within gold, pack slots and weight. Gold is
  worth nothing to it (`borg_town_w_gold` 0, `town_gold_reserve` 0): it buys any
  positive-value item, best value per gold first, until gold, slots or weight run
  out. Pack space costs `borg_town_w_space` (25). At most 35 copies of a kind
  (`borg_town_max_non_missile_copies`, #810's first change).
- **Four kinds of row.** (1) A *requirement* (negative demand): each copy up to a
  target is worth its share of the row's weight and a copy past it nothing. (2) A
  *diminishing curve* (positive demand): each copy less than the last, never
  nothing (healing, Phase Door, escapes, detection, the Recall curve). (3) A
  *staple knee* (#863): copies past a free number lose a decay percent (80). (4)
  A *tail* (#1474): a saturating value past a requirement, set by three percents
  (CCW 50, other prepared remedies 25, devices and single needs 25).
- **The weights share a scale.** The prepared rows, Recall and the others use
  `borg_town_w_trip` times the trip's exposure (turns times depth times risk over
  character level), so their order per gold holds at every depth: a first Cure
  Critical Wounds copy about 0.28 value per gold, a third Recall scroll about 0.10,
  the first CCW past its requirement about 0.09 (these were worked out at the
  minimum exposure and are ratios; no run has confirmed them).
- **Where it cannot move.** Any weighted requirement row is also a hard carry
  floor in the weight repair (`Model::reserve_keep`): a stack the row needs is not
  stored, sold or dropped. The early Cure Critical Wounds target is the exception
  (#1478): a policy row says how many copies stay hard.

### What changed on 2026-11-29 (all on `track-p`, all unmeasured)

Recall curve scale 110 to 250 and the Recall reserve at 2 (#1468, #1472); the
tails (#1474); the Cure Critical Wounds floor from DL5 and the casters' staple 3
(#1478); Phase Door's knee and scale and Detect Invisible's tail (this PR). The
owner's design intent, from chat: curves for everything, no reserves ("I hate
reserves"), spend all and rank by value, three importance tiers (survival,
remedies, luxuries), the order staples, Recall, Cure Critical Wounds, the rest.
The planned next step, one generic mechanism replacing the separate tail
settings, was parked until the zoo measures these.

### Evidence to get first

- borg-zoo#839: the pilot `classes-18-300k` (18 starts, 300,000 turns) on five
  arms. The harness cannot start a character at a level in town (the start-build
  option is a one-way dungeon with recall off), so the deep suites are the way.
- Per departure, what the Borg carried and an estimate of why it stopped buying:
  `tools/shopping-audit.py` reads the plan records and reports `demand met`,
  `gold kept` or `priced out`, with the capability that bound. It reprices one
  more copy of each ware from the record's curves; it does not replay the solver.
  `gold kept` means only that some affordable ware still had positive net value
  after the slot burden: read `cash` (what spending its price would lose) with it,
  and a `gold kept` with `cash` 0 is not gold retention (the knapsack's choice
  or the 35-copy cap stopped it). Use it on every run's departures, per class, to
  see which objects are over-carried (Phase Door, Cure Light Wounds, Detect
  Invisible, oil) against which are short (light, Recall, Cure Critical Wounds).

### Things that bit this session

- Every parameter that `coverage` reads must travel in the model, or a replay of
  a recorded plan scores differently (#1474 P1). Add it to the policy row
  (`TAIL_POLICY`), not to the process settings.
- The model's row count gates several blocks in `observe_supplies`
  (`count > PREP_NEUTRALIZE` and others) and `add_csw_reserve` pushes at a fixed
  index: append anything new last, after both.
- The stair-handoff fixtures (`engine/tests/test_stair_handoff.py`) pin the
  shipped town settings to old values; any change to shopping at DL1 to DL3 fails
  them until the old value is pinned.
- `params.rs` holds a table of the nine classes' shipped values
  (`consolidated_settings_preserve_all_nine_classes`); a per-class change needs its
  row there. Run `scripts/check-param-citations.py --fix` after adding a read.
- A change to shopping needs the smoke reference checked
  (`scripts/rerecord-smoke-borg-rs.sh`, with `BORG_CEMETERY_DIR=$PWD/vendor/borg-cemetery`
  after `scripts/setup.sh`); the engine binary is rebuilt by that script, and a
  stale one fails runs with `rc=2` and no message.

### Suggested first steps

1. Read the #839 pilot (or, sooner, any existing run's departure records) with the
   audit tool and write the table: per class, what is carried at each departure
   from DL1 to DL10, against what the gates ask for.
2. Decide the tier values with the owner (what a spare Phase Door, Cure Light
   Wounds, Detect Invisible and oil is worth against a spare Cure Critical Wounds
   and Recall), from that table, not from the arithmetic above.
3. Only then replace the per-group tails with one mechanism, one parameter family,
   one policy row.
