## 2026-12-05: A first Neutralize Poison and a first Detect Invisible as staples (#1763)

[#1763](https://github.com/diegoami/Parametrized-Borg/issues/1763). All
checks ran on the **default core, borg-rs** (`borg-core/`), with the shipped
`harness/pborg.yaml`. The reborn core is not touched.

### What was found (step 1, posted on the issue before any change)

Ranger 494434901 was replayed from birth at `fec275c1`. Its keys hash is the
zoo cell's (`0531fb15…8409`), and it died the same way: poison, turn 38,250.
Its plan records (`BORG_TOWN_PLAN_RECORD`) show four things:

- **Neutralize Poison was always in stock.** The Alchemist had it on the
  shelf at every record, from turn 1 to the end.
- **It was worth 0 all game.** Its only supply row, `poison cure`, has weight
  only while the Borg is poisoned. Below max depth 2 there are no prepared
  rows, so the gated 40 percent row never existed for this Borg.
- **That row would not have helped even without its gates.** At 40 percent of
  the trip weight, nothing on this seed buys the potion.
- **The two units are almost the same.** At the shipped settings, the escape
  weight and the trip weight differ only below exposure 1, so the choice
  between them changes the number by at most 25 percent.

Each record was re-solved with a one-copy requirement row at a sweep of
weights. The thresholds and what each purchase displaces are in the
[evaluation comment](https://github.com/diegoami/Parametrized-Borg/issues/1763#issuecomment-7438417161).

### The owner's decisions (2026-12-05)

- **Neutralize Poison.** The Borg buys a cure (not a protection). It may
  replace the second Cure Serious Wounds, and the value is 100 percent of the
  escape weight. The owner accepted the earlier purchase that comes with it:
  at turn 18,894 the potion replaces the Nature book, the cloak, gloves and
  boots, and one Phase Door.
- **Detect Invisible.** It is the same staple as Neutralize Poison, in this
  PR, at "a little less, say 80" percent.
  - It must never take the potion's place ("Dropping neutralize poison? That
    is definitely not what I want").
  - Past the first, more scrolls should come "rather than the next flask or
    phase door" once the Borg has many of those: from about 15 flasks.
  - The curve multiplier went from 300 to 200 ("too steep, reduce that").
- **Shipping.** Both ship on, and the zoo measures them.

### What changed

- **`town_first_neutralize` (1) and `town_first_neutralize_percent` (100).**
  The first Potion of Neutralize Poison is a requirement worth 100 percent of
  the escape weight, the first cure's unit (#987).
  - It applies from the first visit, with no `town_variety_min_depth` gate
    and no Recall gate.
  - It uses the Neutralize Poison row (`PREP_NEUTRALIZE`), so the gated #1137
    row (`town_prepared_neutralize`) is not read while it is on. With 0 the
    earlier play comes back.
  - A Borg whose poison is covered (`covered_afflictions`) needs none.
  - A copy past the first gets the prepared tail, as before.
- **`town_first_invisible` (1) and `town_first_invisible_percent` (80).**
  The first copy of anything that reveals invisible monsters (a scroll, a
  staff's or rod's charges) is a requirement at 80 percent of the escape
  weight.
  - On nine first visits where the Alchemist had it (15 gold), 80 and 100
    buy the same: one scroll, in place of a Phase Door, a Cure Light Wounds
    or 5 flasks of oil.
  - It applies from the first visit and has no tail (#1433).
  - A Borg that sees invisible (`BI_SINV`), or casts a spell that reveals
    invisible monsters, needs none.
  - It has a row of its own, `first: Detect Invisible`, appended after the
    device-stack marker. `NAMES` now has 100 entries; recorded plans keep
    their row numbers.
  - With it on, the model holds every row. The markers and gates stay at
    weight 0 until they are set, and `town_overlap_make_way` (shipped 1) sets
    them anyway. The #831 curve and the prepared row stay on top.
- **The scroll never takes the potion's place** (`borg_town_record::step`).
  - The trigger: a plan buys the first Detect Invisible and not the first
    Neutralize Poison, while the potion is still short.
  - The step is then solved again with the scroll's row unvalued. If that plan
    buys the potion, it stands.
  - The next step, with the potion carried, values the scroll again.
  - It is deterministic, so a replay reaches the same plan.
  - Without it, the 201-gold Rogue of seed 303 gives up its birth potion for
    the scroll, at any scroll value from about 18 percent.
- **`town_first_invisible_curve_percent` (200).** With the staple on, the
  #831 Detect Invisible curve (the reads past the first) is worth 200 percent
  of itself.
  - On four first visits, the 2nd scroll then comes before the flask from
    about the 14th (Ranger) to the 31st–36th (Blackguard, Priest, Druid).
  - It also comes before the 2nd to 4th Phase Door.
  - The curve is stored in the model, so recorded plans replay.
- **`harness/pborg.yaml`** ships both on, with comments.
  **`harness/pborg-legacy-defaults.yaml`** keeps them at 0. The compiled
  defaults match the shipped values (RULES 28).
- **Tests.**
  - `the_first_neutralize_poison_replaces_the_second_cure_serious_wounds`
    replays four of the Ranger's records (fixture in `borg-core/src/testdata/`).
  - `the_first_detect_invisible_is_bought_on_the_first_visit` replays two
    first visits (seeds 808 and 303). Seed 808 buys one scroll in place of a
    Phase Door, and the curve at 200 puts the 2nd scroll between the 2nd and
    3rd Phase Door and before the 14th flask. The Rogue of seed 303 keeps its
    Neutralize Poison.
  - The ignored `neutralize_staple_sweep` is the by-hand evaluation.
  - Both fixtures are declared ours in `scripts/borg-core-vendor.py`.

### Detect Invisible: "no floor" (owner, 2026-12-05, after the first push)

The owner asked whether Detect Invisible has a floor, then said "no floor",
and chose to drop both the staple and the prepared row, keeping the curve at 200.

- **`town_first_invisible` 1 -> 0.** No first scroll is required. The row
  and its percent (80) stay, off, for the zoo's arms.
- **`town_prepared_invisible` 3 -> 0** (its minimum is now 0, and 0 means no
  row). No scroll is required from max depth 2 either. `town_invisible_max`
  (5) still caps the scrolls.
- **`town_invisible_curve_percent` 200** (renamed from
  `town_first_invisible_curve_percent`). It now scales the #831 curve for every
  Borg, not only with the staple on.
- **The potion still comes first.** `step`'s re-solve now covers every
  Detect Invisible row (the curve, the prepared row and the first-copy row,
  `INVISIBLE_ROWS`). At 400 percent, a plain solve gives up the Rogue of
  seed 303's Neutralize Poison for a scroll; `step` keeps the potion.
- **What it buys** (`invisible_curve_sweep`, by hand):
  - First visits with the scroll on the shelf: at 200 percent, 3 of 10 buy
    one (289 to 363 gold), in place of about 5 flasks or a Phase Door. At
    100 percent, none of the 10 buy one.
  - The 121-gold Ranger of #1763: none, in any record of its game, at either
    percent.
  - With no floor, small purses go without Detect Invisible until they are
    richer. That is the trade-off of "no floor".
- **Test.** `detect_invisible_has_no_floor` replaces the staple's test and
  replays three first visits (seeds 808, 202, 303).
- **Not changed.** No Resist Poison floor was added. The shared poison row
  (`town_prepared_poison`, from depth 2, where a Resist Poison counts as one
  copy) and the C Borg's DL40 depth gate (`prepared_dl40_min_resist_poison`)
  are as before.

### Neutralize Poison: "just the curve" (owner, 2026-12-05)

"I do not want floors there either", then "No neutralize potions floor, just
the curve".

- **`town_first_neutralize` 1 -> 0.** No potion is required. The requirement
  and its percent stay, off, for the zoo's arms.
- **`town_neutralize_curve_percent` 200, `town_neutralize_curve_count` 1**
  (new; legacy 0).
  - Every Potion of Neutralize Poison is valued on a diminishing curve, the
    same shape as Detect Invisible's (#831).
  - It applies from the first visit, with no depth or Recall gate, on the
    Neutralize Poison row, which replaces the gated #1137 row.
  - At 200 and 1, the first potion is worth the escape weight.
  - A Borg whose poison is covered values none.
- **`town_prepared_poison` 2 -> 0** (its minimum is now 0, and 0 means no
  row). No poison remedy is required at any depth.
- **The values.** On the Ranger's four records, the curve at 200 buys what
  the requirement at 100 bought:
  - the potion at turns 18,894 and 26,028, the second in place of the second
    Cure Serious Wounds;
  - not at 24,287 (the first CSW is kept) or at 551 (the 4 Cure Light Wounds
    are kept).
  At 150 it buys none (count 2 would buy at 150).
- **The potion before the scroll.** The re-solve treats a Borg with no potion
  as short on the curve too. A test checks that the Rogue of seed 303 keeps
  it with the potion on its curve.
- **Test.** `the_neutralize_poison_curve_replaces_the_second_cure_serious_wounds`
  replaces the requirement's test.
- **Not changed.** The C Borg's DL40 depth gate
  (`prepared_dl40_min_resist_poison`) stops the dive below DL39 without poison
  resistance. It buys nothing and is as before.

### Checked

- `cargo fmt --check -p borg-reborn-rs`, `cargo clippy --workspace
  --all-targets -- -D warnings`, `cargo test --workspace --exclude borg-core`
  and `cargo test --release -p borg-core` all pass (1,376 tests).
- `scripts/tests` and `tools/tests` pass, as do
  `check-param-citations.py` (re-pointed with `--fix`) and
  `borg-core-vendor.py check`.
- Seed 494434901 played to the 100,000-turn cap, CL5, alive, built from
  `9a3a66fe`. That build had the first-copy requirements, Neutralize Poison
  1x100 and Detect Invisible 1x80, with the curve at 200. This was before
  "no floor" (review of 4388a96e, F3).
  - It bought the potion at turn 19,054, as the records predicted.
  - This is one game, not a measurement (RULES 14). The game at the final
    settings is below.
- `smoke-borg-rs` was re-recorded at each change of shipped play:
  - `f1c7d49c`, built from `9a3a66fe`;
  - `4acac5de`, from `db8608af`;
  - `4388a96e`, from `e1984aa0`;
  - after the review fixes, the games are unchanged (4/4), so the reference
    stays.
  Each reference is compared with the one before it, so "1 of 4 runs
  changed" at `4388a96e` is against the intermediate reference `4acac5de`.
  Against the `track-p` reference, the Warrior, Mage and Priest all play
  differently.

- Three engine tests replay seeded games at shipped settings:
  `test_stair_handoff`, `test_stranded_no_upstair` and
  `test_up_stair_underfoot`. The new curves changed those games, so CI failed
  at `4388a96e`. The tests now pin the earlier values
  (`town_neutralize_curve_percent` 0, `town_prepared_poison` 2,
  `town_invisible_curve_percent` 100, `town_prepared_invisible` 3), as they do
  for every later setting, and pass locally.

- **The game at the final settings** (after the review fixes): seed
  494434901, the Ranger, reached the 100,000-turn cap alive at CL4, max depth 1.
  - It holds its first Neutralize Poison from turn 19,054 and up to 5 later.
  - It holds its first Detect Invisible from turn 48,528 and up to 2 later.
  - One game, not a measurement.

### Review of `4388a96e` (GPT-6, Codex)

- **F1 (blocking): the potion-before-scroll re-solve ran on old records and
  on the earlier play** (through the #1137 row).
  - It is now a setting of its own, `town_neutralize_before_invisible`:
    1 shipped, 0 in the legacy defaults.
  - It is on only with a Neutralize Poison row from the first visit.
  - Its mark in the record is the appended `FIRST_INVISIBLE` row, which only
    a model built with the rule holds. A record from before #1763 and the zoo's
    `off` arm (curve 0) replay without it.
  - A test replays the conflicting seed-303 plan unmarked and gets the plain
    plan.
- **F2 (should fix): a potion at Home counted as carried.**
  - The shortage is now read from the pack column only.
  - `step` counts a potion as carried when the plan buys it, keeps it in the
    pack or takes it from the Home.
  - Tests cover both cases: a Home potion left there (still short, so the
    potion is bought) and a Home potion taken (no second solve).
- **F3 (nit):** the smoke references and the live run's build are named
  above and in the PR.

### CI at `baa0a50e`

- `test_town_arrival_unload` (the #1438 DL10 shortage note) failed. With the
  curves, its Borg spends below 10 gold, so it leaves town through "Nothing to
  sell in town (leaving)" (`borg_think_dungeon.rs`). That exit does not pass
  `leave_town`, where the shortage is noted.
- The exit now notes the shortage too, once a visit, as before.
- Smoke is unchanged (4/4), and the full engine suite and its fixture tests
  pass locally.

### Re-review of `baa0a50e` (GPT-6, Codex)

- **Should fix: the first-copy Detect Invisible row turned the rule back on.**
  The mark was the presence of the `FIRST_INVISIBLE` row, which
  `town_first_invisible` > 0 also appends.
  - The rule now has its own appended row, `NEUTRALIZE_FIRST` ("policy:
    Neutralize Poison before Detect Invisible", `NAMES` has 101 entries).
  - The row is never valued (weight 0). Its demand is
    `NEUTRALIZE_FIRST_MARK` only in a model built with the rule.
  - The test replays seed 303 with the first-copy row and the rule's row, but
    no mark, and gets the plain plan.
- **Blocking: the shortage note on the no-gold exit.** This is the CI failure
  above, fixed the way the review asks.

### "A little steep": Detect Invisible 200 -> 150 (owner, 2026-12-05)

Seed 494434901, every class, 100,000 turns at the shipped settings: copies
bought (not found). Neutralize Poison's curve is unchanged; the owner chose to
lower the Detect Invisible curve only.

| class | earlier play: NP / DI | DI curve 200: NP / DI | DI curve 150: NP / DI |
|---|---|---|---|
| Warrior | 0 / 3 | 2 / 1 | 2 / 1 |
| Mage | 0 / 0 | 1 / 1 | 1 / 0 |
| Druid | 0 / 0 | 1 / 1 | 1 / 1 |
| Priest | 0 / 0 | 0 / 0 | 0 / 0 |
| Necromancer | 0 / 0 | 1 / 0 | 1 / 0 |
| Paladin | 0 / 0 | 1 / 10 | 1 / 2 |
| Rogue | 0 / 5 | 3 / 3 | 4 / 5 |
| Ranger | 0 / 0 (died of poison) | 1 / 0 | 2 / 0 |
| Blackguard | 0 / 0 | 3 / 5 | 2 / 5 |

- Every game at the shipped settings reached the cap alive. In the earlier
  play, the Ranger died of poison.
- Most first potions come on the first visit, between turns 171 and 441.
- On ten recorded first visits, the curve at 150 buys a first scroll in one
  (289 gold), at 200 in three, and at 100 in none.
- The test adds seed 707's first visit.
- One game per class, not a measurement.
- Smoke was re-recorded (1 of 4 runs changed). The engine suite and its
  fixtures pass locally.

### See Invisible and other cures (owner, 2026-12-05)

The owner asked whether the purchases fall "when we have resist poison or see
invisible", and "what if I have other gear to see invisible or cure poison".

- **Resist poison.** Verified poison resistance from the race or a known worn
  item (`town_covered_cures`, shipped 1) already made the potion worth
  nothing. A temporary Resist Poison does not count.
- **See Invisible: new.** With `town_invisible_see_as_spell` (1; legacy 0),
  a Borg that sees invisible (`BI_SINV`: race, gear, form) values the reads
  at `town_invisible_spell_percent` (2), as a class whose spell reveals
  invisible monsters.
- **Other gear.** The Detect Invisible curve already counted every read that
  reveals invisible monsters (a staff's or rod's charges, a potion of True
  Seeing).
  - New: on the Neutralize Poison curve every carried poison cure counts,
    from the item's effects: the potion, Cure Critical Wounds, a Mushroom of
    Purging, a staff's or rod's charges.
  - The first-copy requirement and the #1137 row still count the potion only.
- **What it changes.** On seed 494434901's nine classes the purchases barely
  change (the Warrior buys 3 potions instead of 2). At DL1 and DL2 these
  Borgs rarely carry such gear.
- **Not checked.** The supply rule reads engine effects, so it has no unit
  test; the smoke and engine suites pass locally.

### Re-review of `58fe5448` (GPT-6, Codex)

- **Should fix: a worn activation that cures poison left the potion at full
  value.** The example is the Boots of Dal-i-thalion's REM_FEAR_POIS.
  - The same was true of a Cure Poison or Herbal Curing spell.
  - Now `town_neutralize_repeatable_percent` (25 shipped; legacy 100) scales
    the Neutralize Poison curve when the Borg can repeat a poison cure. That
    means a worn item's activation that the poison response uses
    (`borg_caution`), or one of those spells within
    `caution_poison_cure_fail` / `caution_poison_herbal_fail`.
  - The potion keeps a backup's value against the recharge or a failed cast.
  - Not covered by a native fixture: it reads the equipment's activations
    and the spell table.
- **Nit:** the PR body names the `NEUTRALIZE_FIRST` mark and the 101 entries.

### Not checked

- The exemption for a Borg that sees invisible, or is covered from poison,
  runs only with the engine, so it has no unit test.
- No zoo measurement yet. Both values are hypotheses.

### Left, and for the owner

- **A zoo request,** filed with this PR: purchases per game, deaths from
  poison, and CL5 at the cap, paired by start, on and off (0 0 / 0 0).
  - It should include this seed from birth and a world with poisoners at DL1
    to DL3.
  - It should also show what the early staples lose at small purses. The
    201-gold Rogue of seed 303 gives up its birth Neutralize Poison for the
    Detect Invisible: the two staples compete in a small purse. Any Detect
    Invisible value from about 18 percent of the escape weight tips it. The
    re-solve in `step` now keeps the potion there.
- **The Mage's birth record** (seed 494434901, class 1) does not replay to its
  own plan: 33 flasks of oil against the recorded 29. That is older than this
  work: [#1765](https://github.com/diegoami/Parametrized-Borg/issues/1765).
