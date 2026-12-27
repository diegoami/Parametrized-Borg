# Calibrating borg-rs's core (track P)

P1 exposes603 caution/danger/escape/recovery parameters. P2 adds167
attack,218 defence,19 item-use and727 power values: **1734 total**.
The original defaults retained the vendored v12 policy. Input bounds support experiments;
no value is recommended or claimed to improve play. Each section below
identifies its pre-extraction source and retained mechanics/interface data.


Each section below is a snapshot: its "registry now holds N" is the count
right after that change, so older sections show older counts. The
compiled defaults now match the shipped PBorg profile (#1649). Earlier
compiled and shipped value pairs describe their original revisions.

## Weapon-enchant scrolls only for a target (#1572)

| Parameter | Default | Unit | Bounds | Reads |
| --- | --- | --- | --- | --- |
| `town_weapon_enchant_targets` | 0 (shipped 1) | flag | 0–1 | `borg_town_capability.rs:523` |

The town planner valued every weapon-enchant scroll through one
enchantment row, on whenever any enchantment need (armour included) was
above zero, so a kit whose weapons had reached their target kept its scrolls
in the pack or Home for a later upgrade, and a swap weapon that was the only
target gave its scroll no value. With the switch on, a weapon-enchant scroll
is a refused kind (`refused_kind`) while `borg_item_enchant.rs`'s
`weapon_target`, the selection `borg_enchant_to_h`/`_to_d` read with, finds
no target for it: Enchant Weapon To-Hit (To-Dam) for its bonus at the
plain-scroll target, *Enchant Weapon* for either bonus as if it were held
(the read stops at `borg_enchant_limit`). A refused scroll is not bought,
sold or dropped in town, cleared from Home, not walked to on the floor. The
enchantment row is on for an armour need or a weapon target. The reading
gates (blindness, confusion, the level timer, light) do not count, so a
scroll with a target waits until it can be read. Hypothesis, not measured.

#1579 extends the switch to the armour scrolls. Enchant Armour, and
*Enchant Armour* judged as if held, are refused while `borg_enchant_to_a`
has no worn armour target, so a weapon target that turns the shared row on
gives an armour scroll nothing; the row is then on only for a weapon or an
armour target. A star scroll's raised need (`borg_enchant_limit`) counts
whether a copy is held or not, since the need traits never see one (the
equipment is noticed before the inventory sets `BI_AENCH_SWEP`/`_SARM`),
and the reads use it when the pack holds the star scroll. A copy bought for
a +9 weapon is therefore kept and read, not sold unread.

## borg-rs v15R fixes: mind blast, retreat adjacency, dark rubble (#1353)

The confusion danger weight remains configurable after #1489.

| Parameter | Default | Unit | Bounds | Reads |
| --- | --- | --- | --- | --- |
| `danger_rsf_mind_blast_confusion_fear` | 10 | danger | 0–5000 | `borg_danger.rs:1420` |

borg-rs carried better-borg-c v14/v15 after our pin `8c5d000a` (borg-rs
`5e6cd07`, tag `4.2.6-impact-v15`). Three of its fixes are carried here,
unconditionally since #1489:

- the mind blast is priced as the engine casts it
  (`monster_spell.txt:665-670`: 8d8, then 3+1d4 turns of confusion): damage
  8*8 (v15R's figure, the dice maximum) and 10 more without confusion
  resistance, instead of `spell_power / 2 + 1`;
- retreat gives up a direction whose first step is next to a faster,
  recently seen monster (not when surrounded), the test C wrote but whose
  `break` only left its own scan;
- without light, "You have removed the" turns the rubble grid the Borg just
  dug into broken door (the dig records its target), instead of a 2x2 loop
  that read only the goal grid (no grid is recorded while confused, and "You are
  confused." drops the record: a confused tunnel goes in another direction,
  `player-util.c:1369-1372`). borg-rs v15R clears the 3x3 around the Borg,
  which also unblocks other remembered rubble after one dig (one dig removes
  one grid, `cmd-cave.c:590-595`); the review of #1355 found it, so this
  carry is narrower than v15R.

The original four smoke games reproduced their keys with all three fixes enabled.

## Running poison in tactical decisions (#1083)

The registry holds **2561** parameters with this switch.

| Parameter | Default | Unit | Bounds | Reads |
| --- | --- | --- | --- | --- |
| `escape_phase_lost_poison_pending` | 1 | flag | 0–1 | `borg_poison.rs:94` |

The switch compiles and ships at 0. With it on, the Borg counts the HP
from the running poison timer using the engine's effective CON index.
The estimate assumes the current recovery rate and one HP per world tick
(`game-world.c:280–320,512–519`), before any damage reduction.

Phase uses the remaining HP for the adjacent fight, newcomer wait and
never-seen landing exception. Sampled landing damage still uses current
HP. The outmatched cure checks count pending poison toward the danger
threshold and use actual wounds for the minimum-loss threshold. The
combat cure still has to cover the immediate reply. Danger-based flight
uses the remaining HP, with a floor of zero. Poison without surrounding
danger remains a poison-triage decision.

The setting is a hypothesis for paired Zoo measurement.

## Ranged-only monsters: resistances, no reach block (#852)

The registry still holds **2352** parameters (none added). Owner,
2026-11-21, on #838: "keep caution_ranged_only off ... keep 1, 2, 4 and take
resistance into account; path finding is part of another concern"; and
2026-11-23, on mode 2: "if it is protected this mode needs not to apply".

- **`caution_ranged_only`** (flag, still compiled and shipped 0) no longer
  touches the flows: `in_reach_of_kept` reads only mode 2's immobile
  attackers, so the flows may pass next to a listed monster. No melee blow
  (`borg_thrust_damage_one`), no hunt walk (`borg_flow_kill`) and no flow
  step onto its grid (`spread_blocked`'s refusal of a kept monster's grid,
  `borg_play_step`'s refusal to walk into one)
  stay, as do missiles, spells and throws.
- **Resistances.** A listed monster is kept at range only while one of its
  blows has an effect the character is not protected from (`not_protected_from_all`),
  with `borg_danger_one_kill`'s mapping (`effect_protection`): `PARALYZE`
  `BI_FRACT`, `CONFUSE` `BI_RCONF`, `POISON` `BI_RPOIS`, `BLIND` `BI_RBLIND`,
  `TERRIFY` `BI_RFEAR`, and for poison also the temporary resistance
  (`temp.res_pois`, as `MONBLOW_POISON` reads it); every other effect (drains, theft, disenchantment,
  elements, hallucination) has none and keeps it. Plain damage (`HURT`,
  `NONE`) does not keep a monster that has another blow; an entry with only
  plain-damage blows stays kept, as listed (none of the 14 shipped has one).
  So a Free Action Borg may melee a floating eye, and a Borg resisting
  confusion a grey mushroom patch; a rot jelly (`EAT_FOOD`, `LOSE_WIS`) is
  always kept.
- **`caution_ranged_vs_immobile`** (mode, still compiled and shipped 0)
  takes the same protections into account, with no switch of its own (owner,
  2026-11-23): in modes 1 to 3 an immobile attacker with a blow that does
  more than plain damage, whose such blows the character is all protected
  from, is not handled at all (`immobile_handled`): not kept at range
  (`immobile_kept_at_range`), no step away and no confusion cure held next
  to it (`immobile_attacker_next_to`), not avoided by the step, not in the
  no-return rule. A Free Action Borg fights a floating eye, with ammunition
  or without. Plain-damage attackers (a grey mold) are handled as before.
  This changes mode 2 against borg-zoo#576's measurement only for a
  character with one of the five protections.

## Walking away from paralysing monsters (#1125)

The registry now holds **2479** parameters (2475 before; four added). Owner,
2026-11-23: "from paralyzing monsters it is necessary to walk away". From the
death of Half-Elf Necromancer 453254028 (CL3, 29 HP, DL1, borg-cemetery#141):
a floating eye forgotten by the anti-bounce reset was walked next to, and its
gaze (`blow:GAZE:PARALYZE`, no dice, `NEVER_MOVE`, speed 110,
`monster.txt:694-708`) kept the Borg paralysed from 29 to 0 HP. At its one
decision the Phase rule read "danger 0 without fear: the fight is not lost"
and it attacked. `mon-blows.c:1017-1025`: 3 + 1d(rlev) turns, failed by Free
Action or a saving throw, at least 1 damage on a paralysed player;
`player_timed.txt:216-222`: `NONSTACKING`. Without Free Action, standing next
to a paralyser as fast as the Borg is a fight lost at any HP. All four are
compiled and shipped 0; their values are hypotheses for the zoo (RULES 14).

- **`escape_paralyser_fight_lost`**: next to an awake known monster with a
  `PARALYZE` blow (27 races, `race_paralyses`), without Free Action
  (`BI_FRACT`), the Phase rule's fight is lost whatever the danger says, and
  the Phase Door is allowed. The early fight (`fight_before_flight`: attack
  on sight, the lone slow monster, the winning fight) waits for caution
  meanwhile (review of #1129). Notes: `# Phase rule: next to the paralysing
  <race> without Free Action: the fight is lost (#1125)`, `# Next to the
  paralysing <race> without Free Action: no early fight, caution first
  (#1125)`.
- **`caution_paralyser_step_away`**: next to a known paralyser that never
  moves (awake or asleep), without Free Action, the dungeon think's first
  action is a step to a grid out of every immobile attacker's reach and not
  more dangerous than here (`best_step_away_from`; toward the stairs with
  `caution_immobile_step_to_exit`), before the early fight, rests, cures and
  Phase Door. The anti-bounce test does not apply to it: the death's
  400-turn flow loop had raised the count past `caution_bounce_limit`, which
  refused every grid. No step count. Note: `# Stepping out of the reach of
  the paralysing <race>, no Free Action (#1125)`.
- **`caution_paralyser_no_reach`**: without Free Action, `spread_blocked`
  closes a known paralyser's grid and its eight neighbours to every flow
  (exploration, kills, takes, stair flights), moving or not, awake or asleep,
  and `borg_flow_enqueue_grid` seeds no destination there (review of #1129:
  a staircase next to the eye was still a goal); the Borg's own grid stays
  open. Shots from two grids still reach it.
- **`caution_remember_never_move`**: a `NEVER_MOVE` monster's record survives
  the anti-bounce reset (`borg_check_bounciness`, count 500-503) and the
  2000-turn expiry (`expire_kills`). Note: `# Keeping the never-moving <race>
  at (y,x) through the bounce reset (#1125)`.

The replay of 453254028 from birth (100,000 turns, the death's build
`d8b55d64` with this change) is one start, not a rate: off dies at 77,923
with the same keys; 1 alone, 4 alone, 2+3 and all four live to the cap; 2
alone and 1+2 die (the step is undone by the next flow, which the closure of
3 prevents); 3 alone plays the same game (the eye was already forgotten).

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `escape_paralyser_fight_lost` | 0 | flag | 0–1 | `borg_escape.rs:1296` |
| `caution_paralyser_step_away` | 0 | flag | 0–1 | `borg_caution.rs:2824` |
| `caution_paralyser_no_reach` | 0 | flag | 0–1 | `borg_caution.rs:2772` |
| `caution_remember_never_move` | 0 | flag | 0–1 | `borg_caution.rs:2783` |

## Waiting out a bad test potion (#1060)

Removed with experimental potion testing in #1213. See the
[original implementation](handover/2026-11-22-1060-potion-test-hold.md).

## Poisoned without a cure: escapes before the one-grid retreat (#934)

The registry now holds **2442** parameters (2441 before; one added). From the death of the
Half-Troll Ranger 829474344 (borg-zoo run 44950087466; Cemetery study
`studies/fastfrag-white-jelly-829474344`): a strategic retreat from a white jelly
and the next stair-flight step undid each other 74 times until poison killed it.
The zoo measures the switch (borg-zoo#654); its values are hypotheses.

- **`caution_poisoned_no_cure_retreat_hp_percent`** (percent of max HP, compiled
  and shipped 0). Poisoned, with no usable poison cure (Neutralize Poison or curing
  food, Cure Critical Wounds, Healing, *Healing*, Life, or a castable Cure Poison
  or Herbal Curing) and below that percent of the maximum HP, with an escape at
  hand (a staircase underfoot, or a Phase Door it can read or cast,
  `borg_fast_fragile::escape_available`): the escapes are tried before the
  strategic retreat; when they decline, the retreat goes on as usual, so no safe
  step is thrown away (review of #968). It uses only the Poisoned flag: the screen
  shows one grade (`player_timed.txt:255`). In 829474344 the Borg drank 12 CLW
  against poison (CLW cures none, `object.txt:3156-3173`) and never read its two
  Phase Doors. Notes: `# Poisoned, no cure, HP h of m (danger d): the escape
  before the retreat (#934)` and, when it declines, `... the escape declined, the
  retreat decides (#934)`. The estimate of the poison still to come, also asked in
  #934, is not built.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `caution_poisoned_no_cure_retreat_hp_percent` | 0 | percent of max HP | 0–100 | `borg_caution.rs:2373` |

## No retreat from a lone immobile neighbour melee kills quickly (#933)

The registry now holds **2441** parameters (2439 before; two added). From the death of the
Half-Troll Ranger 829474344 (borg-zoo run 44950087466; Cemetery study
`studies/fastfrag-white-jelly-829474344`): a strategic retreat from a white jelly
and the next stair-flight step undid each other 74 times until poison killed it.
The zoo measures the switch (borg-zoo#654); its values are hypotheses.

- **`caution_retreat_immobile_kill_turns`** (turns, compiled and shipped 0) and
  **`caution_retreat_immobile_danger_percent`** (100). The strategic retreat is not
  taken when the only known neighbour is an immobile attacker the Borg can melee
  (not afraid nor cursed with fear; the record young enough for this test and for
  the attack's own, `attack_max_target_age`), its expected melee damage a turn
  (the real hit chance and blows, without the targeting bonuses of
  `borg_thrust_damage_one`) kills it within that many turns, and the danger here
  from every monster over the fight stays below the percent of the HP (review of
  #967). It extends the one-blow exemption (`borg_adjacent_kill_in_one_blow`). In
  829474344 the 25-HP white jelly was never attacked: `borg_caution` retreats
  before `borg_attack` runs. Note: `# No retreat: immobile <race> dies in N
  turns, danger D a turn here (#933)`. Unknown wands (the other half of #933) are
  left to #918.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `caution_retreat_immobile_kill_turns` | 0 | turns | 0–100 | `borg_caution.rs:2446` |
| `caution_retreat_immobile_danger_percent` | 100 | percent of HP | 1–1000 | `borg_caution.rs:2469` |

## No retreat after a run of retreats that the next step undoes (#932)

The registry now holds **2439** parameters (2436 before; three added). From the death of the
Half-Troll Ranger 829474344 (borg-zoo run 44950087466; Cemetery study
`studies/fastfrag-white-jelly-829474344`): a strategic retreat from a white jelly
and the next stair-flight step undid each other 74 times until poison killed it.
The zoo measures the switch (borg-zoo#654); its values are hypotheses.

- **`caution_retreat_oscillation_limit`** (retreats, compiled and shipped 0) and
  **`caution_retreat_oscillation_thinks`** (3). After that many moves away in a row
  that were undone (the Borg landed where it stepped, then came back to the
  grid it left or a neighbour of it, each within the thinks of the last, on one
  level; steps that keep going never count), the next is not taken; the
  escapes, the outmatched cure and the attack decide. In 829474344 the retreat
  and the stair flight undid each other 74 times; `bouncing()` acts only at
  70% HP or after 300 thinks without a rest. Note (once per think): `# No retreat: N moves away in a
  row from here were undone (#932)`.
- **`caution_retreat_oscillation_backaway`** (flag, compiled and shipped 0;
  #1023). With the limit on, the back-away (the step to the adjacent grid of
  least danger) joins the same run and is vetoed by it too. Seed 1512540769, a
  Human Priest among white worm masses, backs up from one grid and the stair
  flight walks back, mixed with retreats, until it dies. At 0 only strategic
  retreats count, as in the arms of borg-zoo#654.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `caution_retreat_oscillation_limit` | 0 | retreats | 0–1000 | `borg_caution.rs:2522` |
| `caution_retreat_oscillation_thinks` | 3 | thinks | 1–100 | `borg_caution.rs:2530` |
| `caution_retreat_oscillation_backaway` | 0 | flag | 0–1 | `borg_caution.rs:5379` |

## Stair flight keeps out of an immobile attacker's reach (#931)

The registry now holds **2436** parameters (2434 before; two added). From the death of the
Half-Troll Ranger 829474344 (borg-zoo run 44950087466; Cemetery study
`studies/fastfrag-white-jelly-829474344`): a strategic retreat from a white jelly
and the next stair-flight step undid each other 74 times until poison killed it.
The zoo measures the switch (borg-zoo#654); its values are hypotheses.

- **`caution_stairs_immobile_reach`** (flag, compiled and shipped 0). The weighted
  stair flight (`weighted_route`, `caution_stairs_flight_threat_weight` > 0) first
  runs its whole search, the clean-path check included, refusing every square next
  to a known immobile attacker (a `NEVER_MOVE` monster with blows: it hits only
  its eight neighbours, `mon-move.c:1586`, `1621-1644`); when that finds no usable
  route, the ordinary search decides (review of #965). Sleeping attackers count,
  and a record counts until the usual bookkeeping drops it. The danger weight
  charged a white jelly beside the route 2.9 steps at full HP, cheaper than the
  detour, and `dangerous_path_blocker` rates a blocker from the Borg's own square.
  Note, only when a flight step avoids a square the ordinary route would enter:
  `# Stair flight keeps out of the reach of the immobile <race> (#931)`.
- **`caution_stairs_immobile_reach_extra_steps`** (steps, shipped 20, read only
  with the flag on). The reach-free route is taken only when its cost (the
  `StairPath` cost, weighted danger included) is at most this many steps above
  the ordinary route's; a costlier detour leaves the ordinary route (second review
  of #965: a 180-step detour against a 2-step route). 0 = any cost. 20 is a
  hypothesis.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `caution_stairs_immobile_reach` | 0 | flag | 0–1 | `borg_caution.rs:2661` |
| `caution_stairs_immobile_reach_extra_steps` | 20 | steps | 0–250 | `borg_caution.rs:2667` |

## The unknown-potion test's HP floor, and a known cure (#1063)

Removed with experimental potion testing in #1213. See the
[original implementation](handover/2026-11-23-1063-potion-test-floor.md).

## Phase Door into unexplored grids, and the newcomer at range (#1066)

The registry now holds **2425** parameters (2419 before; six added: four,
then two after the review of #1075). From
the level-1 death review of track-p `206cf4e7` (borg-cemetery study
`lvl1-deaths-trackp-206cf4e7`): the Half-Troll Priest 694417276 read Phase
Door at 41/55 HP ("escape 1 emergency", **0 scary landing grids of 100**)
into an unexplored room with a shrieker and four cave spiders; the Half-Elf
Blackguard 2025089708 read it at 43/60 ("escape 3.3 danger fallback", 74 of
100, limit 75) and landed farther from the staircase.

Engine: Phase Door is `effect:TELEPORT`, `dice:10`
(`engine/angband/lib/gamedata/object.txt:2571-2581`). `effect_handler_TELEPORT` lists every
passable grid without a player trap (`has_teleport_destination_prereqs`,
`engine/angband/src/effect-handler-general.c:132-146`) at the distance nearest the wanted
one, and picks one uniformly (`:2600-2650`, `:2675`). What the player knows
of a grid plays no part. C's landing check (`borg_caution_phase`) skips an
unknown grid and draws another, so the 100 samples come from the known
grids only: a Borg beside an unexplored room counts the room as safe.

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `escape_phase_unknown_scary` | 0 | flag | 0–1 | `borg_escape.rs:1593` |
| `escape_phase_unknown_hp_percent` | 50 | percent of max HP | 0–1000 | `borg_escape.rs:1597` |
| `escape_phase_newcomer_wait` | 0 | flag | 0–1 | `borg_escape.rs:1380` |
| `escape_phase_newcomer_hp_percent` | 50 | percent of max HP | 0–1000 | `borg_escape.rs:1384` |
| `escape_phase_unknown_tolerance` | 75 | count | 0–1000 | `borg_escape.rs:930` |
| `escape_phase_newcomer_turn_percent` | 100 | percent of current HP | 0–1000 | `borg_escape.rs:1412` |

- `escape_phase_unknown_scary` = 1: in the Phase Door landing check (every
  site that asks `caution_phase`), a sampled grid never seen (`FEAT_NONE`)
  ends its attempt and counts as scary. The note adds how many of the scary
  grids were never seen. Only while HP is at least
  `escape_phase_unknown_hp_percent` of the maximum; below it the unknown is
  skipped as before (a real emergency). The teleport check
  (`borg_caution_teleport`, range 100) is unchanged. An unknown grid may be
  rock the engine never lands on, so the count errs towards refusing: next
  to much unexplored rock, a Borg above half HP may find no Phase Door.
- The same policy (`phase_unknown_policy`) reaches the Phase Door paths
  that sample no landing (review of #1075, finding 2). The critical and
  last-ditch phases (`PhaseCheck::MonsterNear`), the twitchy ones and
  fast-fragile with `fast_fragile_phase_landing` 0 (`PhaseCheck::None`)
  sample 100 landings the same way (`never_seen_landings`) and refuse when
  more than `escape_phase_unknown_tolerance` first meet a never-seen grid.
  A landing check under the policy records its never-seen count
  (`phase_unknown_seen`); the gate reuses it in the same think at the same
  grid (`gate_count`), so a refused emergency cannot be undone by a lower
  redraw in the critical fall-through (re-review of #1075). The record also
  carries that site's tolerance, and a reuse judges by the stricter of the
  two (#1094). An emergency at 50 that refused 60 never-seen landings is
  not undone by a gate at 75.
  Shoot N Scoot's own sampler (`borg_shoot_scoot_safe`) counts a
  never-seen grid as scary.
- `escape_phase_newcomer_wait` = 1: with `escape_phase_adjacent_rule`, when
  the rule judged the adjacent fight lost, it is not lost if HP is at least
  `escape_phase_newcomer_hp_percent` of the maximum, an awake known monster
  farther than one grid endangers the Borg where it stands
  (`borg_danger_one_kill` > 0), and #759's fight race (`fight_race`, the
  computation of `winning_fight`, now shared) **against the adjacent
  monsters alone** is winning. The verdict is then Fight: other escapes may
  still act, else the rule's counter-attack. Every refusal of the race
  stands: the Borg's own confusion, blindness, hallucination, cut or poison,
  a town-hunt target, an unseen attacker anywhere, unknown damage or HP.
  The race is computed only on a lost verdict, and only with the switch on.
  The next turn must be survivable too (review of #1075, finding 1). The
  race's HP a turn from the adjacent monsters, plus the danger of the
  monsters at range, must stay below `escape_phase_newcomer_turn_percent`
  of HP. That danger is read without fear when
  `escape_phase_lost_damage_only` is on, as the rule reads it. It is also
  the full possible one-turn damage (`full_damage`): no spell-frequency
  discount (`spell_frequency_discount`, lifted from `borg_danger` with the
  same arithmetic) and whole monster turns (re-review of #1075).
- Both switches compiled **0**. **Shipped 1** in `harness/borg.txt` since
  #1094 (owner, 2026-11-23: "I would put both of escape_phase at 1 and
  merge"); the four tuning values ship at their compiled defaults.
  Hypotheses: no zoo measurement chose them (RULES 14; #1073).

## Attack on sight prices poison and drain blows (#1010)

The registry now holds **2415** parameters (2414 before; one added). A
follow-up of #878. `fight_incoming_with` already counts every blow's dice in
`hp_per_turn`, but any effect beyond HURT, ACID, ELEC, FIRE, COLD and NONE
sets `unknown_damage`, and attack on sight's target test
(`category_attack_safe`) refuses such a target. So the shipped entries
`white worm mass | 50 | | attack,breeders | breeder` (CRAWL:POISON:1d2) and the
yellow worm mass (CRAWL:LOSE_DEX:1d3) never act: in #878's named-case arms the
breeder entry fired for mice, lice and green worm masses, never for a white
worm mass.

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `caution_attack_price_status_blows` | 0 | flag | 0–1 | `borg_caution.rs:5011` |

- 1: the target test prices the blows that hurt without stopping the Borg
  fighting (`status_blow_priced`): POISON, LOSE_*, EXP_*, EAT_*, DISENCHANT,
  DRAIN_CHARGES, each dealing its dice (`monster_damage_target`,
  mon-blows.c:564-1080). POISON adds its timer: 1 HP a world tick
  (game-world.c:513-515, 1080-1081), each hit adding 5 + randint1(rlev) ticks
  (mon-blows.c:683-684), so a poisoner in contact costs `10 / energy` HP a
  Borg turn, none when poison is resisted. PARALYZE, CONFUSE, BLIND, TERRIFY,
  HALLU, SHATTER, BLACK_BREATH and spells of unknown damage still refuse the
  target. Only attack on sight's target test reads it: the winning fight and
  the town hunt also need a HURT-only certificate (`unknown_fight`) and are
  unchanged. Compiled and shipped **0**. A hypothesis (RULES 14).

## The breeder stand pause and boost on the danger without fear (#1009)

The registry now holds **2413** parameters (2411 before; two added). A
follow-up of #878. With `caution_breeder_stoppable` (shipped on through
`caution_breeder_policy = 3`), `note_breeders_stoppable` pauses the stand for
a think when the danger here reaches the HP (`breeders_in_danger`); a paused
stand lets `may_move_away`'s retreat and back-away act. The hard-breeder-fight
boost (`caution_breeder_boost_danger_tenths`, 5: danger ≥ HP / 2) reads the
danger too. Today both read it with its fear prices: one white worm mass next
to the CL3 Mage 461220874 is danger 32 against HP 20 (poison fear 10, then
+150% for a breeder, plus the fear maps). With these switches they read the
damage-only danger, 2. #878's two damage-only switches did not reach these
tests.

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `caution_breeder_danger_damage_only` | 0 | flag | 0–1 | `borg_caution.rs:7501` |
| `caution_breeder_boost_damage_only` | 0 | flag | 0–1 | `borg_caution.rs:8272` |

- `caution_breeder_danger_damage_only` = 1: the stand pause reads
  `borg_danger_damage_only` (#878) at horizon 1, as before. The stand holds
  where the fear priced it away, so the retreat and back-away stay off.
- `caution_breeder_boost_damage_only` = 1 (split off after the review of
  #1012): the boost reads it at `caution_danger_horizon`, the horizon of the
  `pos_danger` it replaces. The damage-only danger can only be lower, so the
  boost **fires less**: against one white worm mass it stops firing (2 x 10
  is below 20 x 5). Measured apart from the pause.
- Each site computes only the danger it reads (`pick_danger`); the boost's
  only once it is otherwise due (on, standing). The level-lost verdict
  (births against kills) does not read the danger and is unchanged. Both
  compiled and shipped **0**. Hypotheses (RULES 14).

## The lone-slow attack on a level lost to breeders (#1008)

The registry now holds **2411** parameters (2410 before; one added). A
follow-up of #878, from checking its switches against the shipped breeder
policy (`caution_breeder_policy = 3`). `lone_slow_attack` runs in
`fight_before_flight`, after `borg_check_breeders` has set the leave and flee
goals and before the flight, and read neither `breeders_lost` nor the stand;
the scary list's breeder attack entries read both (`attack_on_sight_reason`).

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `lone_slow_breeder_lost` | 0 | flag | 0–1 | `borg_lone_target.rs:110` |

- With `lone_slow_attack` on and this at 1, the lone rule does not attack a
  breeder (MULTIPLY) while the level is lost to breeders (`breeders_lost`:
  more known than `caution_breeder_hunt_max_count`, or the colony cannot be
  stopped, `note_breeders_stoppable`). Needs `caution_breeder_stoppable` = 1
  (shipped through `caution_breeder_policy = 3`): `breeders_lost` is set only
  there, so with it 0 the switch never fires. The breeder policy's leave decides
  (stairs, then Recall after `caution_breeder_lost_recall_turns`). Other
  monsters, and a level not lost, are unchanged. Compiled and shipped **0**.
  A hypothesis: no measurement chose it (RULES 14).

## Retreat and back-up refuse a dead end (#881 part 2, #1045)

The registry now holds **2405** parameters (2403 before; two added). Owner,
2026-11-22: "start on part 2, the dead-end retreat" (#881, now in P8).

`retreat` takes the nearest viewable "happy" grid of lower danger, and
`back_away` the adjacent grid of least danger. Neither has any notion of a
way out. In a one-exit lattice room every square is happy (the pillar cases
of `borg_happy_grid_bold`). Priest 399497898 (borg-zoo run 44924461733)
made 47 retreats and 27 back-ups after turn 62900 inside the room and never
left it. It reached the dead-end tip 25 times and died to white worm masses.

- **`caution_retreat_dead_end`** (mode, 0). It applies on a dungeon level
  with a known breeder within `danger_monster_max_distance` grids of the
  Borg. The **way out** is every known floor grid at least
  `caution_retreat_dead_end_distance` grids from every known breeder, plus
  every known staircase. Paths run over known floor only: unknown grids
  count as walls, and monsters, which move, are ignored.
  - 1: refuse a **dead end**, a grid whose every known path out passes
    through the Borg's own grid. This happens only where the Borg's grid is
    the only link: a corridor's end, or a pocket behind a single square
    (the whole branch behind it). In a lattice room every square has two
    or more links, so mode 1 refuses nothing there.
  - 2: also refuse a grid farther from the way out, by known path, than the
    Borg's own grid. In the priest's room this is the mode that acts. The
    review of #953 replayed the priest's 74 recorded decisions against the
    rule, using the study's maps: mode 1 refuses 0 of 47 retreats and 0 of
    27 back-ups; mode 2 refuses 25 and 11.
  - Both refuse a grid the Borg can see but has not mapped (`FEAT_NONE`):
    it is not known floor, so it has no known path out. This is the
    perception gap of #881 part 3.
  - The rule refuses a retreat's target and its first step, and each
    back-up grid. It refuses nothing when the Borg has no known path out,
    or already stands on the way out.
- **`caution_retreat_dead_end_distance`** (grids, 6). This is the same
  radius as `caution_breeder_exit_distance` (the study's `D_CLEAR`), set on
  its own.

Not changed: the flights (part 1, `caution_stairs_flight_unknown`), the
breeder exit, and slow crowds without breeders. A refused grid leaves the
retreat or back-up to its other candidates, or to the rest of
`borg_caution` (fight, escapes) when none is left. Hypotheses: no
measurement chose a mode or a distance (RULES 14).

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `caution_retreat_dead_end` | 0 | mode | 0–2 | `borg_caution.rs:1645` |
| `caution_retreat_dead_end_distance` | 6 | grids | 1–100 | `borg_caution.rs:1648` |

## Stair flights through unknown grids (#881)

The registry now holds **2403** parameters (2401 before; two added). Owner,
2026-11-22: track P, part 1 of #881 first, shipped off (now P9: new
capabilities merge into `track-p` only shipped off).

`weighted_stair_path` (the route of every weighted stair flight, shipped
with `caution_stairs_flight_threat_weight = 5`) entered a grid the Borg's map
holds as unknown (`FEAT_NONE`) for one step, like floor: `spread_blocked`
refuses unknown grids only when `avoid` or desperate, and the down flights
pass `avoid: false`. Unseen rock between the Borg and the target looked like
a shortcut. Priest 399497898 (borg-zoo run 44924461733, [study](https://github.com/diegoami/borg-cemetery/blob/claude/modest-knuth-w7k1hg/studies/worm-pocket-399497898/README.md)):
in a one-exit lattice room 58 of 68 committed flight paths crossed granite
north of the room, so the priest reached the dead-end tip 25 times and died to
white worm masses.

- **`caution_stairs_flight_unknown`** (mode, 0). 0: one step (today's
  play; it adds exactly 0 to every grid's cost, so mode 0 cannot change
  play). 1: one step plus `caution_stairs_flight_unknown_steps`. 2: refused;
  the flight walks known grids only.
  - **Where it acts.** The rule acts on the **down** flight
    (`avoid: false`). The **up** flight below CL 36 in the light already
    refuses unknown grids through `avoid`, and the **desperate** walk
    refuses them through `spread_blocked` unless twitchy, so mode 2 does not
    change those two (review of #897, F6).
  - **Mode 1 only re-ranks routes.** The search has a move limit and no
    cost ceiling, so pricing never removes a route. The reachability test
    answers as under mode 0.
  - **Mode 2 also changes three flee decisions** (review of #897, F1). The
    flee rules' reachability test (`stair_reachable` → `stair_flow_reaches`
    → `weighted_stair_reachable`) asks the same search. A staircase
    reachable only through unknown grids is therefore "not reachable", and
    when no staircase is reachable through known grids:
    - `stairs_before_recall` (`caution_flee_stairs_before_recall`, shipped
      1) no longer holds Word of Recall back, so a fleeing Borg reads Recall
      instead of walking to the stairs;
    - `scary_ranged_no_stairs` (`caution_scary_ranged_no_stairs`, shipped 1)
      lets `borg_attack` shoot an awake monster in view on a scary level;
    - `ranged_before_recall` (same switch) prefers shooting to Recall.

    Mode 2 is therefore a route rule plus a change of when the Borg recalls
    and shoots. borg-zoo#642 measured it with this coupling.
- **`caution_stairs_flight_unknown_steps`** (steps, 5; the issue's 3–10).
  With the shipped `caution_stairs_flight_threat_weight = 5`, a grid whose
  danger equals the current HP costs 100 + 500 = 6 steps, and an unknown grid
  under mode 1 costs the same: 5 makes an unknown grid as expensive as the
  most dangerous grid the flight prices. The match holds only while the
  weight stays 5 (review of #897, F7).

Not changed: the unweighted stair flows (weight 0), exploration flows,
retreat and back-up (#1045, #881 part 2), and the perception gap at 28,147
(#1043).
Hypotheses: no measurement chose a mode or a step count (RULES 14).

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `caution_stairs_flight_unknown` | 0 | mode | 0–2 | `borg_caution.rs:9437` |
| `caution_stairs_flight_unknown_steps` | 5 | steps | 0–100 | `borg_caution.rs:9437` |

## Testing unknown potions when safe (#983)

#1213 removes experimental quaffing and the recovery hold after a test.
The existing town planner selects a sale for an unknown flavour when a shop
accepts it (`unknown_flavour` and `Disposition::Sell` in
`borg_town_utility.rs:622`). The engine's sale marks the kind as flavour-aware
(`engine/angband/src/store.c:1948` and `obj-knowledge.c:2284–2292`), so selling
one copy identifies the remaining copies of that kind. The
[native regression](../engine/tests/test_unknown_consumables.py) covers the
sale and use of known items. Old profiles and environment overrides may
still contain the seven retired `item_test_unknown_*` settings. The parser
ignores those settings.

## Kill-on-sight HP floor (#969)

One parameter added. Track-p's baseline at 9085c266 (zoo run 45028029063)
had 11 of 28 deaths by a grey mushroom patch: #869's `kill-on-sight` entry is
attacked before the cures and Phase Door with no test of the Borg's own HP,
and confused a swing reaches it 11/32 of the time (`player_confuse_dir`).

- **`attack_kill_on_sight_min_hp_percent`** (compiled 0, **shipped 50**):
  below this percent of max HP a `kill-on-sight` entry is not attacked on
  sight when a known Cure Light, Serious or Critical Wounds is in the pack or
  an escape is at hand (stairs underfoot, up or down, or a readable Phase
  Door: `borg_fast_fragile::has_cure`, `escape_available`). The floor only
  stops the attack on sight; the ordinary caution may still decline the cure
  (its own heal gates), so the Borg may neither attack nor drink. With
  neither at hand the attack goes on. 13 named replays: 13 deaths at 0, 1 at
  50 (borg-zoo#665 measures it).

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `attack_kill_on_sight_min_hp_percent` | 0 | percent | 0–100 | `borg_fight_attack.rs:7117` |

## The cure the kill-on-sight floor counted (#1064)

One parameter added. With #969's floor alone, Druid 781905420 (CL1, 12 HP,
8 CLW; track-p `206cf4e7` and `7a466d73`, borg-zoo run 45070528012) was
confused next to a grey mushroom patch at HP 5/12: the floor declined the
attack on sight because a cure was carried, #867's hold then declined the
confusion cure because the attack should come first, and the Borg walked
confused until it died, two steps from the stairs.

- **`attack_kill_on_sight_floor_cure`** (compiled 0, **shipped 1**): when the
  floor declines the attack on sight, the cure it counted is drunk in that
  think, before the flight (confused: Cure Serious, then Critical, which cure
  the confusion, `object.txt`; then Cure Light, which heals 20 and shortens the confusion by 20 turns; not confused,
  the cheapest first), and #867's hold does not apply to a confuser the floor
  declines. The potion is not drunk when it does not outlive the next turn
  (the damage-only danger at the Borg's grid, #878, at or above its HP plus the heal, capped at
  the HP missing) and an escape is at hand: the floor takes the escape in the
  same think (the stairs underfoot, or Phase Door through `phase_door`'s own
  gates, site `kill-on-sight floor`), and drinks after all when neither can
  be used
  (review of #1082). With an escape only (no cure potion) the floor itself
  drinks nothing, and the caution re-evaluates its cures with the hold lifted:
  a cure the floor does not count, such as a Cure Mind mushroom, may be taken.
  A hypothesis until the zoo measures it (RULES 14).

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `attack_kill_on_sight_floor_cure` | 0 | flag | 0–1 | `borg_fight_attack.rs:7134` |

## A lone slow monster, danger without fear, the reserve spell's faint (#878)

The registry now holds **2385** parameters (2376 before; nine added). From
the Human Mage 461220874's death (borg-zoo run 44936494812, csw arm,
da097a76; [borg-cemetery case](https://github.com/diegoami/borg-cemetery/blob/claude/trusting-turing-puk2no/runs/2026-11-22-reborn-confusion-csw-mage-461220874/README.md)):
one white worm mass (speed +0, 10 HP, `CRAWL:POISON:1d2`, MULTIPLY;
monster.txt:677-692) next to a CL3 Mage at HP 20/20, SP 5/5. The core ranked
Magic Missile first, but `borg_caution` retreated ("32 > 1") and the Phase
rule read Phase Door at "danger 32". Danger 32 is mostly fear: 1d2 gives 2,
`danger_monblow_poison_fear` adds 10, the breeder bonus
(`danger_breeder_melee_extra_tenths` 15, below CL20) +150%, the fear maps 2.
Later, at SP 0, the reserve spell fainted the Mage 11 times next to biting
worms.

On 2026-11-22 the owner chose to ship six overrides from the `all` arm
of [borg-zoo#626](https://github.com/diegoami/borg-zoo/issues/626#issuecomment-7083176441)
in #1047. The three smoke games in the suite at the time
(`smoke-warrior-1`, `smoke-mage-2` and `smoke-priest-3`) all changed from
the pre-bundle reference, which #1047 re-recorded. The suite gained
`smoke-mage-overexert-4` later in #1058. The development comparison on
`296adfbf` recorded 13 deaths
with the bundle and 25 in control over 900 starts (20 rescued, 8 newly
killed, exact McNemar p = 0.036). The
[fresh confirmation on that specimen](https://github.com/diegoami/borg-zoo/actions/runs/45079673617)
recorded 48 deaths with the bundle and 38 in control over 1,800 starts per
arm, with one control timeout. The lead did not confirm.
[borg-zoo#699](https://github.com/diegoami/borg-zoo/issues/699#issuecomment-7088624021)
tested the bundle and its parts on `206cf4e7`: 9 deaths with the bundle
and 8 in control over 540 starts. The bundle remains shipped by the owner's
decision. The contribution of each setting remains uncertain.

The shipped profile sets these six overrides in `harness/borg.txt`.

| parameter | shipped |
|---|---:|
| `lone_slow_attack` | 1 |
| `escape_phase_lost_damage_only` | 1 |
| `attack_reserve_spell_damage_only` | 1 |
| `attack_reserve_faint_percent` | 25 |
| `caution_unseen_bump_phase_turns` | 20 |
| `caution_unseen_bump_phase_min_danger` | 5 |

The other three settings use their compiled defaults. The radius is 3,
the cast limit is 2 and the damage threshold is 25 percent.

#1057 subsequently shipped `attack_reserve_spell_overexert = 0`. The
reserve-spell danger and faint guards still have the values above. The
over-mana cast is blocked before either guard can affect it.

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `lone_slow_attack` | 0 | flag | 0–1 | `borg_lone_target.rs:94` |
| `lone_slow_radius` | 3 | grids | 1–20 | `borg_lone_target.rs:71` |
| `lone_slow_casts` | 2 | uses | 1–10 | `borg_lone_target.rs:130` |
| `lone_slow_damage_percent` | 25 | percent of HP | 0–1000 | `borg_lone_target.rs:130` |
| `escape_phase_lost_damage_only` | 0 | flag | 0–1 | `borg_escape.rs:1264` |
| `attack_reserve_spell_damage_only` | 0 | flag | 0–1 | `borg_fight_attack.rs:4091` |
| `attack_reserve_faint_percent` | 0 | percent of HP | 0–1000 | `borg_fight_attack.rs:4025` |
| `caution_unseen_bump_phase_turns` | 0 | game turns | 0–100000 | `borg_caution.rs:11250` |
| `caution_unseen_bump_phase_min_danger` | 0 | danger | 0–100000 | `borg_caution.rs:11250` |

1. **Attack on sight, a lone slow monster** (`lone_slow_attack`, new module
   `borg_lone_target.rs`). In `fight_before_flight`, after attack on sight
   and before the winning-fight test, so before retreat, back-away and every
   Phase Door site: exactly one awake, recently seen monster within
   `lone_slow_radius` grids, in view, not faster than the Borg
   (`forecast_monster_speed` against `player_combat_speed`). Its best
   **ranged** attack (`focused_ranged_attack`: missiles, throws, spells,
   devices, activations, among the kinds its scary-list entry allows) must
   kill it (HP left over the expected damage a turn, fail rate included,
   rounded up) in at most `lone_slow_casts` uses that the mana, charges or
   missiles pay for (a cast beyond the mana is not counted), and the
   target's expected blow damage (`fight_incoming`: hit points, no fear
   prices) over those turns must stay below `lone_slow_damage_percent` of the
   current HP. The other monsters' danger gate of attack on sight still
   applies (`category_attack_safe_with(.., false)`). The spell counterpart of
   `borg_adjacent_kill_in_one_blow` (melee only). Poison taken over time is
   not counted.
2. **Danger without fear** (`params::damage_only`, `borg_danger_damage_only`).
   Inside the scope, `borg_danger.rs`'s parameter reads (`danger_value`) give 0
   for every `danger_*_fear` and `danger_*_fear_<n>` price (114; not the flag
   `danger_hunt_breeder_no_acid_fear`: a switch is never zeroed) and the five
   breeder and friends bonuses (`danger_breeder_*_extra_tenths`,
   `danger_friends_*_extra_tenths`), and `borg_danger` skips the regional and
   monster fear maps. Everything else (dice x sides, monster moves, the
   minimum energy, sleep and confusion) is unchanged: it is the danger's own
   hit-point part, not an expected-damage model. `params::value` itself is not
   touched (its size decides what the release unit tests link: a larger
   `value` made `easy_escape_with`'s test reach the engine).
   `escape_phase_lost_damage_only` uses it for the Phase rule's "lost"
   verdict (tests 0, 1 and 2); `attack_reserve_spell_damage_only` for the
   reserve spell's "must be dangerous" test.
3. **No faint next to what bites** (`attack_reserve_faint_percent`). Casting
   `oops` mana short faints the caster `randint1(5 x oops + 1)` world ticks
   (player-spell.c:541-553, player-util.c:835-842), mean `(5 x oops + 2) / 2`
   world ticks (the counter falls once every 10 game turns, game-world.c:651,
   :1080), that is `energy / 10` Borg turns a tick for the Borg's speed.
   The reserve spell is refused when the expected blow damage of the awake
   monsters over that mean reaches the percent of the current HP: each from
   the turn it can reach the Borg (distance − 1 steps at its speed, the
   distance the reserve spell's loop uses: the larger axis; a monster that
   never moves only when adjacent), the target (the one monster that loop
   found within `attack_reserve_spell_near_distance`) only by the cast's
   fail rate, since its kill is what the cast gains. The engine faints the
   caster whether the cast works or fails (the mana block follows the fail
   test in `cast_spell`). The same over-exertion also risks CON
   (`player_over_exert(.., PY_EXERT_CON, 50, 0)`, player-util.c:824-831: a
   50% chance to lose a point, a quarter of those permanent, about 12.5% a
   cast): the gate prices only the faint's HP damage, so refusing the cast
   also spares that, and `faint25` is read as an HP-damage gate.
4. **`danger_breeder_melee_extra_tenths`** is already a setting (15: +150%;
   the comment "extra 50%" in `danger_one_kill` and in C's
   borg-danger.c:2422-2425 does not match). Arms 5 and 15 need no code.
5. **The unseen-bump Phase Door, fresh and with danger**
   (`caution_unseen_bump_phase_turns`, `caution_unseen_bump_phase_min_danger`).
   `caution_unseen_bump_turns` (200 shipped) keeps a bumped grid occupied;
   the Mage read its last Phase Door 132 game turns after its bump, at danger
   0. With these, the Phase Door needs the bump at most that many game turns
   old, and the danger here at least that much; the detection and oil
   responses are unchanged.

## Confused attack on the grey mushroom patch, shipped (#901)

No parameter added; shipped values changed. Owner, 2026-11-22, after #867
and #869: "once you are close to him, you attack with your best attack";
then, for the point-blank divisor, "override that setting for classes that
are supposed to melee ... melee is infinite, flasks are not".

- **`attack_confused_by_direction`** 0 → **1** (compiled 0). Confused, the
  Borg also throws, shoots and uses wands, rods and staves at an adjacent
  monster, by direction key, at the 11/32 confused aim; the cure waits next
  to an immobile non-unique confuser while an attack is open. See "Confused
  attacks by direction (#867)" below.
- **`attack_throw_point_blank_divisor`** 0 → **1** in the common file, with
  **0** for Warrior, Blackguard, Paladin and Rogue (their class files). 0
  inherits `attack_arrow_point_blank_divisor` (5; Rogue 3).
  - At 1 an adjacent non-unique throw rated with `attack_throw_as_melee` is
    not divided in the ordinary attack chooser (#870), so a caster throws oil
    at point blank. Attack on sight already bypassed it.
  - The engine's flask: 1d4 x 3 (`THROWING`, 2 + weight/12) x 3 (`EXPLODE`,
    `player-attack.c:1296`), about 22 a hit.
  - At 1 for everyone, the smoke Warrior (CL2-3, the starting Dagger, 1d4)
    threw oil at an adjacent white worm mass, rated 84 against a full round
    of blows' 43. The melee classes keep the penalty: a workaround until
    flasks are spent only when needed (#912).
- Unchanged and kept 0: `caution_ranged_vs_immobile` (a confused step away
  would pre-empt the attack, #896) and `caution_ranged_only`.

Not measured: borg-zoo#636 (arms `confused` and `confused-pb`; the class
split is not one of its arms). Shipped on the owner's decision before the
measurement; a hypothesis until the zoo reports (RULES 14).

## Confused attacks by direction (#867)

The registry now holds **2374** parameters (2373 before; one added). Owner,
2026-11-21, from the play pack of borg-zoo#581's Gnome Necromancer
459443830: confused next to a grey mushroom patch, the owner threw flasks of
oil by direction and the second one killed it, where the Borg only swung and
walked into walls. Then: "attack must be dependent by class ... It should
choose the best attack available, and in case of mage without spells, that
would be the flask", and "if it has a wand/rod that must be an option too".

- **`attack_confused_by_direction`** (flag, compiled and shipped 0). The
  engine refuses a confused player only spells (`player_can_cast`,
  `player-util.c:1102`) and scrolls (`:1182`). Melee (`cmd-cave.c:1301`),
  missiles (`player-attack.c:1350`), throws (`:1393`) and aimed devices
  (`cmd-obj.c:440`) pass through `player_confuse_dir`
  (`player-util.c:1353-1377`): a direction key is kept 25% of the time,
  otherwise one of the 8 directions is drawn, so the aim holds 11/32 of the
  time; a target (direction 5) is always redrawn. C forbids every item attack
  while confused (`cant_aim`). On, while confused but neither blind nor
  hallucinating:
  - throws, missiles, wands and rods are rated against an **adjacent**
    monster only, aimed at it (no offset aim), and sent by **direction key**
    (`# Confused: aiming by direction N, not at a target`), not at a target;
  - every aimed attack, melee included, is rated at the aim chance (its
    value times 11/32; the item attacks' damage and kills too, see below),
    so the usual chooser compares them on damage: a weak-armed caster with no spell throws oil, a fighter swings;
  - a staff needs no aim (`cmd-obj.c:431-441`) and keeps its full value;
  - next to an immobile monster whose blow confuses (`CONFUSE`, the grey
    mushroom patch's `SPORE:CONFUSE`), the confusion cure waits and the
    attack goes first, at both cure sites (`cure_held_for_attack`; owner: "I
    threw flasks at the patch immediately"): the patch, speed +10, confuses
    again before a cure is worth anything. Not while the moving monsters near
    are as dangerous as the HP left, not next to a unique (Wiruin), and only
    while `borg_attack`'s estimate has an attack to make (review of #868: a
    magic mushroom patch scares and makes the Borg hallucinate, leaving none);
    a heal for HP still runs.
  The aim chance also reaches `borg_attack_estimate`, the fight-or-flee
  tests' damage, for the item attacks only: a blow's damage there stays C's
  (full), so a confused fight that melee wins is judged as in C (review of
  #868); the blow's value is still weighted when the chooser compares it. Not changed: `ranged_means` (still no ranged means while
  confused), activations, rings and dragon armour (still stopped while
  confused by `cant_aim`, as in C; review of #868).

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `attack_confused_by_direction` | 0 | flag | 0–1 | `borg_fight_attack.rs:345` |

## Thrown objects at point blank (#870)

`attack_throw_point_blank_divisor` (0..1000, compiled **0**, no shipped
override) separates the native `attack_throw_as_melee` throw rating from
`attack_arrow_point_blank_divisor`. Zero inherits the resolved arrow divisor,
including class/profile overrides, so existing games retain their policy.
One removes the throw penalty; 2..1000 divide the damage before hit chance.
Only adjacent non-unique targets receive it. Arrows and legacy throws with
`attack_throw_as_melee = 0` retain their arrow divisor.

This is missile conservation policy, not an engine penalty: at `574b618c`,
`player-attack.c:156-165` subtracts distance from missile hit chance and
halves it against non-obvious targets; it has no adjacent damage divisor.
See the Strategy Manual, chapter 4 §4.11. The focused attack-on-sight /
fast-fragile planner already bypasses conservation policy, including this
penalty. This parameter does not change that planner's ranking of oil
against melee. A Zoo comparison is required before the owner chooses a
shipped override; no survival improvement is claimed.

## Kill on sight, with the attack kinds named (#869)

No parameter added (the registry still holds **2352**): a scary-list reason
and a field. Owner, 2026-11-21, after playing borg-zoo#581's Gnome
Necromancer 459443830 and Elf Necromancer 412975293 (both killed by a grey
mushroom patch; a flask of oil thrown while confused killed it in both):
"Always attack, confused or not. Unless there is something more dangerous",
"maybe should put it on another list", "add what type of attack are allowed:
melee, missiles, wands, picks the best one".

- **`kill-on-sight`** (a reason of an `attack` entry,
  `borg_fight_attack::KILL_ON_SIGHT`). `attack_on_sight` runs in
  `fight_before_flight`, before `borg_caution`'s cures and Phase Door; for
  this reason it drops the target's own damage test
  (`category_attack_safe_with(.., false)`, as #842 does for fast-fragile
  monsters), so it attacks confused or not; the other monsters' danger above
  HP x `caution_flee_danger_hp_multiplier` still stops it. Unlike
  fast-fragile, no heal ban and no fast-fragile escape.
- **Attack kinds** (an optional sixth field of an attack entry,
  `scary_list::ATTACK_KINDS`): `melee`, `missiles`, `throws`, `spells`,
  `devices` (wands, rods, staffs), `activations`, by
  `attack_preference::Family`; none named = all. `focused_attack` ranks only
  those, best first; it serves attack on sight, fast-fragile and the winning
  fight test (#759) for that monster.
- **Shipped:** `grey mushroom patch | 50 | | attack | kill-on-sight | melee,
  missiles, throws, devices` (monster.txt:545: speed +10, 2 HP,
  `SPORE:CONFUSE`, NEVER_MOVE), beside its inert #838 `ranged` entry. Confused,
  the attack is melee unless #867's `attack_confused_by_direction` allows the
  throw by direction.

## Ranged-only monsters (#838)

The registry now holds **2291** parameters (2290 before; one added). Owner,
2026-11-21: "a list of monsters to never melee ... and only attack from afar".
The named-list version of `caution_ranged_vs_immobile` 2, which borg-zoo#576
measured leaning worse (10 deaths against 6 on 540 starts).

- **`caution_ranged_only`** (flag, compiled and shipped 0). A scary-list
  entry `monster | up to CL | classes | ranged | reason` is a kind of its own
  beside `ignore` and `attack`: stored and replaced independently, removed
  with `monster | none | | ranged`, never a scare, and it takes a reason and
  no `breeders` flag. With the flag at 1, a listed monster, up to the level
  for the class, is **kept at range** as mode 2 keeps an immobile attacker:
  `borg_thrust_damage_one` gives no melee blow at it, the hunt skips it, and
  the flows keep out of its grid and the eight around it (a flow to the
  stairs may pass, never onto its grid; the Borg's own grid stays open so a
  flow can lead out). Missiles, spells, throws and devices still reach it,
  or it is left alone. Any listed monster qualifies, mobile ones too.
- **No step away.** The step away (`immobile_step_away`) is still the
  `caution_ranged_vs_immobile` switch's: the list is the "without step-away"
  arm of borg-zoo#576's comparison. A flow does not walk next to a listed
  monster it knows; one it first sees when adjacent is left by the next flow.
- **The shipped list** has the table of #838 (the 14 never-moving monsters to
  DL12 whose blows do more than damage: floating eye, grey, yellow, spotted
  and purple mushroom patches, the white, yellow, silver, rot, red and grape
  jellies, the radiation, disenchanter and bloodshot eyes), each up to CL 50
  for every class (a hypothesis, as #760's). The lines are inert at 0.
- **The floating eye is seen only when adjacent in a dark corridor.** A torch
  of light 2 lights radius `light - 1` = 1 (`cave-view.c:658`), so the eye
  appears in the grid the Borg has just stepped to, and its gaze (paralysis
  and damage) comes in the same game turn: no list can keep the Borg out of
  reach of an eye it has not seen (Ranger 1241679603 of borg-zoo#576). The
  list protects against an eye already known, on the level or in the
  detection the Borg cast.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `caution_ranged_only` | 0 | flag | 0–1 | `borg_caution.rs:2083` |

## Confusion (#837)

The registry now holds **2290** parameters (2283 before; seven added). Owner,
2026-11-21, from the three borg-zoo#566 deaths (a Mage and a Necromancer at a
grey mushroom patch, a Mage at a kobold shaman, each with Cure Light Wounds in
the pack). Every switch compiles and ships 0 (C); borg-zoo measures them.

- **`caution_confused_clw_cure`** (flag, 0). A Potion of Cure Light Wounds
  takes 20 turns off confusion (`object.txt`, `TIMED_DEC:CONFUSED`, dice 20),
  which clears a grey mushroom patch's 3 + 1d(level) turns
  (`mon-blows.c:1001`). On, it is a confusion cure after Clear Mind, Cure
  Serious and Critical Wounds, before a Healing potion, in `borg_heal`
  ("Fixing Confusion", levels 2 and 5) and in the cures at the end of
  `borg_caution`. C cures blindness with it only.
- **`caution_confused_cure_before_walk`** (mode, 0). 1: a confused Borg with a
  confusion cure in the pack does not start a "Desperate for Stairs" walk
  (75% of a confused Borg's steps go astray, `player-util.c:1353`); the cures
  at the end of `borg_caution` come first, unless the cure is held next to an
  immobile attacker (#646); "a cure in the pack" is what that chain would use
  (Clear Mind, Cure Serious Wounds, Cure Critical Wounds above
  `item_use_ccw_min_stock`, Cure Light Wounds with the CLW switch, a Healing
  potion, a Staff of Healing; not a Staff of Curing). 2: no such walk at all
  while confused, cure or not, held or not.
- **`caution_confusion_cure_when_stuck`** (flag, 0, with
  `caution_ranged_vs_immobile` >= 1). #646 holds the cure next to an
  immobile attacker whether or not a step out of its reach is possible; in a
  dead end, with every grid more dangerous or after the three tries, the Borg
  neither stepped nor cured and went on to melee confused. On, the cure is
  held only while `immobile_step_away` could still step (`# No step out of
  reach ... curing confusion anyway`).
- **`caution_immobile_step_mobile_first`** (flag, 0, with
  `caution_ranged_vs_immobile` >= 1). The step away ranks the grids out of
  the immobile attacker's reach by the danger from the monsters that move
  within two grids of the grid, then the stairs
  (`caution_immobile_step_to_exit`), then the least danger. Off, the stairs
  come first, so a grid next to a mobile monster can win for being a step
  nearer them.
- **`caution_immobile_no_return`** (mode, 0, with `caution_ranged_vs_immobile`
  >= 1; borg-zoo#576). After a step away from an immobile attacker, the flows
  (`spread_blocked`) do not enter its grid or the grids next to it while it is
  still known there (the grid still holds its kill and it is an immobile
  attacker). #576's two grey mold deaths (Necromancer 1203232169, Mage
  13040847) stepped away, then the next flow (`Flowing toward dark-3`) led back
  beside the mold; mode 2 does not keep a grey mold at range (its blows are
  plain damage), so `in_reach_of_kept` did not see it. 1: only while the Borg
  is below its full HP (it rests, then the usual rules decide again); 2: for the
  rest of the level. A flight to the stairs is not stopped.
- **`town_restore_life_reserve`** (count, 0). From maximum dungeon depth 12,
  a character without repeatable restoration protects this many known Restore
  Life Levels potions in town and in ordinary dungeon junking. A desperate
  full-pack clear can give up the stack. The town planner values each copy
  in the reserve at one quarter of its restore weight, with diminishing
  value for extra copies and separate value for a current drain. Depth 12
  is the grape jelly’s native depth. The reserve and its weights are
  hypotheses for measurement.
- **`town_confusion_cure_reserve`** (count, 0) and
  **`town_confusion_cure_reserve_percent`** (percent, 100). While the character
  is not confused, the first N confusion cures in the pack are a requirement
  as Recall's reserve is: each worth the percent of the restore weight,
  nothing past them. Only a full cure counts (Cure Serious or Critical
  Wounds, Clear Mind, a Curing staff: one unit each): not confused, the timer
  is 0, so a Cure Light Wounds (`TIMED_DEC`, clamped to the timer) supplies
  none, whatever `caution_confused_clw_cure` says (review of #843, F1; the
  Necromancer 2074919561 buying 9 CLW and no CSW is not explained by the
  reserve). 0 keeps the saturating curve, under which Cure
  Serious Wounds were bought, then stored at the Home (#710, #711).
- **`town_csw_reserve_percent`** (percent, default 0, shipped 100, #1162). After light, food,
  and the Phase Door reserve are covered, an affordable shop CSW can receive
  a bonus on the restore weight. Due Recall takes precedence. Carried full
  confusion cures count toward the first copy. The second copy gets one
  quarter of the bonus. The normal healing curve and budget still apply.
  The shipped weight and the second-copy fraction are hypotheses for a
  paired Zoo pilot.
- **The kobold shaman** (`monster.txt:1450`, DL3, 11 HP, speed +0, `WOUND |
  CONF | HEAL | MISSILE` 1 in 5): no setting, only two lines a zoo arm
  appends to the scary list (borg-zoo#228; `attack_on_sight` ships 1, so
  neither is in `harness/scary_monsters.txt`). **Attack:**
  `kobold shaman | 50 | | attack | confusing-caster`: a missile, spell or
  throw first (#760). **Leave:** `kobold shaman | 6-9`, a scare. A unit test
  (`kobold_shaman_arm_lines_parse_over_the_shipped_list`) parses both over
  the shipped list.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `caution_confused_clw_cure` | 0 | flag | 0–1 | `borg_caution.rs:2180` |
| `caution_confused_cure_before_walk` | 0 | mode | 0–2 | `borg_caution.rs:1277` |
| `caution_confusion_cure_when_stuck` | 0 | flag | 0–1 | `borg_caution.rs:2352` |
| `caution_immobile_no_return` | 0 | mode | 0–2 | `borg_caution.rs:2077` |
| `caution_immobile_step_mobile_first` | 0 | flag | 0–1 | `borg_caution.rs:2304` |
| `town_restore_life_spell_fail` | 20 | percent | 0–100 | `borg_town_capability.rs:6815` |
| `town_restore_life_reserve` | 0 | count | 0–10 | `borg_town_capability.rs:6808` |
| `town_confusion_cure_reserve` | 0 | count | 0–10 | `borg_town_capability.rs:2421` |
| `town_confusion_cure_reserve_percent` | 100 | percent | 0–1000 | `borg_town_capability.rs:2424` |
| `town_csw_reserve_percent` | 0 | percent | 0–1000 | `borg_town_capability.rs:2508` |

## Dark-entry detection exception (#796)

The registry now holds **2275** parameters (2273 before; two added).

- `light_hallway_repeat_guard=1` (shipped, compiled default 0). At 1,
  defense and exploration yield when the first eligible ray has the same
  observed terrain as the last beam queued from that square. At 0, historical
  fixtures can replay with the original clock and beam behavior.
- `light_detect_dark_entry=0` (compiled and shipped). At 1, the exception
  permits **Detect Monsters** and **Read Minds** below the regular level
  gate. A dungeon arrival or adjacent step must be on a non-glowing tile
  facing a ray of known floor into a grid still unknown beyond personal
  light. Existing detection coverage, cooldown and spell failure checks
  still apply. There is at most one exception cast attempt per panel per
  level, even if the spell fails.
- `light_detect_dark_entry_reserve_sp=2` (compiled and shipped). The spell
  must leave at least this many SP and enough for the cheapest learned,
  viable response among Phase Door, Teleport Self, Magic Missile and
  Nether Bolt. If no listed response is legal, there is no exception.
  The reserve also respects the two existing mana thresholds in
  `borg_recover` at the observed level and maximum SP, so the cast does
  not cross either threshold in that state.

Detect Evil and Seek Battle keep the level gate. The engine predicates
select non-invisible monsters for Detect Monsters, monsters with
`RF_SPIRIT` for Read Minds, evil monsters for Detect Evil, and
fear-susceptible monsters for Seek Battle
(`effect-handler-general.c:1858–1943`, `mon-predicate.c:83–172`).
The floating eye has neither `EVIL` nor `SPIRIT`, and is immune to fear
(`monster.txt:694–708`, `monster_base.txt:128–132`). Its CL1 Necromancer
also cannot know Read Minds before CL4 (`class.txt:1017–1025`).
The exception can protect a Mage or Rogue against a visible-species eye
while it is still unseen. The named Necromancer death cannot be prevented
by this spell eligibility change.

## First discretionary room-lighting cast (#1119)

The registry at Track P `20ac7d19` holds **2544** parameters with this flag
(2543 before).

Under the radius-one check, a first cast with the flag at 1 needs an
unglowing casting square or observed unglowing floor within the spell's
light sphere. Call Light reaches one grid and Light Room reaches two.
At 0, the first cast uses the previous behavior. Confirmed-cast suppression
and the newly observed floor rule apply at both settings. The harness ships 1.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `light_first_cast_require_dark` | 0 | flag | 0–1 | `borg_light.rs:284` |

## Opportunistic Scrolls of Light (#1273)

At 1, the Borg spends a carried Light scroll on a quiet, unglowing dungeon
square before choosing other local lighting. At 0, it uses the original
lighting and junk consumption rules for classes that use light. The Track P
profile uses 1. Necromancers discard the scrolls at either setting.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `light_scroll_idle_spend` | 0 | flag | 0–1 | `borg_light.rs:385` |

## Ranger Phase Door reserve regression (#797)

The Ranger check runs one fixed Half-Orc birth with reserve 0 and 2 and
weight 100 in both. It compares completed purchases before the first
departure, the Alchemist's stock and the first observed dungeon-contact
inventory. See [ZOO-INTERFACE.md](ZOO-INTERFACE.md#phase-door-observations-797)
for the additional receipt. The registry, compiled values and shipped
profile are unchanged.

## Resolved settings at birth (#798)

`settings-resolved.json` records the active class and every parameter
whose effective value differs from its compiled class default. The receipt
uses the decision core's parameter lookup after applying the class
override. See [ZOO-INTERFACE.md](ZOO-INTERFACE.md#resolved-settings-at-birth-798)
for the schema.

## Preparedness trace (#795)

The trace records each live preparedness check at dive and trip call sites.
A failed row carries the first rule evaluated that failed, its compared
values, and the original diagnostic text. The next observation links a
depth outcome to that check's think. No parameter changes. See
[ZOO-INTERFACE.md](ZOO-INTERFACE.md#preparedness-trace-795) for the schema
and trip-counting method.

## Walk out of a slower crowd (#690)

The registry now holds **2269** parameters (2266 before; three added).
Owner, 2026-11-19, on #675: file the general case the breeder work does not
cover. Surrounded by monsters slower than itself, with no escape item, the
Borg stood on one grid and meleed at the danger cap until it died
(borg-cemetery#78: a Blackguard in a yellow worm mass colony, speed 100
against its 110, with a grey mushroom patch adjacent, which kept #544's
breeder exit from applying).

- **`caution_slow_crowd_exit`** (compiled 0, shipped 0), tried in
  `borg_caution` right after #544's breeder exit: surrounded
  (`borg_surrounded`), the danger here at or above the HP, a monster
  adjacent, and every awake monster within `danger_monster_max_distance`
  either never moving (`NEVER_MOVE`) or slower than the Borg. The Borg then
  walks with the desperate flow (danger ignored, monster grids routed
  around) to the nearest known chokepoint (corridor or doorway, as the
  breeder exit's) **or staircase**, at least
  `caution_slow_crowd_exit_distance` grids from every monster within that
  reach; with none reachable, to the nearest other known open grid that
  far; with neither, the distance comes down by one, to 2. Noted
  `# Walking out of a slower crowd …`. (In the case, the nearest corridor
  was 115 grids away behind the worms, and by the end 19 worm masses left
  no grid 6 grids from all of them: without the open grids and the
  descending distance the rule found an exit but never walked.)
- **Slower** is energy per game turn (`extract_energy`, game-world.c), not
  the raw speed. The comparison uses base speeds. The threshold is the Borg's energy at least 100 +
  `caution_slow_crowd_exit_margin_percent` % of the monster's. Speed 110
  against 100 is 10 against 5; 110 against 105 is 10 against 7, slower at
  the default 25%, not at 50%.
- **Held** while an awake monster that moves fails the energy margin.
  The default danger horizon is 20 grids. Sleeping monsters do not veto
  the walk, but their positions still constrain exit grids.
- The breeder policy leaves this switch independent. At policy 3 the
  breeder hunt can pause for a dangerous turn, and the walk can act
  during that pause. Policy 4 can block paths near remembered breeders
  during flight. At policy 5 the breeder-only exit gets first try.
- A successful walk precedes the cornered fight and the escape block.
  It can replace a committed stair flow even when Phase Door is
  available. The owner kept this order for the comparison in #756.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `caution_slow_crowd_exit` | 0 | flag | 0–1 | `borg_caution.rs:7190` |
| `caution_slow_crowd_exit_distance` | 6 | grids | 1–100 | `borg_caution.rs:7219` |
| `caution_slow_crowd_exit_margin_percent` | 25 | percent | 0–1000 | `borg_caution.rs:7197` |

## Stair routes after a tactical retreat (#932)

`caution_retreat_reentry_ticks` (compiled default 0, range 0–128 Borg
thinks) keeps recently abandoned grids out of candidate staircase routes
after the Borg confirms each tactical retreat landed. The hold lasts only on the
same level while the abandoned grid still exceeds
the strategic retreat danger threshold. If the normal departure search
finds no route, the ordinary flight Recall gates still apply. A 128-think
window is a pilot hypothesis.

## Threat-weighted stair flights (#765)

The registry holds **2266** parameters. `GOAL_FLEE` stair
routes, including desperate walks and capped down-stair flights, and a
`GOAL_BORE` ascent while fleeing or leaving minimize the sum of
`1 + weight × danger / current HP` over the grids entered,
including the staircase. The route uses the Borg's one-move grid danger
estimate and blocks awake monster grids. Existing terrain, sneak and
breeder rules still apply. The down-stair cap counts moves.

The route is planned from the current observation. When a clean-path check
refuses the cheapest route, the flow searches the same stair set for the
cheapest route that passes the check. Mode 3 judges whether a monster is
ahead relative to each candidate staircase. Ranged-first reads the
selected weighted route on a desperate walk. A positive weight takes
precedence over the old grid danger gate and
`caution_stairs_flight_ignore_danger` on these flights. The compiled
weight is 0.

The shared profile ships weight 5 for every class (#786), with clean-path
mode 3, flight clean-path checks enabled, the fast-neighbor threshold at
50%, the Recall cure threshold at 30%, and the old flight danger gate
disabled. The mode 3 blocker threshold is 50% of current HP. Ranged-first
and the rising HP override ship at 0. [Zoo pilot](https://github.com/diegoami/borg-zoo/issues/524)

At a positive weight, only unoccupied staircases are eligible targets.
`caution_stair_parked_fallback` applies to legacy routing at weight 0.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `caution_stairs_flight_threat_weight` | 0 | extra steps at current HP | 0–100 | `borg_caution.rs:9297` |

## Phase Door first, unseen flavours, food and light (#761)

The registry now holds **2247** parameters (2240 before; seven added). Owner, 2026-11-20:
"we need to value phase doors much more, especially for rangers"; "increase
phase door and decrease value of flask all over the board"; "make sure it
picks it up". Every line ships at today's value (off or 100) — except
`town_phase_reserve` for the ranger, which ships 2 since #784 (owner,
2026-11-20, "for rangers put town_phase_reserve = 2"; the owner's
correction of an earlier paladin instruction, withdrawn before it merged);
the measuring
moved to borg-zoo, so the arms below are a request, not a recommendation.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `town_phase_reserve` | 0 (off) | count | 0–10 | `borg_town_capability.rs:2419` |
| `town_phase_reserve_percent` | 100 | percent | 0–10000 | `borg_town_capability.rs:2438` |
| `flow_take_phase_short_below` | 0 (off) | count | 0–20 | `borg_flow.rs:2779` |
| `flow_take_phase_first` | 0 (off) | flag | 0–1 | `borg_flow.rs:2779` |
| `town_unseen_percent` | 100 | percent | 0–10000 | `borg_town_capability.rs:1662` |
| `town_food_percent` | 100 | percent | 0–10000 | `borg_town_capability.rs:2396` |
| `town_light_percent` | 100 | percent | 0–10000 | `borg_town_capability.rs:2377` |

- **Phase Door in town:** a capability row, "phase" (`PHASE`), on its own curve
  (weight `borg_town_w_escape` times exposure, scaled by
  `town_phase_curve_scale_percent`). A scroll's first copy is worth about a
  third of the trip's escape weight, so a 1-gold arrow or a 20-gold potion
  outbids it. `town_phase_reserve` adds a second row, "phase reserve": the
  first N scrolls are a requirement, each worth `town_phase_reserve_percent`
  of the escape weight, nothing past N (as Recall's reserve, #557).
- **Phase Door on the floor:** `take_select` (`borg_flow_take.rs:513`) skips an
  item far from the stairs twice (the `flow_leash_take_*` checks, lines 582
  and 631). While the Borg holds fewer than `flow_take_phase_short_below`
  Scrolls of Phase Door in the pack (`carried_phase_scrolls`: a Phase Door
  spell or an equipped activation is not a scroll), a Phase Door is exempt
  from both; with `flow_take_phase_first`, when one is in reach it is the
  only object flowed to — and when that Phase-only flow reaches nothing, the
  dropped candidates are restored and the flow is tried once more
  (`borg_flow_take`, review of #778).
- **Unknown flavours:** the planner does not buy a flavour to learn it. The
  buy-to-identify weight (`borg_town_w_knowledge`) is forced to 0 in the live
  plan (`borg_town_shadow.rs:51`, `effective_params`; `borg_town_usefulness.rs:271`
  with the trip policy), and a ware serving only knowledge is not bought
  (test `a_flavour_unknown_ware_serving_only_knowledge_is_not_bought`). A shop
  lists true names: the plan values the real kind (`supplies`,
  `borg_town_capability.rs:519`). `{unseen}` only means the player has not seen
  the flavour, and the message after the purchase then names the flavour
  ("You bought 3 Gold Potions"). At birth every potion and scroll is unseen, so
  in 200 Ranger games every one of the unknown-potion purchases was priced
  20 gold (Cure Light Wounds) and the unknown scrolls 15 gold (Phase Door)
  (`dump.jsonl` purchase records: "Potions of Cure Light Wounds {unseen}").
  `town_unseen_percent` scales what any unseen shop ware supplies, Phase Door
  excepted (it has `town_phase_*`); it lowers unseen Cure Light Wounds and
  Cure Serious Wounds as much as unknown Resist Heat, and a ware whose supply
  scales to zero drops out of the plan (`Model::valid` keeps no zero-unit
  supply row; review of #778). For healing alone use
  `town_heal_curve_scale_percent` and `town_heal_reserve_hp_percent`.
- **Food and light per class:** `borg_town_w_food` and `borg_town_w_light` are
  settings of the common file with no per-class spelling.
  `town_food_percent` and `town_light_percent` are their per-class percent.

**Local check** (100,000 turns, the 200 Rangers of the zoo pilot and 50 of each
other class; paired by start; a handful of deaths, so the death counts are
within chance): the tables are in `docs/handover/2026-11-20-761-ranger-phase.md`;
borg-zoo measures the arms listed there.

## The basic kit (#840)

The registry now holds **2314** parameters (31 added: every `kit_*` setting). All the switches
ship 0: play is byte-identical to before until a setting turns one on. The
numbers are hypotheses taken from the issue's examples; borg-zoo measures them
before any ships (RULES 14).

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `kit_leash` | 0 | flag | 0–1 | `borg_kit.rs:201` |
| `kit_leash_min` | 1 | steps | 0–20 | `borg_kit.rs:314` |
| `kit_leash_power` | 1 | power | 1–4 | `borg_kit.rs:314` |
| `kit_max_level` | 15 | level | 1–51 | `borg_kit.rs:279` |
| `kit_band_split_level` | 5 | level | 1–51 | `borg_kit.rs:178` |
| `kit_cure_target` | 3 | count | 0–20 | `borg_kit.rs:180` |
| `kit_phase_target` | 2 | count | 0–20 | `borg_kit.rs:181` |
| `kit_cure_target_high` | 5 | count | 0–20 | `borg_kit.rs:180` |
| `kit_phase_target_high` | 4 | count | 0–20 | `borg_kit.rs:181` |
| `kit_missile_target` | 20 | count | 0–200 | `borg_kit.rs:182` |
| `kit_flask_target` | 5 | count | 0–100 | `borg_kit.rs:183` |
| `kit_light_turns_target` | 1000 | turns | 0–100000 | `borg_kit.rs:184` |
| `kit_food_target` | 3 | count | 0–20 | `borg_kit.rs:185` |
| `kit_weight_cure` | 1 | weight | 0–100 | `borg_kit.rs:191` |
| `kit_weight_phase` | 1 | weight | 0–100 | `borg_kit.rs:192` |
| `kit_weight_ranged` | 1 | weight | 0–100 | `borg_kit.rs:193` |
| `kit_weight_light` | 1 | weight | 0–100 | `borg_kit.rs:194` |
| `kit_weight_food` | 1 | weight | 0–100 | `borg_kit.rs:195` |
| `kit_descent_min_percent` | 0 | percent | 0–100 | `borg_kit.rs:202` |
| `kit_leave_danger_percent` | 0 | percent of HP | 0–1000 | `borg_kit.rs:203` |
| `kit_restock` | 0 | flag | 0–1 | `borg_kit.rs:204` |
| `kit_restock_below_percent` | 75 | percent | 0–100 | `borg_kit.rs:385` |
| `kit_restock_min_gold` | 50 | gold | 0–100000 | `borg_kit.rs:365` |
| `kit_restock_light_turns` | 0 | turns | 0–100000 | `borg_kit.rs:384` |
| `kit_start_reserve` | 0 | flag | 0–1 | `borg_kit.rs:420` |
| `kit_start_cure_reserve` | 3 | count | 0–20 | `borg_kit.rs:424` |
| `kit_start_cure_hp` | 20 | hp | 1–1000 | `borg_kit.rs:424` |
| `kit_start_phase_reserve` | 2 | count | 0–10 | `borg_kit.rs:420` |
| `kit_money_first` | 0 | flag | 0–1 | `borg_kit.rs:205` |
| `kit_money_first_max_level` | 2 | level | 1–51 | `borg_kit.rs:298` |
| `kit_money_leash` | 6 | steps | 0–250 | `borg_kit.rs:317` |

**The score** (`borg_kit.rs`): the weighted mean of five shares, each the
amount held over its target and capped at 1: cures (CLW + CSW + CCW), Phase
Door, a ranged option (the larger of launcher missiles over `kit_missile_target`
and flasks of oil over `kit_flask_target`; a Mage's Magic Missile and a
Necromancer's Nether Bolt count as met), turns of light (the wielded light and
the spares) and food. The core's own counts are used (`BI_AC*`, `BI_APHASE`,
`BI_AMISSILES` less the flasks it adds, `BI_AFUEL`, `BI_FOOD`), so a cure
spell, a Phase Door spell or a light that needs no fuel count as plenty.
Permille integers throughout, `kit_leash_power` an integer, so a game replays
from its keys.

**The leash** (`kit_leash`): `kit_leash_min + (C's leash - kit_leash_min) x
score^kit_leash_power` while the score is below 1, in the dungeon, up to
`kit_max_level`. C's leash is CL x `flow_leash_per_level` + `flow_leash_base`;
where C has none (the depth is well above the level) the kit still uses that
formula. The stair check of the hunts and item detours
(`borg_flow_far_from_stairs_dist`, both checks of `take_select`) is on at any
depth and level while the leash follows the kit; the bored growth of C's leash
is added after the scaling. The "wandered too far" return to the up stair
(`borg_think_dungeon`) uses the scaled leash too, never below 3 (the "close
enough" test would flap).

**Curiosity**: `kit_descent_min_percent` refuses a descent below DL1 while the
score is below it (`borg_prepared`: a descent from DL1 to DL2 and deeper;
the way out of town is never refused). `borg_prepared` is asked about many
depths (the power dives at +5, the recall probes at +20 and 60% of the
deepest level, 99), so the floor refuses every depth below the Borg's own,
not only the next, while the mode applies (CL up to `kit_max_level`); a depth
at or above its own is never refused, so it never keeps a Borg from going up
or to town; `kit_leave_danger_percent` takes the up
stairs under the Borg at the first danger of that share of its HP, as #614's
rule does for a Borg that has to recover, and starts a flight to the stairs
when it is off them (`borg_caution`).

**Remedies**: a, `kit_restock`: the kit is part of `borg_restock`
at any depth, once the purse has grown by `kit_restock_min_gold` since the
Borg left town (a trip that bought nothing is not repeated), with a
light-turns check (`kit_restock_light_turns`); b, `kit_start_reserve`: the
town planner reserves cures (`kit_start_cure_reserve` x `kit_start_cure_hp`
hit points, as `town_heal_reserve_hp_percent` does) and Phase Door
(`kit_start_phase_reserve`, as `town_phase_reserve`); c, `kit_money_first`: at
CL up to `kit_money_first_max_level`, short of kit and too poor, no descent
below DL1 and a leash of at least `kit_money_leash`, then a trip to town once
it can pay. b changes the shopping list only while its reserve (60 HP of cures at the defaults) exceeds the class's own `town_heal_reserve_hp_percent` reserve (a Ranger's 200% of max HP): about CL1–3, where all 20 replay cases live; it prices each reserved hit point as the class reserve does (a larger total, not a dearer HP), so arm b is that reserve and nothing else. c needs `kit_leash` for its leash and the town hunt
(`town_hunt`) and money scum (`borg_money_scum_amount`) stay their own switches.

## Ranged reserve and town hunts (#789)

The registry now holds **2280** parameters (2276 before; four added).

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `town_ranged_reserve` | 0 | count | 0–100 | `borg_town_capability.rs:2318` |
| `town_hunt` | 0 | flag | 0–1 | `borg_town_hunt.rs:22` |
| `town_hunt_ranged_bonus_percent` | 0 | percent | 0–1000 | `borg_town_hunt.rs:198` |
| `town_hunt_min_hp_percent` | 0 | percent of max HP | 0–100 | `borg_town_hunt.rs:140` |

The shopping reserve counts throw-ready oil and missiles for the equipped
launcher together. Oil allocated to lantern fuel stays available for light.
Purchases that fill the reserve come before other planned buys, after urgent
needs and inventory dispositions. Set `borg_param_town_ranged_reserve__<class>`
for a class override.

With `town_hunt=1`, the `town-melee-only` entries in the selected scary
list become hunt targets in town. The Borg checks the most dangerous
monster first. The #759 damage forecast governs attacks and approaches.
A ranged kill before contact can also qualify. The ranged bonus ranks
winnable attacks, and melee can still win the comparison. Below the HP floor
or in a losing close fight, the Borg tries the down staircase after emergency
caution and before the remaining flight actions. Farmer Maggot follows the
ignored-monster rule, including ordinary attacks when he blocks the way. See
`engine/angband/lib/gamedata/monster.txt:242–257,294–309,396–411,452–486` at
the engine pin for these monsters' attacks.

## Flight tuning after the Ranger deaths (#747, #749, #750, #751, #753)

Owner (2026-11-20), after the analysis of borg-zoo#488's 12 Ranger deaths
(main fde8025a): "we must fix the flight. My idea is to stop flight when
other monsters are IN BETWEEN the stairs, not close."

The registry now holds **2240** parameters (2234 on main, which carries #755
and #754; six added: five here and #743's `caution_stairs_clean_path_flee`,
section below; `caution_stairs_clean_path` gains modes 2 and 3). Six
switches, all compiled and shipped 0 = today (`caution_stairs_clean_path`
stays shipped 1):
- **`caution_stairs_clean_path` 2** (#751): the path test (`path_blocker`,
  `borg_flow_stairs.rs`) counts only a monster **on** the path, the staircase
  included. Mode 1 (#736) also counted one next to it, which made the
  monster next to the Borg "in the way" of an adjacent staircase
  (2095979189, wild cat). The mode is read inside `path_blocker`, so it
  applies to the desperate walk and to #743's check of every flight.
- **`caution_stairs_clean_path` 3** (#751, owner on 93034700: "he has to
  actually walk past his opponent"): on the path, or next to it (one of the
  8 grids around a grid of the path) and ahead of the Borg: nearer the
  staircase at the path's end, in grid steps (king moves), than the Borg.
  A monster standing on the walk always blocks (the review of #757 found a
  winding path where it did not; fixed, with a test). Mode 2 let a
  Necromancer at 11/11 HP walk past an adjacent apprentice to stairs 8
  steps beyond it, and it died on the way with 9 Cure Light Wounds, 6 Phase
  Door and 27 Flasks of oil. At mode 1 the same start reads Phase Door and
  kills the apprentice with two flasks. A monster next to the Borg but
  behind it, away from the stairs, does not block.
- **`caution_desperate_ranged_first_reach`** (#751, owner on 247597266: "he
  starts moving towards the cutpurse even if it has much better options,
  such as flask of oil, magic missile"): above 0, while the Borg has a ranged
  attack (`ranged_means`: a bow with ammunition or something to throw;
  spells are not counted) and no awake monster is adjacent, the desperate
  walk does not start toward an awake dangerous monster within this many
  grids of its path and nearer the stairs than the Borg (mode 3's test with
  a wider reach); "Stairs not reachable: X ahead, fighting at range", and
  the attack at range decides. The Mage had cast one Magic Missile, failed,
  and the lower danger estimate after it let the walk win.
- **`caution_desperate_fast_danger_percent`** (#747): "Desperate for Stairs
  (three)" doesn't walk while a faster monster is adjacent. Above 0, only
  when that monster's danger is at least this percent of the HP: a fruit bat
  (432972050) no longer cancels a walk to stairs 6 steps away.
- **`caution_desperate_fast_haste`** (#907): 1 compares the player's current
  engine speed with the monster's observed net speed in branch (three).
  Haste adds 10 and Slow subtracts 2 per level
  (`engine/angband/src/mon-move.c:1929-1934`). The speed uses the last
  observed Haste flag and Slow level. The #747 gate prices danger from
  the monster's base speed, so it can allow the walk even when observed
  Haste makes the monster faster than the player. Compiled and shipped 0
  use the legacy comparison. In the
  recorded Rogue 381988580 chase, the soldier's 109 became 119 versus
  the Rogue's 110.
- **`caution_desperate_walk_cost_percent`** (#908): above 0, refuse
  branch (three) when the selected up-stair route's move count times the
  expected contact cost reaches this percent of current HP. Price excess
  melee actions beyond one following action per step with current observed
  Haste and Slow. A refusal suppresses the immediate up-route handoff.
  The remaining caution choices use their normal order. Compiled and
  shipped 0 disable the check. The original Rogue's 13 steps at 4.5 HP
  per step cost 58.5 HP by this model. The value 100 is a trial hypothesis.
- **`caution_recall_cure_min_loss_percent`** (#749): C's buy-time cure while
  waiting for Recall (`borg-caution.c:2046`: less than 100 HP lost) is true
  at full HP for a low-level character, which drank 4 Cure Light Wounds at
  15/15 HP (432972050). Above 0, a cure needs at least this percent of the
  max HP lost.
- **`caution_rising_hold_min_hp_percent`** (#753): with #557's
  `caution_rising_hold_flee_descent`, walking home (rising) holds a flight
  off a down staircase unless the danger there is at least the HP. In
  214960633 the Borg stood on a down staircase at 2 of 47 HP, the danger on
  the staircase 0 (a grey mold next to it), and was held. Above 0, a
  fleeing Borg below this percent of its max HP is not held.
- **`caution_stairs_flight_ignore_danger`** (#750): a flight's stair flow
  (`GOAL_FLEE`, or any `GOAL_BORE` stair flow while fleeing or leaving: the
  bored walk up, the bored walks down and the powerdive) refuses no grid for
  its danger, as the desperate walk. (Review of #757: the gate checks the
  goal and the flight, not the direction; the measured runs had this
  scope.) In 807683971 a black naga two grids
  beside a clear corridor made the corridor's first grid "too dangerous" and
  the flight never reached the up staircase 8 grids away (a logging replay).

**On the 12 Ranger deaths** (fde8025a with the four switches; off replays the
zoo's keys 12/12): each alone saves two games (#747: 1222599014, 432972050;
#749: 1583605217, 432972050; #750: 225452245, 807683971; #751 changes only
2095979189, which still dies); all four save 4. Six games are untouched by
any of them (see #753, #754).

**On 600 local starts** (fde8025a plus the flight branch with #743 merged;
"on" = `caution_stairs_clean_path` 2, `caution_desperate_fast_danger_percent`
50, `caution_recall_cure_min_loss_percent` 30,
`caution_stairs_flight_ignore_danger` 1, `caution_stairs_clean_path_flee` 1;
#753's switch was not in these runs):

| starts | off deaths | on, mode 2 | on, mode 3 | mode 3 saved | mode 3 newly killed |
|---|---|---|---|---|---|
| 200 Rangers | 9 | 10 | 12 | 1 | 4 |
| 400 others (50 per class) | 3 | 8 | 4 | 1 | 2 |

With mode 2, five deaths of the "on" arm walk to the stairs at 0–7 HP with
the attacker next to them (93034700, 122163533, 2095979189, 247597266,
4971587). Mode 3 removes four of them; 2095979189's wild cat is level with
the Borg and still kills it. Mode 3's six new deaths split from "off" at the
other switches (#749's Recall cure in 249140769, #750's flow) or after a
refused walk, and die 1,500 to 38,000 game turns later of other things
(142490685, 902565616). 12 against 16 deaths is too few for a sign test. The
mode 3 numbers are from before the review fixes to #743's fallback. Nothing here is a claim: the zoo's measurement is
borg-zoo#501, and every switch stays at 0 until it reports.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `caution_stairs_clean_path` | 0 (shipped 1) | choice | 0–3 | `borg_caution.rs:1202` |
| `caution_desperate_fast_danger_percent` | 0 | percent of HP | 0–10000 | `borg_caution.rs:8658` |
| `caution_desperate_ranged_first_reach` | 0 | grids | 0–10 | `borg_caution.rs:1196` |
| `caution_recall_cure_min_loss_percent` | 0 | percent of max HP | 0–100 | `borg_caution.rs:9204` |
| `caution_stairs_flight_ignore_danger` | 0 | flag | 0–1 | `borg_caution.rs:8611` |
| `caution_rising_hold_min_hp_percent` | 0 | percent of max HP | 0–100 | `borg_caution.rs:7882` |

## A clean path for every flight to the stairs (#743)

The registry now holds **2223** parameters (2222 before; one added). Owner,
2026-11-20, closing #689: the follow-up of #736's clean path, for the
ordinary flight to the stairs.

- **`caution_stairs_clean_path_flee`** (compiled 0, shipped 0): every flight
  to the stairs (`GOAL_FLEE` through `borg_flow_stair_both`, `_less` and
  `_more`: a scary level, too much danger, "Looking for any stair") takes
  a staircase only by a clean path. The flight's own flow is walked before it
  is committed (`commit_and_step`, #736's `path_blocker`; no second spread,
  so a clean path changes nothing). An awake monster on, or next to, the
  path, whose danger is at least `caution_stairs_block_danger_percent` of the
  HP, refuses it; a flight to any stairs then tries the up and the down
  stairs on their own. With none clean the flight does not start, and the
  escapes and the attack decide. Noted once per level as #736's "# Stairs not reachable".
  The desperate walk keeps its own check (`caution_stairs_clean_path`).

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `caution_stairs_clean_path_flee` | 0 | flag | 0–1 | `borg_caution.rs:1172` |

## The C Borg's leash as parameters (#732)

The registry now holds **2232** parameters (2222 before; ten added). Owner,
2026-11-20: "remove our leash completely and expose the leash of C with
configuration parameters". The owner's own leash (PR #734: 15/25/40/60 steps
by level) is dropped; the zoo found it neutral (borg-zoo#475).

- C's leash keeps the Borg within `CL × per_level + base` steps of the stairs
  (`borg_get_leash`): for picking up items below `pickup_max_level`; for
  exploring while the depth is at least the level less `depth_margin` (so a
  Borg well above its depth explores freely); `unbounded` otherwise. Once
  bored (more than `twitch_after` twitches) it grows by the twitch count.
- The same numbers drive the distance-to-stairs check
  (`borg_flow_far_from_stairs_dist`, below `stairs_max_level`) and the two
  item checks of `take_select` (below `take_near_max_level` near the stairs;
  below `take_max_level` past `take_nearness`).
- Every default is C's literal, so play is unchanged; a zoo profile can move
  any of them. Read in one place, `c_leash` in `borg_flow.rs`, on each use
  (not cached).

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `flow_leash_per_level` | 3 | steps per level | 0–100 | `borg_flow.rs:2786` |
| `flow_leash_base` | 9 | steps | 0–250 | `borg_flow.rs:2787` |
| `flow_leash_unbounded` | 250 | steps | 0–250 | `borg_flow.rs:2788` |
| `flow_leash_pickup_max_level` | 20 | level | 0–51 | `borg_flow.rs:2789` |
| `flow_leash_depth_margin` | 5 | levels | 0–127 | `borg_flow.rs:2790` |
| `flow_leash_twitch_after` | 21 | twitches | 0–1000 | `borg_flow.rs:2791` |
| `flow_leash_stairs_max_level` | 20 | level | 0–51 | `borg_flow.rs:2792` |
| `flow_leash_take_near_max_level` | 10 | level | 0–51 | `borg_flow.rs:2793` |
| `flow_leash_take_nearness` | 5 | steps | 0–250 | `borg_flow.rs:2794` |
| `flow_leash_take_max_level` | 20 | level | 0–51 | `borg_flow.rs:2795` |

## Immobile monsters and blocked stairs (#736)

The registry now holds **2221** parameters (2216 after #716; five added).
Owner, 2026-11-20, from the key-by-key replays of #717's Druid deaths: "the
path to the stairs is not clean, so the 'desperate for stairs' should see
that the stairs are not reachable"; "it stepped away in the wrong direction
... towards the exit"; "choosing the enemy you can take down is the wrong
idea ... target the mobile one"; "I would put them already on".

- **`caution_stairs_clean_path`** (flag, compiled 0 = C, **shipped 1**): the
  desperate walks to the stairs in `borg_caution` ("Desperate for Stairs"
  one to four) first walk the desperate flow's path from the Borg
  (`borg_flow_stairs::stair_path_blocker`). An awake monster on a grid of
  the path, or next to one, whose danger to the Borg is at least
  **`caution_stairs_block_danger_percent`** (50) of the HP makes the stairs
  not reachable (`# Stairs not reachable: <monster> in the way`). The
  escapes and the attack decide instead.
  - The probe puts the flow state back as it was, so it only observes.
- **`caution_immobile_step_to_exit`** (flag, compiled 0, **shipped 1**): the
  step away from an immobile attacker (`immobile_step_away`, only with
  `caution_ranged_vs_immobile` 1–3, shipped 0) takes, among the grids it may
  step to, the one with the fewest steps to a staircase, up or down
  (`stair_steps_around`), then the least danger. C's step takes the least
  danger, so ties go to the first direction tried.
- **`attack_mobile_threat_first`** (flag, compiled 0, **shipped 1**): while a
  mobile monster among `borg_attack`'s targets is a threat (danger at least
  **`attack_mobile_threat_percent`**, 50, of the HP), immobile monsters are
  not targets (`# Targeting the mobile threat, not the immobile monsters`).
- **Evidence:** the three Druid deaths of borg-zoo#461 that only modes 2 and
  3 have, replayed on #717's head with mode 2, all live with the three on.
  On classes-18 (main with mode 0, A and C on against off), deaths 0 and 0,
  sum of max CL 104 → 106, sum of max DL 37 → 41, 11 of 18 identical. A zoo
  pilot follows.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `caution_stairs_clean_path` | 0 (shipped 1) | flag | 0–1 | `borg_caution.rs:1202` |
| `caution_stairs_block_danger_percent` | 50 | percent | 0–10000 | `borg_caution.rs:1203` |
| `caution_immobile_step_to_exit` | 0 (shipped 1) | flag | 0–1 | `borg_caution.rs:2302` |
| `attack_mobile_threat_first` | 0 (shipped 1) | flag | 0–1 | `borg_fight_attack.rs:6377` |
| `attack_mobile_threat_percent` | 50 | percent | 0–10000 | `borg_fight_attack.rs:6378` |

## Ranger arrows: a soft cap, then a diminishing curve (#716)

The registry now holds **2216** parameters (2214 after #712; two added).
Owner, 2026-11-20: "they do not need that many arrows"; "a soft cap at 50
and then a curve for additional arrows utility"; "a curve coefficient like
we defined for healing ... can take infinite arrows, but the more he carries
the less value they have".

- **`town_ranger_arrows_max`** (0 = C): the town planner's shot reserve
  ("Ranger usable shots") becomes a requirement. Each shot up to this many
  is worth the same, the reserve's weight divided by the cap. C's curve
  grows with the trip and never stops paying, and arrows cost 1 gold, so
  Rangers bought about 300 a game and carried 150–200. Their weight sent
  Phase Door to the Home.
- **`town_ranger_arrows_curve_scale_percent`** (0): shots past the cap count
  on a capability of their own, "extra shots". It is C's shot curve (the
  reserve's weight, the trip's demand) with weight and demand scaled by this
  percent, as `town_heal_curve_scale_percent` does healing. Every shot is
  worth something, each less than the last. 0 means nothing past the cap.
- **Shipped** (owner): the Ranger, 50 and 50; every other class 0 (only the
  Ranger has a shot reserve, `town_missiles_percent` -1). A zoo experiment
  calibrates the scale.
- **Not changed:** pack power still keeps up to 180 shots that the Ranger
  picks up in the dungeon (`power_inventory_amissiles_limit_3`).

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `town_ranger_arrows_max` | 0 | count | 0–1000 | `borg_town_capability.rs:2168` |
| `town_ranger_arrows_curve_scale_percent` | 0 | percent | 0–10000 | `borg_town_capability.rs:2328` |

## Thrown oil, a town-planner curve of its own (#712)

The registry now holds **2214** parameters (2212 on main before it; two added).

- **`town_oil_apart`** (flag, 0 = C): the town planner values each flask of
  oil kept to throw on a capability of its own, "thrown oil", beside its
  damage on the shared `ATTACK` curve (as an arrow counts in "Ranger usable
  shots"). With C's planner only, a stack of sling shots saturates `ATTACK`,
  so a flask's marginal damage is worth almost nothing, and the weight
  repair stores the flasks at the Home, one at a time. The curve is weighted
  as `ATTACK` and by the class's `town_oil_curve_scale_percent` (#682).
- **`town_oil_flasks`** (10): the thrown-oil curve is at half its value with
  this many flasks kept to throw.
- **Shipped** (owner, 2026-11-20): on for every class except the Ranger,
  which has arrows (`town_oil_apart__ranger = 0`).

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `town_oil_apart` | 0 | flag | 0–1 | `borg_town_capability.rs:1416` |
| `town_oil_flasks` | 10 | count | 1–255 | `borg_town_capability.rs:2502` |



## Step-away from immobile creatures turned off (#736)

The registry still holds **2211** parameters. Owner, 2026-11-20: "stepaway
flag is not a solution, I do not like it"; "why do we build 'step away',
isn't it better 'do not get closer'?".

- **`caution_ranged_vs_immobile`** ships **0** (C). In borg-zoo#461's big
  tier, modes 2 and 3 lost games (22 deaths off, 24 and 27; Druids 5 → 9 and
  10). Mode 3 crashed (#726).
  - Replays on PR #717's head: the step-away loops against a flight whose
    path passes the monster, and it steps instead of reading Phase Door while
    a mobile attacker hits the Borg.
- **Until #736:** the owner's reading of the replays: the step-away is not
  the fault, its direction is (toward the exit, not the first safe grid), and
  the stairs, the target and Phase Door around it. #736 fixes those, then
  the step-away can come back.

## Upstream C Borg fixes carried (#724)

The registry now holds **2211** parameters (2210 before; one added). Owner,
2026-11-20: "carry fixes from upstream Borg in Angband in borg-rs".

| upstream | fix | in borg-core |
|---|---|---|
| `b5747369` | the healing-chance adjustments go the way their comments say (`borg_heal`) | carried before, borg-rs patch 0092 (`borg_caution.rs`) |
| `007bea95` | keep the **largest** slay multiplier across equipment slots | carried now as upstream's maximum (`borg_trait.rs`); borg-rs used `\|=`, the same wherever a slay is read as on or off, which every read is |
| `95387b06` | check the teleport landing with **either** kind of teleport | `escape_teleport_landing_either`, below |

- **`escape_teleport_landing_either`** (compiled 0, shipped 0): 1 =
  `borg_caution_teleport` runs with a teleport scroll or spell
  (`BI_ATELEPORT`) **or** a teleport staff or activation (`BI_AESCAPE`), as
  upstream; 0 = C and borg-rs (both needed).

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `escape_teleport_landing_either` | 0 | flag | 0–1 | `#724 (upstream Angband 95387b06): 1 = borg_caution_teleport checks the teleport landing with a teleport scroll or spell (BI_ATELEPORT) or a teleport staff or activation (BI_AESCAPE); 0 = C and borg-rs (both needed, so with only one the check never ran and the Destruction and Teleport Level defences never saw a safe landing).` |



## Immobile creatures kept at range (#713)

The registry still holds **2210** parameters (after #697): #646's
`caution_ranged_vs_immobile` grows from a flag to a mode, and ships at 2.
Owner, 2026-11-20, on #713 (a Paladin meleed a yellow jelly for 120 game
turns and died of its poison): "step away from immobile creature with
annoying effects and only attack them from a distance, if you have to";
"consolidate them"; "they can be in the way, so kill them with ranged
attack"; "do not block the path through their reach if they need to go to
their stairs"; "set the switch to on".

- **`caution_ranged_vs_immobile`** (mode 0–3, compiled 0 = C, shipped 2, then **shipped 0** by #736's
  owner decision below):
  - **1** (#646): next to an immobile attacker (`NEVER_MOVE` with a blow),
    step away when confused (up to 3 steps) or carrying a ranged attack (1),
    and hold the confusion cure next to it.
  - **2** (#713): 1, and keep at range one whose blows do more than plain
    damage (any effect but `HURT`: poison, confusion, paralysis, fear,
    blindness, hallucination, stat or experience drain, theft, elemental
    damage). That is 23 of the 25 in `monster.txt`: 15 at DL10 or shallower and 8
    deeper, from the grape jelly (DL12) to Wiruin (DL80). Only the clear
    mushroom patch (DL10) and the old forest tree (DL11) are left out.
  - **3:** as 2 for every immobile attacker.
- **What "kept at range" does** (in the dungeon):
  - **No melee:** `borg_thrust_damage_one` scores 0.
  - **No hunt walk:** `borg_flow_kill` skips it.
  - **Flows avoid its reach:** `spread_blocked` blocks its grid and the 8 next
    to it (`in_reach_of_kept`), never the Borg's own grid. `borg_flow_old` never
    walks into it. A flow to stairs (`borg_flow_spread_stairs`) may pass
    through the reach, never onto its grid.
  - **Step away:** next to one, the Borg steps out of reach
    (`immobile_step_away`), while fleeing too, up to 3 times per creature and
    level.
  - Throws and shots are unchanged. From two grids away a throw has no
    point-blank divisor, so one in the way is killed from afar.
- **The case** (766958386 Human Paladin, the dying build `e5cc5469` with the
  change applied): at 0 it dies of poison at game turn 5,100 (the dossier). At
  2 (the earlier two-switch version, same behaviour) it steps away, throws 45
  flasks and lives to the 100,000-turn cap at CL6.
- **Found while measuring, and fixed:**
  - **Fleeing:** #646's step did not run while fleeing, and the case was
    fleeing; its exploring flow walked into the jelly 12 times.
  - **The reach:** an item under a white jelly drew the Borg back beside it
    about 60 times.
  - **The Borg's own grid:** a reach block on it would have left no flow to
    start from.
- **The merged switch on the case:** at 1, 2 and 3 the game takes another path
  earlier and never meets the jelly; it lives in all three (CL4, CL4, CL5).
- **classes-18 plus `809881907` Human Priest, 100,000 game turns, local, base
  `dbc92d18`:**

| mode | deaths | sum of max CL | sum of max DL | steps away | touches by immobile creatures | differ from 0 |
|---|---:|---:|---:|---:|---:|---:|
| 0 | 1 | 111 | 40 | 0 | 0 | — |
| 1 | 1 | 116 | 44 | 81 | 7 | 13 |
| 2 | 1 | 109 | 43 | 88 | 15 | 14 |
| 3 | 1 | 107 | 44 | 99 | 0 | 16 |

  Mode 0's keys are identical to main in 19 of 19. The one death in every
  mode is the same: a blue worm mass kills the CL7 Necromancer 1574344917.
  The differences in CL are within the noise of 19 games. Not a measure of
  benefit (RULES 14); the zoo experiment decides.
- **Re-measured on main `b59ccbb6`** (review of #717: main now ships
  `attack_throw_as_melee = 1`, the throw rating the case turned on), after
  the review's fix (a kept attacker is chosen first): mode 0 keys-identical
  to main in 19 of 19. Mode 2 against main: deaths 0 and 0; sum of max CL
  110 to 112; sum of max DL 41 to 44; 73 steps away; blows taken from
  immobile creatures 15 to 3; 15 of 19 games differ.
- **Left by the review:** the Phase Door rule's "fight lost" test
  (`borg_escape.rs`, `adjacent_foes`) counts a kept neighbour as a foe the
  Borg cannot hurt (its melee is 0), so that escape fires a little more
  eagerly next to one. Not changed here.
## An unseen attacker (#697)

The registry now holds **2210** parameters (2207 after #722; three added).
Owner, 2026-11-19: "it leaves if it senses an invisible thing and goes rest
somewhere else, and use healing potions". The default core's version of
#462.

- **Why:** "Something touches you" makes no monster (`borg_locate_kill`
  returns none), so the danger at the Borg's grid stays about 0: the rest is
  "safe" and `borg_heal` never fires. The only trace was regional fear of 4
  at DL1–4. In #691's measurement (`kill_flow_mode` 3) a CL3 Rogue rested
  through 23 touches of a clear icky thing and died with 2 Cure Light Wounds.
- **`recover_unseen_attack_turns`** (game turns, 0 = C): an unseen attack
  hits or misses, recorded in `borg_update`) counts this long. The engine
  names an unseen monster's blow "Something" (neuter) or "Someone" (male or
  female, `mon-desc.c:123-152`); both count. No HP, rod or mana rest within
  **`recover_unseen_attack_distance`** (10) grids of where it struck (noted:
  "# No rest: an unseen attacker struck N game turns ago."). Hurt or short
  of mana there, the Borg walks to a known grid at least that far, a
  corridor or doorway first (#544's test), and rests there. The flow counts
  danger (not #544's desperate flow) and stays off unknown grids.
  - "Followed": struck again at least that far from the last attack within
    the window. It stays set until the window lapses (or a new level), and
    the Borg leaves the level.
  - "Nowhere to walk" means no *known* grid that far: on a little-explored
    level the Borg leaves rather than explores.
- **`recover_unseen_heal_hp_percent`** (0 = off): while the attack is
  recent, below this share of maximum HP drink Cure Light, Cure Serious,
  then Cure Critical Wounds (the plain quaff: a last Cure Critical is drunk
  too). The walk away comes first; the Borg drinks once it is clear of the
  attack, or when it has nowhere to walk.
- **The case** (1502695781 Human Rogue, `kill_flow_mode` 3): on base
  `a87b4c96` (before the review fixes), with 500 game turns and 50%, struck
  once at game turn 22,631, the Borg walks 10 steps away and is not touched
  there again; it lives to the 100,000-turn cap at CL6 (off: dead at
  23,285). On main `dbc92d18` the game takes another path and lives with the
  switches off too; on, it walks away 15 steps after an unseen touch. With
  the distance at 1 and the heal at 100% it drinks a Cure Light Wounds after
  each of two unseen touches (the heal path, after the review's reordering).
- **classes-18 plus `809881907` Human Priest, 100,000 game turns, local,
  base `dbc92d18`** (after the review of #698): switches off: keys identical
  to main in 19 of 19, smoke identical. On (500, 10, 50): 9 of 19 differ;
  deaths 1 and 1 (the same blue worm mass death in both); sum of max CL 111
  to 116; sum of max DL 40 to 41; 308 steps away, 21 rests held, 9 leaves;
  unseen blows 49 "Something" and 1 "Someone" off, 47 and 3 on, and the
  rule acts on "Someone" too (a walk away, a leave with nowhere known to
  walk). The heal never fired at 50% (once clear, no game was below it).
  Not a measure of benefit (RULES 14).
- **What bounds the rule** (re-review of #698): the C Borg's own reaction to an
  unseen blow is regional fear (`borg_update.rs`, `HIT_BY` adds
  `4 * (depth / 5 + 1)`, `MISS_BY` half), which `borg_danger` counts at the
  Borg's grid. `borg_recover` does nothing while that danger is above
  `avoidance / recover_danger_divisor` (HP / 4). So the walk away and the heal
  act from the first unseen touch until the regional fear crosses HP / 4;
  after that the Borg is back to C's behaviour there. The fear decays by one
  every 10 thinks and covers an 11x11 region. The rule is therefore a
  first-touch rule: it saves the case by walking away at once.
## An invisible attacker near: a mode, and Detect Invisible (#831)

The registry now holds **2291** parameters (2283 before; eight added).
Owner, 2026-11-21: "when there is an invisible creature around, switch
mode and deal with it. Scroll of detect invisible are not so worthless after
all and make it that you can buy them if you have the spare money (or staff of
detect invisible), add some more value for them especially for blackguards and
those who do not have a spell to detect invisible, and if not available,
switch mode to knowing 'invisible creatures around' and stop resting until you
know that the invisible creature is gone and / or leave the level if
possible."

- **The cases** (borg-zoo#566, main `3b4924ba`): Human Blackguards 2078477958
  (CL2, DL1, game turn 14,317) and 2037495442 (CL5, DL1, 39,236) died to a
  clear icky thing (an invisible monster, touch 1d2) that "Something touches
  you" announced 23 and 44 times, each time followed by `# Resting to recover
  HP/SP...`. Blackguards have impaired HP regeneration (`class.txt`
  `IMPAIR_HP`), so no rest outpaces the touches. #697's switches existed but
  shipped off (`recover_unseen_attack_turns` 0).
- **The mode** is #697's state made explicit. `recover_unseen_attack_turns`
  (now **500** game turns) is its length: an unseen blow enters it
  (`# Mode: invisible attacker near (y,x)`), the last blow plus that many game
  turns, or a new level, ends it (`# Mode: invisible attacker gone ...`), and
  killing the attacker ends it too (`You have killed it.`, `# Mode: invisible
  attacker killed`); so does any death message of a monster the Borg may have
  seen (`You have slain ...`, `... dies.`, `... is destroyed.`) once a
  detection was read at some point in the episode (an attempt), the attacker
  then being probably revealed. The engine also gives those forms for an
  unseen monster shot at and for monsters killing each other; the episode then
  ends too and the next unseen blow starts a new one (`# Mode: over (a monster
  died after a detection was read)`, not `attacker killed`, is noted). While it lasts, every rest within
  `recover_unseen_attack_distance` grids of the blow is held (#697, unchanged).
  What is new is what the Borg does with a blow that has *just* struck
  (`recover_unseen_act_age`, **30** game turns: the attacker is next to it now):
  1. **Detect.** `recover_unseen_detect_reads` (**2** an episode): read Detect
     Invisible, quaff True Seeing, use a Staff of Detect Invisible or Detect
     Evil, an activation or cast Sense Invisible, Detection or Reveal Monsters
     (the list of `borg_defend_aux_inviso`, now shared:
     `detect_invisible_now`; not blind, confused, amnesic or in the dark). The
     revealed monster is a monster like any other: `borg_attack` fights it.
  2. **Strike where it must be.** `recover_unseen_probe_tries` (**10** an
     episode): `alter` (`+` and a direction) attacks a monster in the grid seen
     or not, and otherwise spends the turn without moving ("You spin around.",
     `cmd-cave.c:do_cmd_alter_aux:950-1001`, the monster branch first at 975-977,
     "You spin around." at 998). The candidates are the open adjacent
     grids (bare floor or a staircase, with no known object, trap or monster:
     alter would tunnel, open, close or disarm anything else), north first.
     One where a blow struck "something" is attacked again; one that spun is
     left out until the next blow (the attacker moves). Only while at most
     `recover_unseen_probe_max_grids` (**3**) grids are candidates (a corridor
     or a doorway; in the open it is guesswork and the Borg walks away
     instead); not afraid (the game refuses the blow), not confused, and not
     hurt enough to drink first.
  3. **Away, heal, leave** (#697's, `unseen_away` and `unseen_heal`, now
     **50%**): hurt and near the blow, walk at least 10 grids away and rest
     there; followed, or nowhere to walk, or **the blind attacks spent and it
     still strikes**, leave the level (`# Leaving (an unseen attacker, not
     found)`); below 50% of HP drink a cure.
- **Detect Invisible in the town plan.** #663 had put the scroll at 1% of the
  support weight ("never buy"). The first version made three reads a
  requirement behind a 250-gold floor; the owner found 3 too big a reserve and
  the floor flip-flopped (the smoke warrior had 401 gold, then 242, and sold the
  three scrolls it carried), so it is now a value curve and no reserve: with
  `town_invisible_count` (**2**) > 0 a read (scrolls at 15 gold, or a staff's
  charges) is worth a diminishing curve like Phase Door's and the flasks', the
  first value `town_invisible_percent` (**20**) of the trip's escape weight per
  read (a read's realised first value is that times count / (count + 1): 13.3%),
  half the most the curve pays at `town_invisible_count` reads, nothing a
  requirement, nothing kept aside; it competes with the rest of the purse and
  does not depend on the gold, so a carried read is never sold because the
  purse shrank. The percent depends on the class, by what it can already do
  about an invisible monster (`borg_magic`): **20** with nothing (Warriors,
  Blackguards, and others until they learn a spell); `town_invisible_evil_percent`
  (**10**) with Detect Evil (it reveals the evil ones, ghosts and a
  poltergeist, not a clear icky thing); `town_invisible_spell_percent` (**3**)
  with Sense Invisible, Detection or Reveal Monsters. 0 is #663. A Staff of
  Detect Invisible (200 gold, 8+d15 charges) gives the same units at far more
  gold, so it is bought only when scrolls are not stocked and the gold allows.
  In the dungeon it is not junk either: `junk_keep_some` (`borg_junk.rs`) keeps
  a known one whatever its price (the value tiers would crush a 15-gold item
  from depth 5 (the tier `depth < 10 && value > 15` fails at exactly 15) once dropping it raises `borg_power`; the pickup already walks
  to it, at the engine's price). Whether other cheap utility items suffer the
  same is borg-reborn-rs#846. A known Scroll of Detect Invisible is **never sold or dropped** by the town
  plan (`borg_town_utility.rs`, `keeps_detect_invisible`: it is kept, or stored
  at the Home while overweight), whatever the curve says; the one hard cap is
  the planner's own, `borg_town_max_non_missile_copies` (35) for every
  non-missile item, which the curve's diminishing value stays far below.
  - **First visits.** The old design needed a floor because a percent high
    enough to buy anything later also bought on the first visit: on the first
    visits of 2037495442 (151 gold) and 2078477958 (139 gold), CL1, 15% to 30%
    swapped a Cure Light Wounds or flasks for scrolls. With this curve, at 20%,
    both first visits buy exactly what the old plan bought (4 rations, flasks,
    3 Cure Light Wounds, 1 scroll).
- **Replay of the two cases** (from the zoo bundles of runs 44894233710 and
  44894253654: their `user/` files, `harness/borg.txt` of this tree with the
  cell's race and class and without its `borg_world` line; the old behaviour
  is these settings with the mode and the town plan off, and its key streams
  hash to the zoo's `b19d7b6a...` and `8acb6b08...` exactly):
  - **Old behaviour, shipped before the change:** both die as the zoo's did
    (game turns 14,317 and 39,236).
  - **This change:** both reach 100,000 game turns: 2078477958 at CL6 (max DL3),
    2037495442 at CL6 (max DL2). Both follow the old game exactly, first-visit
    purchases included, to the first unseen blow (game turns 5,384 and 3,532),
    then diverge. 2078477958 enters the mode three times, kills the attacker
    once (`# Mode: invisible attacker killed`), leaves the level once, and buys
    3 Scrolls of Detect Invisible at turn 50,982 (45 gold); 2037495442 enters it
    five times, strikes three times (`# Striking at ...`; one ends `killed`) and
    leaves once.
  - **#697's switches alone** also save both seeds (earlier local result:
    alive CL8 and CL6): the death was mainly a shipped-off setting.
  - **Not shown:** that 1,426 gold buys Detect Invisible in 2037495442's
    original game. That gold was found in the dungeon at about turn 38,000 and
    the original never returned to town; the harness has no way to give a
    Blackguard a purse. The valuation is checked by its unit tests and the
    identical first visits.
- **Local direction only, the first design (requirement and floor; not re-run)** (RULES 20): 12 Human Blackguards (seeds 7001..7012,
  zoo `reborn-head-shipped` settings, 100,000 game turns), the mode and the
  town plan off against on: deaths 0 and 0; sum of max CL 75 and 76; sum of
  max DL 34 and 34; HP rests 469 and 404; on, the mode was entered 29 times
  (32 blind attacks, 3 leaves, no detection: they carried none) and Detect
  Invisible was bought twice. No game stalled. This is no measure of benefit
  (RULES 14): in these 12 games the baseline did not die of an invisible
  monster either. A zoo arm against the shipped settings (the owner's) is the
  measurement: `borg_param_recover_unseen_attack_turns` 0 and 500 (with the
  mode's other settings), and `borg_param_town_invisible_count` 0 and 2.
- **Hypotheses, none measured:** all the numbers of this change. The mode's 500 is #697's example; the 30 game turns are three player
  turns at normal speed; 10 blind attacks cover a kill of a few hit points
  through the unseen penalty to hit.
- **Left:** an unseen caster ("Something mumbles", #699) is not a blow and
  does not enter the mode; the attack on the revealed monster is the ordinary
  fight's; Deep Descent and Recall as a way out are the level-leaving
  machinery's (`borg_leave_level`), not chosen here.

## One breeder policy (#722)

The registry now holds **2207** parameters (2205 after #693; two added). Owner,
2026-11-20: "so many breeder settings"; "assume the level is lost if you could
not kill all the breeders"; "search for stairs first, but if paths are blocked
by breeders, recall at some point".

- **`caution_breeder_policy`** (mode -1..5, compiled -1, **shipped 3**). From
  0 up it sets the six breeder switches by layer (`params::value`, so every
  read is unchanged; `params-core.json` shows the effective values with
  origin `caution_breeder_policy`):
  - **-1:** the switches as set.
  - **0:** C, all off.
  - **1:** `caution_breeder_fight` and `danger_hunt_breeder_no_acid_fear`.
    Stand without an easy escape, hunt few breeders below CL10.
  - **2:** and `recover_rest_breeders`. No rest while breeders are known.
  - **3:** and `caution_breeder_stoppable`. Kill them first while the kills
    outpace the breeding, at any count and level. In addition, at 3 and
    above:
    - **full:** the level is lost at once when more breeders are known than
      `caution_breeder_hunt_max_count` (per class: Warrior 7, Blackguard 8,
      Paladin, Rogue and Ranger 6, others 4; `breeder_level_full`);
    - **search:** a lost level is left even with no stairs known; the flight
      searches for them (`stand_against_breeders`);
    - **Recall:** a flight's Recall waits; **`caution_breeder_lost_recall_turns`**
      (500 game turns) after the loss, Recall is read, stairs known or not
      (`breeder_recall_due`, from `borg_check_breeders`).
  - **4:** and `caution_breeder_avoid`. Paths avoid colonies.
  - **5:** and `caution_breeder_exit`. Walk out of a breeder room.
- **What the analysis on #722 found dead** under the old shipped switches with
  stoppable on: `caution_breeder_hunt_max_count` (now the "full" line),
  `caution_breeder_fight`, the avoidance and exit sub-settings while their
  switches are 0, and `recover_breeder_hunt_hp_percent` with
  `recover_rest_breeders` on.
- **The breeder test bed** (`run.sh ... start-depth=N,start-monsters=...`, the
  frontend's `-start-monsters`): monsters placed near the player after the
  synthetic level is generated, as the engine's debug summon does.
  Deterministic.
- **classes-18 plus `809881907` Human Priest, 100,000 game turns, local, base
  `6f03fea9`:**

| policy | deaths | sum of max CL | sum of max DL | levels lost (full / race) | Recalls |
|---|---:|---:|---:|---:|---:|
| main | 1 | 111 | 40 | — | — |
| -1 | 1 | 111 | 40 | 0 / 0 | 0 |
| 3 (shipped) | 2 | 111 | 43 | 2 / 1 | 0 |
| 5 | 1 | 109 | 44 | 2 / 2 | 0 |

  - -1 is keys-identical to main in 19 of 19.
  - Neither of policy 3's deaths involves breeders: a CL1 Necromancer walked
    into the dark near a floating eye, and a CL5 Priest fought an acolyte and
    a soldier at 10/40 HP.
- **The test bed as tried** (the 18 starts, CL1 fresh characters, DL2 with 11
  worm masses and DL4 with 9 lice and mice, 30,000 turns): 15–18 of 18 die
  under every policy, mostly to plain DL4 monsters and poison, and only part
  of the monsters are placed (in view within 6 grids). It needs a real
  character (`start-build` from a captured CL8–10 build, #382) to compare the
  policies. As tried, it shows no difference between 3, 4 and 5. Not a
  measure of benefit (RULES 14).
## Store at home only when overweight (#711)

The registry now holds **2201** parameters (2200 before; one added).
Owner, 2026-11-20: "only when it weighs too much they should stash the
object with less value at home, untile they are not overcarrying again".

- **`town_store_only_overweight`** (compiled 0, **shipped 1**: owner,
  2026-11-20, "it is a no brainer, turn the switch on"). With it on, the
  live town planner (`dispositions`, `borg_town_utility.rs`) moves a pack
  stack to the Home only while the pack is over its weight allowance. The
  pack is visited lowest keep value per weight first, so the least valuable
  stack goes first, and the storing stops once the pack is under.
- **0 (today):** a stack also goes home when its value kept for later
  (times `borg_town_home_discount` / 1000, shipped 500) minus a home slot's
  cost beats its value carried now minus its carrying cost. Next to a few
  Cure Light Wounds the healing curve is nearly full, so a Cure Serious
  Wounds went home with the pack light (#711; the pack power rule,
  `power_inventory_maxclevel_threshold`, plays no part with
  `borg_town_plan = 1`).
- Taking stacks back from the Home is unchanged.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `town_store_only_overweight` | 0 | flag | 0–1 | `borg_town_utility.rs:373` |

## No detection prayer by panel at low level (#685)

The registry now holds **2200** parameters (2199 after #625; one added).

- **`light_detect_evil_spell_min_level`** (0 = C): below this character
  level, `borg_check_light`'s panel check casts no Detect Evil, Detect
  Monsters, Read Minds or Seek Battle. Items, rods and Sense Surroundings
  still detect. C casts the prayer on every new panel, so a low-level
  Priest or Paladin, with 2–6 SP, spends them there and then rests for
  mana (`recover_mana_rest_*`): 40% of game time for Priests and 46% for
  Paladins. Detect Evil also misses the animals that kill these classes on
  DL1. Per class with `light_detect_evil_spell_min_level@<class>`. Shipped
  (owner): 10 for Priest, Paladin, Mage, Necromancer and Druid; on
  2026-11-20 10 for every class (#723), then **reverted to 0 for every class**
  (owner, 2026-11-20: "turning on call light and detect monsters on casters
  low level seems a bad call"). A CL1 character sees only the 8 grids next to
  it in a dark room (unlight `2 + lev/6`, or a torch's `LIGHT_2`, radius 1,
  `cave-view.c:658,777`), so it meets a floating eye only when adjacent, and
  the eye's gaze paralyses it before it acts again (165 of 8,702 zoo deaths,
  117 at CL1). Detection shows it first. The zoo measures 0 against 10.
  **Then 10 again for the five casters** (Priest, Paladin, Mage,
  Necromancer, Druid; owner, 2026-11-20, #744; the global line stays 0):
  borg-zoo#480 (main b895e352, classes-1800 starts 1–360, 100k) measured
  11 deaths against 11, CL +0.53 (±0.09), DL +0.13, with no floating-eye
  death in 2,160 games. By class: Mage +1.62 CL, Priest +1.27, Paladin
  +1.10, Necromancer +0.72; the Druid's games were identical. It was the
  fourth measurement with that result.
  Shipped with #568 (PR #723, the same run as there): detection casts on
  the 18 classes-18 starts 62 to 14, most of them the Blackguards' Seek
  Battle (37 to 2 and 20 to 1). The 40% and 46% figures above are the
  Priests' and Paladins' (#685's case); they were not re-measured for the
  classes the global value newly covers.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `light_detect_evil_spell_min_level` | 0 | level | 0–51 | `borg_light.rs:678` |

## The Phase Door rule's fight counts mana and fail rates (#625)

The registry now holds **2199** parameters (2198 before; one added).
Owner, 2026-11-19: the "can I win" test should check that a caster still has
the mana, and that its spells are likely enough to work.

- `escape_phase_lost_mana` (compiled 1; the rule ships with
  `escape_phase_lost_test` 0, the danger test, so this is not used in
  shipped play, #661): with `escape_phase_lost_test` 1 or 2, the attack `borg_attack` would choose counts at its true damage
  times its success chance: a spell's fail rate (`borg_spell_fail_rate`,
  noted when it passes `borg_spell_okay_fail` in the ranking,
  `spell_okay_fail_noted`), a wand's or rod's `borg_activate_failure` per
  mille / 10. It is used only for the uses the Borg can pay for: casts =
  current SP / the spell's mana, **all of it** (owner, 2026-11-19: "count
  all the mana for fighting, at the beginning we have no choice, and later
  on we will get potions to recover it": the class's escape reserve is not
  set aside); the reserve cast's real mana, not the faked one; a wand's
  charges; one zap for a rod (it recharges over many turns). After that, the
  best true damage of another attack that needs no mana, never the winner
  itself (`est_fallback`), or melee against that monster (`fight_turns`).
  0 = #612's test (the chosen attack at full damage every turn). Staves and
  activations are counted at full damage, with no limit. Melee damage is
  expected (the Borg's hit estimate), a missile's nominal: compared as they
  are (docs/PHASE-DOOR.md). Whirlwind Attack, Maim Foe and Vampire Strike
  now report their true damage (`dmg_best`).

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `escape_phase_lost_mana` | 1 | flag | 0–1 | `borg_escape.rs:1085` |


## Throws on melee's footing (#568)

The registry now holds **2198** parameters (2197 after #691; one added).
From #539 (`priest-809881907`): cornered by Grip with 19 Flasks of oil, the
Borg chose melee (44) over oil (15); the owner, from the 1,721 save, threw
one flask and Grip fled.

- **`attack_throw_surplus`** (flag, compiled 0, shipped 1 for all classes,
  #1200). At 1, consider fully known plain throwing weapons from the pack
  up to `attack_throw_surplus_max_value` when the equipped weapon covers
  their combat role. Preserve the selected swap. Use the engine's range,
  damage and hit scoring for both ordinary and spare-weapon throws.

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `attack_throw_surplus_max_value` | 100 | gold | 0–100000 | `borg_fight_attack.rs:3465` |

- **`attack_throw_as_melee`** (flag, 0 = C; **shipped 1**, owner 2026-11-20). With 1, `borg_attack_aux_object`
  rates a throw on melee's footing:
  - **damage**: the engine's throw (`thrown_damage`, `player-attack.c:554-582`
    and `:1296`): dice average plus to-dam, times `2 + weight / 12` for a
    THROWING object, times 3 for EXPLODE. A flask of oil: 22, not 2.
    `best_throw` ranks the objects by it; its gates (worth money, no damage)
    keep the dice average, so `ranged_means` is unchanged;
  - **hit chance**: the engine's (`throw_hit_percent`,
    `player-attack.c:121-219`): the throwing skill (`BI_THT`, 3/2 of it for a
    non-THROWING object), the object's to-hit (and the player's for a
    THROWING one), less the distance; 12% always hit, 5% always miss. It is
    the base chance: the engine halves it against a target that is not
    obvious (`chance_of_missile_hit`), which this leaves out (review of #687).
    The
    damage is scaled by it, as melee scales by its own chance. C used the bow
    skill, the launcher's to-hit and its multiplier, and zeroed the damage
    below 80% of the armour;
  - **danger term**: melee's (`melee_score`): `attack_melee_danger_horizon`
    (2 turns) at full damage, divided by `attack_melee_partial_danger_divisor`
    for a partial kill above `attack_melee_partial_min_level`. C gave a throw
    the bolt's (`attack_bolt_danger_horizon`, 1 turn, partial damage). This is
    where melee's bigger bonus came from.
  - So "melee's footing" holds for the damage, the hit chance and the danger
    term; the point-blank divisor and the kill multiplier below stay the
    bolt's (review of #687).
  - Unchanged: the point-blank divisor for an adjacent non-unique
    (`attack_arrow_point_blank_divisor`, 5; Rogue 3, Ranger 2), the bolt's
    kill multiplier, the missile conservation above CL20. No separate term for
    a monster fleeing: monsters flee from damage, which the engine's damage
    now carries.
- **classes-18, 100,000 game turns, local, plus `809881907` Human Priest**
  (19 games), base `e5cc5469`: switch off plays keys identical to main in
  19 of 19. Switch on: 17 of 19 play differently; flasks thrown 456 to 630,
  melee attacks 1,025 to 1,000; deaths 1 to 2 (the shared poison death, and
  the Priest walking in the dark next to an unseen floating eye at CL2,
  paralysed to death: no attack choice involved); sum of max CL 110 to 104;
  sum of max DL 41 to 40. Not a measure of benefit (RULES 14).
- **Shipped together with #685's global 10** (owner, 2026-11-20, PR #723):
  classes-18 through `harness/run.sh … SEED RACE CLASS 100000 exact,menu`
  (races Human for the first nine, Half-Elf for the second nine, as listed in
  `docs/handover/2026-11-20-723-ship-568-685.md`), base main `4c678c09`, both
  values off against both on: deaths 0 and 0; sum of max CL 109 to 113, sum
  of max DL 40 to 43; flasks thrown 855 to 1,043; all 18 games change. A
  review on another set of starts measured flasks going down (1,413 to
  1,214): the direction depends on the starts. Not a measure of benefit
  (RULES 14); no zoo run.
- **The scene** (the owner's 1,721 save, 6,000 turns): Grip adjacent at game
  turn 1,881, main melees (44); with the switch on the Borg throws a flask
  (80). Both arms survive the scene; with `keep-load-rng` too.
## The hunt removed in steps (#691)

The registry now holds **2197** parameters (2196 before; one added).
Owner, 2026-11-19, on #691: "what if we got rid of it?" and "for me this
flow kill is a candidate for rewrite".

- **`kill_flow_mode`** (mode, 0 = C): what `borg_flow_kill` may walk to.
  `borg_attack` (melee, throws, spells, shots at what is in reach) is not
  affected at any value, nor `borg_flow_kill_aim`, `_corridor`, `_direct`.
  - 0: as C.
  - 1: only the targeted hunts: breeders while a hunt for them applies
    (#503, #558), dangerous town monsters (#619, #637). Their own settings
    are unchanged, but #503's melee hunt, which walks to any monster at C,
    walks only to breeders at 1 (as #558's caster hunt already did): for
    Warriors, Paladins, Rogues and Blackguards mode 1 narrows the targets,
    not only the calls (review of #695).
  - 2: no out-of-view call (the "chase old monsters" calls: `nearness` 250
    and `max_range + 1`, `viewable` false).
  - 3: never.
- **The analysis behind it** is on #691: in 19 games below CL10 the hunt
  walks 263 times against about 22,000 exploring steps; the out-of-view
  call finds a target in 516 calls and walks in 27.
- **classes-18 plus `809881907` Human Priest, 100,000 game turns, local,
  base `a87b4c96`** (19 games):

| mode | deaths | sum of max CL | sum of max DL | walks to a fight | kills | games that differ from 0 |
|---|---:|---:|---:|---:|---:|---:|
| 0 | 0 | 108 | 40 | 305 | 1,427 | — |
| 1 | 2 | 100 | 39 | 26 | 1,234 | 15 |
| 2 | 0 | 111 | 41 | 302 | 1,475 | 11 |
| 3 | 1 | 104 | 41 | 0 | 1,268 | 16 |

  The deaths are not hunting decisions:
  - `1502695781` (modes 1 and 3, same turn): the Borg rests again and again
    while an invisible clear icky thing touches it ("# Invisible monster
    nearby", "Resting to recover HP/SP"), #462's pattern on the borg-rs core;
  - `1472012981` (mode 1): at HP 12/46, unable to flow to an up stair, it
    searches for secret doors until a soldier arrives.
  Below CL10 the hunt is worth about 10% of the kills and a few levels. Mode
  2 loses nothing here. CL10 and above are not measured locally (no game gets
  there); that is the zoo pilot's question. Not a measure of benefit (RULES
  14).

## Phase Door and flasks of oil by class (#682)

The registry now holds **2196** parameters (2194 before; two added). Owner,
2026-11-19: a class-based curve for Phase Door and flasks of oil, "in the
same way are healing objects"; no reserve, only the curve.

- **`town_phase_curve_scale_percent`** (100 = before #682): stretches the
  live town planner's Phase Door curve as `town_heal_curve_scale_percent`
  does healing's: weight and demand scale together, so the first scroll is
  worth the same and more scrolls stay worth buying.
- **`town_oil_curve_scale_percent`** (100): weights each flask of oil's
  thrown damage on the planner's attack curve. A flask's throw has no curve
  of its own (it shares `ATTACK` with missiles, wands and spells; a curve of
  its own would be a new capability and a plan-record schema change, and
  would change the play of every class at 100). Flasks kept as lantern fuel
  are not changed.
- **Per class** (`<name>@<class>`, the class files, owner's values):

| class | Phase Door % | oil % | healing curve % / reserve % (unchanged unless noted) |
|---|---:|---:|---|
| Warrior | 75 | 100 | 50 / 100 |
| Mage | 175 | 100 | 150 / 300 |
| Druid | 175 | 150 | 125 / 250 |
| Priest | 125 | 150 | 125 / 250 |
| Necromancer | 175 | 100 | 150 / 300 |
| Paladin | 100 | 125 | 75 / 150 |
| Rogue | 125 | 125 | 100 / 200 |
| Ranger | 150 | 50 | 100 / 200 |
| Blackguard | 50 | 100 | **100 / 200** (was 75 / 150; owner: as Rogue and Ranger) |

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `town_phase_curve_scale_percent` | 100 | percent | 1–10000 | `borg_town_capability.rs:2381` |
| `town_oil_curve_scale_percent` | 100 | percent | 1–10000 | `borg_town_capability.rs:1743` |

## No rest while breeders are known (#644)

The registry now holds **2194** parameters (2193 after #556; one added).
Owner, 2026-11-19, on #615: "no rest if aware of any breeders, clear the
breeders or leave the level asap".

- **`recover_rest_breeders`** (flag, 0 = off): in the dungeon, while any
  breeder is known on the level (`mon.breeders`), a rod, HP/SP or mana rest
  that is due is held. If #558's hunt applies (`breeder_hunt_now`), the Borg
  hunts; otherwise it starts leaving the level (`goal.leaving`, which takes
  the stairs out and, with no stairs known, explores for them; note `#
  Leaving (breeders on the level, no rest)`). Note, once a think: `# No
  rest: N breeders known on the level, hunting them|leaving.`
- **The hunt resumes** (review of #656): `breeder_engaged` reads
  `goal.leaving` as "not engaged", so a leave set by this rule first stopped
  the hunt for the rest of the level. The hunt is now judged without the
  rule's own leave (`breeder_engaged_but_own_leave`), and a hunt that
  applies again clears it (`# Not leaving: the breeder hunt applies
  again.`). A leave set by another rule, ignoring the breeders (#503) or
  fleeing still stops the hunt. The withdrawal only takes the rule's own
  leave while the Borg is not fleeing (re-review of #656): the low-hit-points
  and bleeding/poison leaves also set `goal.fleeing`, and may have joined the
  rule's leave after it was set. The ownership flag resets on a new level.
- **The code:** a decision (`breeder_rest_decision`: rest, hunt or leave)
  and its effect (`apply_breeder_rest`), taken only when a rest is due.
- **Not changed:** the Recall rests (a Borg waiting for Recall is leaving
  already); #558's own skip of the rest for the hunt, though with this rule
  on its note (`# Not resting: breeders to hunt.`) gives way to this one.
  #556's avoidance of known colonies (#632) is its own switch.
- **Kept when impaired:** confused, blind, hallucinating or stunned, the rest
  is kept (#615 rule a: a confused Borg that walked instead died in lava).

Evidence, a lead (the 18 classes-18 starts, 100,000 turns, borg-rs core,
main `592c6984`, after the review of #656):

| arm | deaths | sum of CL | keys as main | held rests | hunting / leaving / hunt resumed |
|---|---:|---:|---:|---:|---:|
| off | 0 | 97 | 18/18 | | |
| 1 | 0 | 100 | 5/18 | 561 (13 games) | 126 / 25 / 1 |

Before the fix (main `3ba17e2c`, the hunt stopped by the rule's own leave):
1 death in both arms, sum of CL 96 against 101.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `recover_rest_breeders` | 0 | flag | 0–1 | `borg_recover.rs:742` |

## Kill breeders first; flee only what cannot be stopped (#556)

Owner, 2026-11-19: "the first choice should be to kill them first and only
escape if it is not possible, the flight should be from places where the
breeding cannot be stopped any more". This replaces the first design below
(avoid breeders whenever known), which borg-zoo#364 measured neutral
(1,440 games, p = 1.0).

- `caution_breeder_stoppable` (compiled 0, shipped 0): each think after the
  monster update (`note_breeders_stoppable`), the known breeders' expected
  births a character turn are summed: the engine's 1 in 8k while the 3x3
  block holds k < 4 monsters, itself included (`monster_turn_multiply`,
  mon-move.c; `mon-play:mult-rate:8`), times the monster's energy over the
  character's. Against them, the Borg's kills a turn with **every attack it
  has** (owner, 2026-11-19: "count all attacks"): the attack planner's own
  dry run (`borg_attack_estimate`: melee, missiles, throws, every spell with
  its mana and fail checks, wands, rods, staves, activations) and the kills
  of the attack it would choose (`kill_best`, `est_kills`): for each monster
  hit, its true damage over that monster's HP, at most 1
  (`kill_fraction`), so a finishing blow is a kill and a ball over three
  mice is three. The dry run draws the Borg's random numbers; their state is
  restored after it. A think is judged only when the planner has something
  to attack, and the level is lost only after
  `caution_breeder_stoppable_confirm` (5) judged thinks in a row. Human Druid 102023799 (borg-cemetery#77) judged 3 mice unstoppable
  on its whip alone while carrying 18 Flasks of oil. Stoppable while births x the percent below < kills.
  - While stoppable, `breeder_stand` and `breeder_hunt` are true at any
    count and character level, escape items or not, so the breeder flees
    (breeder level, "no recall", the scary list's breeder lines, Recall
    as an escape) stand down, and #503/#558's supporting settings
    (stand radius, boosts, no rest while hunting, the acid fear) apply.
  - The danger where the Borg stands at or above its HP pauses the stand,
    and with it the hunt (`breeders_stoppable` is false that think), for
    that think only. The usual caution still acts that think: the Borg
    retreats and escapes. The three level-long effects of not standing (the
    "ignoring breeders" leave of `borg_check_breeders`, the breeder flee,
    the breeder scary level) do not follow from a pause
    (`breeder_stand_paused`, #722's lead b; before it, one dangerous think
    latched the flight for the level).
  - Once the breeding outpaces the kills, the level is lost to them until
    a new level (`breeders_lost`, noted `# Breeders cannot be stopped`);
    the flees act as before, and with `caution_breeder_avoid` the flight
    avoids the colony. While no staircase is known the Borg still stands
    (`stand_against_breeders`): a flight with nowhere to go only wanders
    through the colony (borg-cemetery#77).
  - The engine's cap (`repro-max:100`) counts live breeders
    (`num_repro` drops when one dies, mon-make.c), so a capped colony is
    not a finished one and the test ignores it.
- `caution_breeder_stoppable_births_percent` (200): the births' weight
  (the Borg walks between breeders and does not see them all).
- `caution_breeder_avoid` now blocks only during a flight (fleeing, or the
  level scary). A staircase inside a colony still draws a fleeing Borg in
  (the flow starts from it): that is the owner's "fight our way out", and
  with the stand-down the Borg fights along the way.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `caution_breeder_stoppable` | 0 | flag | 0–1 | `borg_caution.rs:7430` |
| `caution_breeder_stoppable_births_percent` | 200 | percent | 1–10000 | `borg_caution.rs:7506` |

## Avoid breeder colonies (#556)

The registry now holds **2193** parameters (2184 before; nine added).
Owner, 2026-11-18: "maybe in that scenario one should not walk into a room
with breeders then". The flows that move the Borg ignored known breeders, and
a breeder out of view is forgotten, so the next think's flow walked back into
the colony; a Phase Door could land in it (Half-Elf Priest 592068863,
borg-cemetery#73).

- `caution_breeder_avoid` (compiled 0, shipped 0): each think the grid of
  every known breeder is remembered with the kill's `when`
  (`note_breeders`, after the monster update; cleared on a new level; no
  random numbers). Every flow spread except a kill flow's
  (`borg_flow_spread_hunting`: the kill flows and their digging, so #503's
  hunt still reaches the breeders) refuses a grid within the radius of a
  remembered breeder, except the grids next to the Borg (its first step).
  So the stair and flee flows, exploration, the item flows and the breeder
  exit route around the colony, or find no route. A Phase Door or teleport
  landing grid there counts as scary (`count_scary`).
- `caution_breeder_avoid_radius` (1): the engine's distance from a mark.
- `caution_breeder_avoid_turns` (50): a mark is kept this many Borg turns
  (`time.now`, one per think) after the breeder was last known there.
- `caution_breeder_avoid_fight_through` (1; owner, 2026-11-19: "fallback
  to fight our way out"): a flight (`GOAL_FLEE`) whose stair flow finds no
  route around the marks takes the plain route through them
  (`fight_through`, borg_flow_stairs.rs; noted `# Fighting through the
  breeders to the stairs`); 0 = no route, the flight looks elsewhere.
- `caution_breeder_through_turns` (5): for this many Borg turns after the
  fight-through, retreat and back-away stand down while the danger here is
  below the HP (`breeder_fighting_through`), so the Borg kills what blocks
  the way and goes on instead of stepping back (the Priest's ping-pong).
- `caution_breeder_stuck_turns` (20): when the Borg is stuck (the dungeon
  think reaches its bravery boosts) while marks block its flows, the marks
  are ignored for this many Borg turns (`suspend_breeder_marks_when_stuck`;
  noted `# Stuck behind remembered breeders`), so it fights its way out
  instead of staying boxed in; 0 = never. Human Druid 102023799 (classes-18,
  current main): no staircase known, every exploration route marked, stuck
  for 1,200 turns until the mice killed it.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `caution_breeder_avoid` | 0 | flag | 0–1 | `borg_caution.rs:7384` |
| `caution_breeder_avoid_radius` | 1 | grids | 0–10 | `borg_caution.rs:7403` |
| `caution_breeder_avoid_turns` | 50 | Borg turns | 1–100000 | `borg_caution.rs:7386` |
| `caution_breeder_avoid_fight_through` | 1 | flag | 0–1 | `borg_caution.rs:7733` |
| `caution_breeder_through_turns` | 5 | Borg turns | 0–1000 | `borg_caution.rs:7743` |
| `caution_breeder_stuck_turns` | 20 | Borg turns | 0–1000 | `borg_caution.rs:7716` |

## Ranged first against immobile attackers (#646)

The registry now holds **2184** parameters (2183 after #647; one added). Owner, 2026-11-19: "always choose ranged against immobile but annoying monsters". `caution_ranged_vs_immobile` (0, off). At 1, next to a known monster that never moves and attacks with its blows (`NEVER_MOVE` with a blow and without `NEVER_BLOW`: mushroom patches, molds, a floating eye), while confused or while carrying a ranged attack (`BI_AMISSILES`: flasks below CL15, ammunition), the Borg steps to a free grid out of its reach ("# Stepping away from immobile …"; to a less dangerous grid that is not a bounce; with a ranged attack once per attacker per level, confused up to three times, remembered by the attacker's grid, and a full memory refuses the step), and it does not cure confusion next to it ("# Not fixing Confusion next to an immobile attacker"). Neither applies when the moving monsters within two grids are as dangerous as the HP left. The cure is held at both confusion-cure sites (`borg_heal` and the cures at the end of `borg_caution`). A confused step goes astray 75% of the time (`player_confuse_dir`, `player-util.c:1358`) and is tried again. From borg-cemetery#75: a CL1 Priest drank three cures next to a grey mushroom patch, which confused it again each time. Not here: walking up to an immobile monster in the first place, and buying something to throw (#649, #652).

## A flight in town takes a step no worse than standing (#647)

The registry now holds **2183** parameters (2182 on main; one added).

#647: a CL4 Druid (start 738785, race 4, on #620's branch) twitched in town
for 70,000 turns. The cause, from a replay with logging: the Borg knew the
staircase, four steps away, and the stair flow queued it; but the flow
refuses every grid whose danger is above its fear (`flow_fear`: 90, the
avoidance 30 x 3 on a scary level). A filthy street urchin next to the Borg
made its own grid 406 and the grid toward the stairs 203 (C's "avoid them
stupid urchins": `danger_monblow_eat_gold_fear` below
`danger_gold_theft_low_level`). No path left the Borg's grid, Phase Door
was spent, and a scary level allows no attack, so only twitching was left.

With `caution_town_flee_no_worse = 1`, in town while the level is scary or
the Borg flees or leaves, the flow's fear is at least the danger at the
Borg's own grid (`borg_caution::town_flee_fear_floor`, in
`borg_flow_spread` and `borg_flow_enqueue_grid`): standing still is no
safer. It applies to every flow in town while scary or fleeing; a grid
already marked icky under a lower floor stays so until the level changes.
On the stalled game's build (#620's branch; main does not reproduce the
stall): 7,002 "Twitchy!" notes to 0, and the Borg leaves town. On main the
switch is insurance against a rare deadlock.

On main `3ba17e2c` (100,000 turns, the zoo adapter's steps) no game stalls
with the switch off:

| starts | arm | keys as off | deaths | sum of CL | game turns in town |
|---|---|---:|---:|---:|---:|
| classes-18 | off | | 1 | 101 | 347,559 |
| classes-18 | on | 18/18 | 1 | 101 | 347,559 |
| 16 more Druids | off | | 2 | 104 | 199,714 |
| 16 more Druids | on | 14/16 | 2 | 103 | 200,867 |

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `caution_town_flee_no_worse` | 0 | flag | 0–1 | `borg_caution.rs` (`town_flee_fear_floor`, read by `borg_flow_spread` and `borg_flow_enqueue_grid`) |

## Projectiles and devices by class (#666)

The registry now holds **2182** parameters (2179 after #615; three added). Owner, 2026-11-19: "weighing buying projectile and magic by class. Not only rangers, but other classes should buy more projectiles"; by shooting skill and by device skill; "projectile buying is more important if they cannot get flasks of oil or wands".
- `town_missiles_percent` (compiled -1 = C, the Ranger's reserve only): the town plan's reserve of shots for the class's launcher, in percent of `borg_town_w_ranger_missiles`, for any class. Shipped -1: measured with the shooting-skill values (Rogue 90, Warrior 75, Paladin 70, Druid 55, Priest and Blackguard 50, Mage and Necromancer 30; Ranger 72 = 100) over classes-18, the extra ammunition took gold from healing and Phase Door (sum of CL 97 → 95, max DL 37 → 34), and flasks, always in the General Store, come first (owner).
- `town_missiles_other_ranged_percent` (compiled and shipped 100; for when the shots are set per class; owner: "I would make them buy it mostly when they cannot find flasks of oil at all", and the General Store always stocks flasks, `store.txt`): with 5 or more flasks of oil and attack-wand charges (Magic Missile, Stinking Cloud) in the pack, the shots weigh this percent.
- `town_devices_percent` (compiled 100): a wand, rod or staff is worth this percent of what it supplies. The class files set it by device skill (24 = 100): Mage and Necromancer 150, Rogue 135, Priest 125, Ranger 115, Druid, Paladin and Blackguard 100, Warrior 75.

## No rest with a monster near (#615, rule a)

The registry now holds **2179** parameters (2177 after #567 and #637; two added).
Owner, 2026-11-19, on the rest analysis (borg-cemetery#74): "ok do a". In 108
games on main, 63% of town rests and 13% of dungeon rests lasted one player
turn, mostly with an awake monster in view: the game breaks the rest and the
Borg starts another, up to 32 in a row. `borg_check_rest` refuses a rest for
monsters close by (within 1 grid, 2 for a mover, 5 for a scary one, 10 for a
breeder, a ranged attacker in view); it has no memory of a monster that was
near a moment ago, and none of an awake one further off that may come. The
game breaks a rest when a monster comes into view (`mon-util.c`, "Disturb on
appearance").

- **`recover_rest_monster_turns`** (game turns, 0 = off): no rod, HP/SP or
  mana rest in `borg_recover` while an awake monster that can move was known
  within `recover_rest_monster_distance` (20 grids) in the last N game turns
  on this level. The Borg does something else that think. Note: `# No rest:
  a monster was near N game turns ago.` (once a think).
- **The memory:** #567's scan (`nearest_mover_seen`), run each dungeon think
  in `borg_caution` and before each rest. The clock is set while an awake
  monster that can move is **on screen** (`kill.seen`), and then holds rests
  for N game turns after it leaves the screen or is forgotten. Review of
  #645: it records which monster set it, and that monster's death
  (`borg_count_death`) clears it, so a dead yeek no longer holds a rest.
- **Not when impaired:** confused, blind, hallucinating, stunned or afraid,
  the rest is kept. In a first local run a confused Ranger held its rest in
  town, walked toward its home into lava and died; an afraid Borg twitches
  in a random direction (review of #645).
- **The walk to a recovery grid** (`borg_flow_recover`, `GOAL_RECOVER`) is
  held too (`holding_for_monster`, review of #645), as #614 does: the Borg
  could not rest there either.
- The Recall rests (all three, #567) keep their own switch,
  `caution_recall_rest_monster_turns`.

Evidence, a lead (the 18 classes-18 starts, 100,000 turns, borg-rs core,
branch with main `13e1187c`):

| arm | deaths | sum of CL | rests started | held-rest notes |
|---|---:|---:|---:|---:|
| off (keys = #640's off, 18/18) | 1 (Priest, game turn 8,158) | 101 | 1,893 | |
| 100 | 2 (the same Priest; a Druid at 90,700, 9,000 game turns after its last held rest, walking to the stairs at 2 HP) | 96 | 1,203 | 1,172 |
| 200 | 1 (the same Priest) | 97 | 1,246 | 1,684 |

Re-taken after the review of #645 (the clock clears on the monster's death,
afraid is impaired, the recovery-grid walk waits). The reviewer's own 66
games (6 races x 11 classes) gave 3 deaths at 100 and at 200 against 6 off,
and a higher mean minimum HP. Direction only: the zoo decides.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `recover_rest_monster_turns` | 0 | game turns | 0–100000 | `borg_recover.rs:69` |
| `recover_rest_monster_distance` | 20 | grids | 1–100 | `borg_recover.rs:65` |

## No Recall rest right after a monster was near (#567)

The registry now holds **2177** parameters (2175 after #637; two added). From
`priest-809881907` (borg-zoo#227, #539): at game turn 1,761 the Priest saw
Grip 4 grids away and read its only Word of Recall. A think later, at 1,771,
Grip was out of view and forgotten (its kill record deleted, danger 0), so
the Borg rested for Recall. Grip came back at 1,791 and bit (13 to 10 HP).

- **`caution_recall_rest_monster_turns`** (game turns, 0 = off): while Recall
  is pending, if an awake monster was known within
  `caution_recall_rest_monster_distance` (20 grids) in the last N game turns
  on this level, neither "Resting for Recall" (`caution_recall_rest_turns`)
  nor "Waiting for Recall" (9 turns) runs. The Borg stays still one turn
  (`,`, the engine's "stay still"; a rest count of 1 repeats the previous
  count, `cmd-cave.c` `do_cmd_rest`), so every think sees a monster that
  comes back. Note: `# Watching for Recall: a monster was near N game turns
  ago.` The Borg thinks about once a player turn (about 10 game turns at
  normal speed), so the threshold moves in steps of about 10: 200 is about 20
  thinks.
- **A wait, not a rest:** staying still does not heal the way resting does.
  Where "Resting for Recall" would also have healed, the switch trades that
  healing for a watch, for up to N game turns.
- **Three Recall rests:** "Resting for Recall" (`borg_caution`), "Waiting
  for Recall" (`borg_think_dungeon`) and the wait with no light
  (`borg_think_dungeon_light`, review of #640), which runs before
  `borg_caution`; the hold refreshes the memory itself, so all three see the
  monsters of this think (re-review of #640).
- **The memory:** each dungeon think, `borg_caution` records the game turn
  and depth while such a monster is **seen** in this update (`kill.seen`).
  It outlives the forgetting of a monster out of view. Review of #640: a
  kill record keeps its last position for up to 2,000 ticks after the
  monster is lost, and without `kill.seen` it refreshed the watch every
  think (192 of 420 watches at "0 game turns ago"; one Ranger stood still
  for about 330 game turns for a kobold it could not see). A monster that never moves (a floating eye, a mold)
  does not count: in a first local run a floating eye held every Recall wait.
- **With #603:** `caution_recall_wait_as_usual` keeps the rest in place when
  safe; this switch decides whether that rest is a long one.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `caution_recall_rest_monster_turns` | 0 | game turns | 0–100000 | `borg_caution.rs:9002` |
| `caution_recall_rest_monster_distance` | 20 | grids | 1–100 | `borg_caution.rs:9003` |

## Kill on sight in town: caster walk, wands, a sure preference (#637)

The registry now holds **2175** parameters (2172 after #620; three added).
From the review of #624: three limits of `attack_town_dangerous_on_sight`,
each now a switch (compiled and written 0 = #619's behaviour), each needing
`attack_town_dangerous_on_sight = 1`:

- `attack_town_dangerous_caster_walk`: a Mage or Necromancer below
  `borg_flow_kill`'s caster level (CL25 in town; not only below the town
  hunt's CL20 gate) walks to a dangerous town monster too, with at least
  half its mana (#558's condition); otherwise its town hunt is breeders
  only, and no town race breeds.
- `attack_town_dangerous_wand`: in town a wand (not Wonder) may be aimed
  when a dangerous town monster was seen within `attack_max_target_age`,
  and only those are worth its charge (`town_wand` zeroes the others in
  `borg_launch_damage_one`). In town the wand's presence is checked before
  C's paranoia roll, which draws the Borg's own RNG (carried across thinks):
  a first version rolled it with no wand and changed 17 of 18 games without
  aiming one.
- `attack_town_dangerous_bonus_whole`: `attack_town_dangerous_bonus_percent`
  multiplies the danger term of the attack's value too (`melee_score`, the
  bolt value in `borg_launch_bolt_aux_hack`), not only the damage; in melee
  after the partial-kill division.

On borg-zoo's 18 classes-18 starts (100,000 turns, main `3ba17e2c`, the zoo
adapter's steps), with `attack_town_dangerous_on_sight = 1`: each switch alone
plays all 18 games as without it (the town scare still sends the Borg away
from the four at low level, the Borg has no wand in town, and the damage term
already won every choice). With `caution_town_never_scary = 1` as well, all
three together change 2 of 18 games, both Necromancers (the caster walk), with
the same levels; deaths 4 and 4, sum of CL 83 and 83.

With #622's `caution_town_scary_levels_less` raised from the shipped 3 (the
town's list scares end sooner; owner: test kill on sight with the town
scary until a level), the same starts:

| N | arm | keys as the row above | deaths | sum of CL | game turns in town | kills of the four | thefts |
|---|---|---:|---:|---:|---:|---:|---:|
| 6 | on_sight 0 | | 1 | 97 | 261,010 | 17 | 1 |
| 6 | on_sight 1 | 14/18 | 1 | 97 | 256,359 | 13 | 0 |
| 6 | + the three | 18/18 | 1 | 97 | 256,359 | 13 | 0 |
| 11 | on_sight 0 | | 1 | 94 | 212,355 | 23 | 11 |
| 11 | on_sight 1 | 8/18 | 1 | 94 | 209,471 | 22 | 15 |
| 11 | + the three | 13/18 | 1 | 98 | 218,887 | 27 | 13 |

At N = 6 the three still change nothing. At N = 11 (no list scare left in
town) they change 5 games: 4 levels more, 5 more kills of the four, 2 thefts
fewer, the same death. Kill on sight alone kills fewer of the four than
no kill on sight at N = 6 (13 against 17) and N = 11 (22 against 23):
unexplained, 18 games. Direction only: a lead for a zoo arm, not a claim
(RULES 14). Rerun after the review's fixes (the caster walk also reaches
CL20-24): the N = 11 row with the three is unchanged (13/18, CL 98, 1 death).

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `attack_town_dangerous_caster_walk` | 0 | flag | 0–1 | `borg_fight_attack.rs` (`town_caster_walk`, read by `borg_flow_kill`) |
| `attack_town_dangerous_wand` | 0 | flag | 0–1 | `borg_fight_attack.rs` (`town_wand_allowed`, `borg_attack_aux_wand_bolt`) |
| `attack_town_dangerous_bonus_whole` | 0 | flag | 0–1 | `borg_fight_attack.rs` (`town_danger_bonus`) |

## Fox Form for a Druid's walks in town (#620)

The registry now holds **2172** parameters (2169 after #619; three added).
Owner, 2026-11-19 (#613): "for the druid what about using fox at lower levels
for moving faster and ignore the town mobs for the most time?"

With `escape_fox_form_town = 1`, a Druid at most
`escape_fox_form_town_max_level` (20), about to take a step of a walk in
town (to a shop, home, a staircase, or a flight; not a kill, a take or a
rest) at
least `escape_fox_form_town_min_steps` (10) from its goal, casts Fox Form
(`MOVES[1]` in `shape.txt`: a step costs half the energy) if its fail rate
is at most `escape_fox_form_fail`. It casts only when the mana left stays
at or above `borg_recover`'s mana rest (`recover_mana_rest_sp_tenths`
below `recover_mana_rest_max_level`), and not while standing on a
staircase. It keeps the shape while the walk lasts, changes back on a
staircase (before the stairs are taken), at the shop door (a shapechanged
player is refused: `player-util.c` `player_handle_post_move`, "the door
slams shut"; the home refuses silently) and before a blow (#551's
`revert_fox_to_fight`); the change-back prompt is answered as with
`escape_fox_form`. A step into an unseen monster is still struck as a fox
(#551's gap). Harmless town monsters are left to #621's ignore list. The
fail rate is #551's `escape_fox_form_fail`, shared on purpose (same spell);
tuning the two apart would need a parameter of its own.

On 18 Druid starts (the two classes-18 Druids and 16 more, 100,000 turns,
main `3ba17e2c`, the zoo adapter's steps):

| arm | keys as off | deaths | sum of CL | game turns in town | casts |
|---|---:|---:|---:|---:|---:|
| off | | 2 | 117 | 233,996 | |
| on | 3/18 | 2 (the same two) | 107 | 276,229 | 153 |
| on, review fixes | 3/18 | 2 (the same two) | 114 | 245,316 | |

One game accounts for the rise in town time: it went another way and stuck
in town for 70,000 turns, fleeing an adjacent filthy street urchin with no
staircase found, unrelated to the fox (no cast in its last 400 turns
before; #647). Without it, town time falls by 10% (194,236 against
214,651), lower in 10 games, higher in 5. The levels fall in 8 games and
rise in 2. A first version without the mana condition doubled the town
time: each cast sent the Druid to rest for its mana. With the review's
fixes (no fox on a staircase: the first version took the stairs as a fox 42
times in 13 games, now 0; no fox for a rest) the levels are 114 against
117 and the town time +5%, with no stall. Direction only. On the 6-game
measure of `harness/borg.txt` the switch changes the Druid's game (seed
102023799) from its first cast at about turn 37,000, and none of the other
five (re-review of #648). The change back on a staircase writes "# Fox
Form: changing back on the staircase".

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `escape_fox_form_town` | 0 | flag | 0–1 | `borg_escape.rs` (`any_fox_form_on`, `town_fox_now`; the cast in `fox_form_before_town_step`, called by `borg_flow_old`; the keep in `keep_fox_form`; the shop door in `revert_fox_at_shop`, called by `borg_play_step`) |
| `escape_fox_form_town_max_level` | 20 | level | 1–51 | `borg_escape.rs` (`town_fox_now`) |
| `escape_fox_form_town_min_steps` | 10 | steps of flow | 1–250 | `borg_escape.rs` (`fox_form_before_town_step`) |

## Dangerous town monsters killed on sight (#619)

The registry now holds **2169** parameters (2166 after #603; three added). Owner, 2026-11-19:
"I would also kill the dangerous ones on sight with the best attacks that we
have, if possible", and "test it together when town is scary until a certain
level, also dependent on the level of the monsters that are scary".

A town monster (race level 0) is dangerous when a blow steals (`EAT_GOLD`,
`EAT_ITEM`) or hurts for at least `attack_town_dangerous_min_damage` (6,
dice x sides): the battle-scarred veteran (2d6), the mean-looking mercenary
(1d10), the squint-eyed rogue (1d6, steals) and the filthy street urchin
(steals). With `attack_town_dangerous_on_sight = 1`, in town, its attack
value is multiplied by `attack_town_dangerous_bonus_percent` / 100 (300), so
`borg_attack` picks it first with its best attack (not a wand: C never aims
one in town), and the hunt walks to it below CL20 (C never hunts in town
then); a Mage or Necromancer below CL25 still doesn't walk to it, since its
town hunt is breeders only and no town race breeds. The bonus multiplies
the damage term only, not the danger term `melee_score` adds: that it makes
the four the preferred target was measured through their kill counts, not
checked per target choice. The scare is not touched: while the
scary list makes the town scary the Borg flees as before.

On borg-zoo's 18 classes-18 starts (100,000 turns, main `38858846`):

| arm | keys as main | deaths | sum of CL |
|---|---:|---:|---:|
| main | | 0 | 99 |
| switch 0 | 18/18 | 0 | 99 |
| switch 1, shipped list | 16/18 | 0 | 99 |
| town-calm list (borg-zoo#328) | 0/18 | 2 | 102 |
| switch 1, town-calm list | 0/18 | 2 | 101 |
| `caution_town_never_scary = 1` | 0/18 | 2 | 97 |
| switch 1, town never scary | 0/18 | 3 | 89 |

With #622's `caution_town_scary_levels_less` (a build of both): N = 3 gives
0 deaths and 101 CL, N = 6 1 and 102, N = 11 3 and 90. Killing them on sight
raises the kills of the four (20 to 53 at N = 3) but not the thefts. Without
the scare it costs deaths. Direction only: 18 games, no zoo run, and all
before #621's ignore list (none of the four is ignored: their blows are
not MOAN, BEG or DROOL) and #595.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `attack_town_dangerous_on_sight` | 0 | flag | 0–1 | `borg_fight_attack.rs` (`town_kill_on_sight`; the bonus in `borg_thrust_damage_one`, `borg_launch_damage_one`; the hunt in `borg_flow_kill`) |
| `attack_town_dangerous_min_damage` | 6 | damage | 1–1000 | `borg_fight_attack.rs` (`dangerous_town_race`) |
| `attack_town_dangerous_bonus_percent` | 300 | percent | 100–10000 | `borg_fight_attack.rs` (`town_kill_bonus`) |

## Play by the ordinary rules while Recall counts down (#603)

The registry now holds **2166** parameters (2165 after #614; one added). `caution_recall_wait_as_usual` (compiled 0, shipped 1 since #694): while Word of Recall is pending (`goal.recalling`), the Borg plays by its ordinary rules. The engine keeps the countdown through a level change (`player->word_recall`, `effect-handler-general.c`), so none of the Recall-only rules is needed for the jump. Under the switch, `recall_restricts` is false and seven places act as without Recall: the flee and leave goals (`borg_think_dungeon.rs`), taking stairs down and the staircase as an escape (`borg_caution.rs`), the stair flows (`borg_flow_stairs.rs`), Teleport Level (`borg_escape.rs`), and "fight because recalling" on a scary level (`borg_fight_attack.rs`); `buy_time_for_recall` is skipped. Kept: resting or waiting in place when safe, the town buffs before the jump, and "not bored". Only on DL2 and deeper: in town and on DL1 a staircase crosses between town and dungeon, and the Recall would fire on the other side and take the Borg back (owner, #627).

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `caution_recall_wait_as_usual` | 0 | flag | 0–1 | `borg_caution.rs:6468` |

## Rest at the stairs (#614)

The registry now holds **2165** parameters (2160 before; five added). Owner,
2026-11-19, from the death of Elf Druid 1678765969 in borg-zoo#312's small
tier: "once committed to a stair, it must at least reach that stair before
stopping to rest ... He can rest on the stairs, and if a mob appears he can
climb up/down immediately." That Druid, fleeing as a fox to stairs 11 steps
away, stopped for `borg_recover`'s low-level mana rest. A white harpy and an
apprentice arrived during the rest, and it never reached the stairs.

- **`recover_rest_reach_stairs`** (steps of flow, 0 = off):
  - **The rule:** on a flight (`GOAL_FLEE`) to a staircase at most this many
    steps away, the Borg holds every rest in `borg_recover` (rod, HP, mana)
    until it stands on a staircase. It also skips `borg_think_dungeon`'s flow
    to a recovery grid (`borg_flow_recover` and `GOAL_RECOVER`, review of
    #616), which could walk it off the flight. Potions and cures are not
    rests. Note: `# No rest: committed to the stairs, N steps to go.`
  - **Why a distance:** a first version held rests at any distance. A hurt
    Druid then walked a 138-step flight without resting and died to a crow.
  - **Surviving a re-plan:** a new monster wipes the flow goal for a think.
    The commitment still holds while the flight is on (fleeing, leaving or a
    scary level), on the same level, if its last step was within
    `recover_rest_reach_stairs_memory` (10 Borg-time units). Each flight step
    sets `borg.flight_steps`, `flight_time` and `flight_depth`.
- **`caution_stairs_leave_on_monster`** (flag): in the dungeon, a Borg
  standing on a staircase that still needs to recover (HP or SP below the
  maximum) takes the stairs when a monster threatens it. Note: `# Leaving by
  the stairs: a monster while recovering (danger N, up|down).`
  - **Not in town** (review of #616): the town's down staircase made it dive
    into DL1, 38 of 72 firings.
  - **A real threat:** the danger here must be at least
    `caution_stairs_leave_danger_percent` (10) of the current HP, and at least
    1. Before, it fired at any danger above 0, 59 of 121 times at danger 1.
  - **The direction:** `caution_stairs_leave_down` (1) takes the staircase
    under the Borg, up or down (the owner's "climb up/down"); 0 takes an up
    staircase only. The staircase sets `stair_less` or `stair_more` itself,
    and `choose_stairs` is skipped then, so nothing cancels a noted
    departure. While rising, a down staircase is held as in `choose_stairs`
    (#483, #557; re-review of #616).
- **Only a flight to stairs:** the breeder exit (#544) and the flow to light
  are `GOAL_FLEE` flows too. `borg.flight_to_stairs`, set by the stair flows
  and cleared by every other flow commit, keeps them from holding rests
  (re-review of #616).

Compiled and shipped 0 (C), with the companions at 10, 10 and 1. Evidence, a
lead (the 18 classes-18 starts, 100,000 turns, branch merged with main
`951eecbd`, borg-rs core):

| arm | deaths | sum of CL | sum of max depth | keys as off | held rests | stairs taken (up/down) |
|---|---:|---:|---:|---:|---:|---:|
| off | 0 | 99 | 41 | | | |
| reach 20 | 2 (Mage, an apprentice; Druid, a crow) | 92 | 39 | 5/18 | 228 | |
| leave 1 | 1 (Priest, a giant white mouse) | 97 | 39 | 10/18 | | 20/3 |
| leave 1, up only | 1 (the same Priest) | 98 | 38 | 10/18 | | 22/0 |
| both | 2 (the Mage and the Druid) | 93 | 37 | 3/18 | 219 | 17/4 |

Every death comes thousands of game turns after its game first differs. The
Mage's last held rest was at 23,595 and it died at 28,905. The Druid's was at
4,663 and it died at 13,826. The Priest's last leave was at 63,020 and it died
at 86,224, among breeders. So the deaths are leads. The review of #616
reported 45 starts of the `full` suite for the first version: reach 20 had 2
deaths against 3 off, with higher levels and depth.

**The scene itself:** replayed from the zoo cell with this branch. Off, it
replays the zoo death byte for byte. With reach 20 the Druid holds the rest
11 steps out and keeps its flight when the harpy appears. It kills the harpy
with Stinking Cloud, reaches the up staircase at game turn 67,268, rests on
the stairs of the new level, and lives to 100,000 (CL7). The zoo is the
measurement.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `recover_rest_reach_stairs` | 0 | steps of flow | 0–250 | `borg_recover.rs:149` |
| `recover_rest_reach_stairs_memory` | 10 | borg time | 0–1000 | `borg_recover.rs:170` |
| `caution_stairs_leave_on_monster` | 0 | flag | 0–1 | `borg_caution.rs:8867` |
| `caution_stairs_leave_danger_percent` | 10 | percent of current HP | 0–1000 | `borg_caution.rs:8866` |
| `caution_stairs_leave_down` | 1 | flag | 0–1 | `borg_caution.rs:8873` |

## Ignored town monsters (#618, #621)

The registry still holds **2160** parameters (none added). Owner, 2026-11-19
(#613): leave Farmer Maggot alone; then "should we not have an ignore list?",
"yes reuse it, ignore 10-20", and "add the first ones too, unless they are
in the way".

`harness/scary_monsters.txt` gets a flag, `ignore`: an ignore line is not a
scare. Up to its level (by class, as the scary levels) the Borg doesn't
target or hunt the monster (`borg_fight_attack.rs` `ignored`: its attack
value is 0 in melee and at range; `borg_flow_kill` skips it), but one
standing in its way is still attacked: the walk step is unchanged. A scare
line and an ignore line for the same monster are separate entries; a later
line replaces only its own kind, and `monster | none | | ignore` removes the
ignore line. The compiled C list (`borg_scary_list = none`) has no ignore
entries. Ignore lines apply whatever `caution_scary_named_monsters` says
(that switch is for the scares), and an ignore line takes no `breeders`
flag (it would do nothing, so the parser refuses it).

Shipped, at 10-20 (CL10 for Warriors, Paladins and Blackguards up to CL20
for Mages and Necromancers): Farmer Maggot (MOAN, 350 HP) and the six
townsfolk that do no damage (BEG or DROOL in `monster.txt`): the
pitiful-looking beggar, the singing, happy drunk, the blubbering idiot, the
village idiot, the mangy-looking leper and the boil-covered wretch.

On borg-zoo's 18 classes-18 starts (100,000 turns, main `4acf071f`, the zoo
adapter's steps, the borg-rs core):

| | main | ignore list |
|---|---:|---:|
| keys as main | | 0/18 |
| deaths | 1 (a wild cat, CL1) | 1 (a rock lizard, CL1) |
| sum of CL | 91 | 101 |
| attacks aimed at the seven (`# Facing`/`# Targeting`) | 509 | 0 |
| the seven killed | 220 | 70 |
| walk-ins on one in the way | 8 | 121 |
| game turns in town | 441,954 | 347,559 |

Game turns in town: the sum, over `state.log` rows at depth 0, of the turn
gap to the next row. Shipped play changes, so `harness/reference/smoke-borg-rs`
is re-recorded (#606). Direction only: 18 games, no zoo run.
## The scary flag clears when the scary monster is hurt or afraid (#593)

The registry now holds **2160** parameters (2159 after #612; one added). `caution_scary_unlatch_calmed` (compiled 0, shipped 1 since #671): with `caution_scary_stand`, the level's scary flag clears once no scary monster is known and a named-list or damage-rule scary monster is known hurt or afraid in this scan, or one was killed, with the latch on or off. Only a race that made the level scary counts (#590's record): a monster hurt or afraid from first sight never made it scary, so it clears nothing (second review of #595). A monster that recovers is scary again at the next scan.

## The owner's Phase Door rule (#584)

The registry now holds **2159** parameters (2156 after #622; three added).
Owner, 2026-11-18: "to use Phase Door, enemies must be on the square next to
you"; otherwise escape if possible, else attack with magic or missiles, else
boost (Speed included). docs/PHASE-DOOR.md maps the 16 Phase Door sites.

- `escape_phase_adjacent_rule` (compiled 0, shipped 1 since #661): at every site, before
  its own check, Phase Door only with an awake enemy adjacent and the fight
  judged lost. The rule only refuses the Phase Door; the escape levels go on
  with their other escapes, and if none acts the Borg attacks (its best
  attack by its own ranking) or, with an awake monster in view, boosts
  (`phase_rule_act`, once per think). Decided and noted once per think.
- `escape_phase_lost_test` (compiled 1, shipped 0 since #661; owner 2026-11-19: both comparisons behind a
  setting): how the adjacent fight is judged lost. 0 = the threshold below;
  1 = the fight compared: killing the adjacent awake monsters one after
  another (their HP left) takes more turns than the danger where it stands
  needs to kill it; its damage a turn is the larger of its melee and the true
  damage of the attack it would choose now, of any kind
  (`borg_attack_estimate`, without the kill, danger and unique bonuses);
  2 = as 1, and the mean danger of the sampled landing grids is below the
  danger here.
- `escape_phase_lost_danger_percent` (100): with test 0, the fight is lost
  when the danger where the Borg stands is at or above this percent of the
  current HP.
- With the rule on, the boost falls back to `borg_defend` (resistances,
  Protection from Evil, shields, staves), and #539's
  `escape_phase_adjacent_only` check is skipped (the rule decides).

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `escape_phase_adjacent_rule` | 0 | flag | 0–1 | `borg_escape.rs:927` |
| `escape_phase_lost_test` | 1 | choice | 0–2 | `borg_escape.rs:1079` |
| `escape_phase_lost_danger_percent` | 100 | percent of HP | 0–1000 | `borg_escape.rs:1080` |

## Town less scary (#622)

The registry now holds **2156** parameters (one added). Owner, 2026-11-19:
"rather than having a flag 'town not scary' maybe let us have a
'town_less_scary' that decreases the scaryness level of town monsters".

`caution_town_scary_levels_less` (levels, compiled 0, **shipped 3**, owner 2026-11-19: "N=3 sounds good"): for
a town race (race level 0) on the data-file scary list (`borg_scary_list`,
shipped `scary_monsters.txt`), the listed level is lowered by this many
character levels (`clevel <= up_to - N`, `scary_list::is_scary`); the
compiled C list (`borg_scary_list = none`) is not changed. A level-0 race
is only ever generated in town (`mon-make.c`: "No town monsters in
dungeon"). The damage rule and the resist scares are not
changed. In the vendored core: it plays with the borg-rs core, the default
since #606.

On borg-zoo's 18 classes-18 starts (100,000 turns, main `38858846`, the zoo
adapter's steps). With #619's `attack_town_dangerous_on_sight` on top, from
a build of both branches:

| N | deaths | sum of CL | town scares | town <-> DL1 | thefts in town | dangerous town monsters killed |
|---|---:|---:|---:|---:|---:|---:|
| 0 (= main, 18/18) | 0 | 99 | 2,260 | 3,012 | 0 | 6 |
| 3 | 0 | 102 | 2,090 | 2,908 | 1 | 20 |
| 6 | 1 | 99 | 850 | 2,076 | 13 | 37 |
| 11 | 2 | 98 | 0 | 1,152 | 16 | 15 |
| 3, kill on sight | 0 | 101 | 2,058 | 2,884 | 1 | 53 |
| 6, kill on sight | 1 | 102 | 907 | 2,108 | 16 | 38 |
| 11, kill on sight | 3 | 90 | 0 | 1,138 | 11 | 52 |

All the deaths are early in the dungeon (wild cats, Grip, a floating eye,
CL1-4), none in town. Messages are placed in town when every `state.log` row
in force at their game turn says depth 0. Direction only: 18 games, no zoo
run.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `caution_town_scary_levels_less` | 0 | levels | 0–51 | `borg_caution.rs` (`town_scary_levels_less`, read in `borg_flow_kill.rs` `borg_near_monster_type` through `scary_list::Situation::levels_less`) |

## Flight Recall from a danger share (#587)

The registry now holds **2155** parameters (one added). `caution_flee_recall_danger_percent` (0, off): where `caution_flee_recall = 0` or `caution_flee_recall_gate_below_depth` holds a flight's Word of Recall back, the danger here at or above this percent of the current HP allows it, beside the breeder and chaser exceptions. Only the flight's read uses it; the stand tests ask whether an escape from the level exists and keep the old exceptions. At the shipped values (gate 1, off; `caution_flee_recall = 1`) nothing is held back, so it acts only with the gate on or `caution_flee_recall = 0`.

## Town never scary (#604)

The registry now holds **2154** parameters (2153 after #592; one added). Owner, 2026-11-18:
"Could we try a setting where we always fight monsters in town, I have never
got killed by monsters in town." All of it is in the vendored core, so it
plays with the borg-rs core (`borg_reborn_core = borg-rs`, shipped since #479,
or `BORG_CORE=borg-rs`; since #606 also a harness run without `BORG_CORE`);
the reborn core (`BORG_CORE=reborn`) has no scare and is not affected.

The measurement: 18 starts, the 9 classes x seeds 2001 and 2002, race 0,
100,000 game turns (not borg-zoo's classes-18 starts). Each was run as
`angband -mborgh -n -- -seed S -race 0 -class C -turns 100000 -keylog ...
-summary ... -menu-letters -exact-turns -statelog ... -msglog ...`, with the
shipped `harness/borg.txt` copied as the run's `user/borg.txt` (so the
borg-rs core) and `scary_monsters.txt` beside it; `BORG_CORE` unset.
Counted from the logs:
- **town scares, attacks, thefts:** messages placed at depth 0 by the
  `# Loc:... Dep:N` notes around them: counted when the previous and the
  next position note both say town, and "at a level change" when they
  disagree. The Borg can arrive on DL1 and leave again within one game turn
  without a position note, so a DL1 message can sit between two town notes:
  the remaining "town scares" with the switch on are of that kind (the ones
  checked by hand were DL1 arrivals), and the code sets no scare in town;
- **town <-> DL1 moves:** `state.log` depth changes between 0 and 1;
- **game turns in town:** the sum, over `state.log` rows at depth 0, of the
  turn-column gap to the next row;

On main `ed3ffc04` the town was scary at least 697 times (up to 2,740 with
the notes at a level change). The monsters known in town when a scare was
noted are, most often first, five town residents on the scary list: the
battle-scarred veteran, the mean-looking mercenary, the filthy street
urchin, the squint-eyed rogue and Farmer Maggot (who never attacks). Each
scare sends the Borg down to DL1, from where "finish shopping" brings it
back up, so it shuttled between town and DL1 2,831 times.

`caution_town_never_scary` (compiled 0, written out at 0): in town no
monster makes the level scary; the danger rules still apply.

| on the 18 starts | main | switch on |
|---|---:|---:|
| deaths | 3 | 2 |
| sum of character levels | 93 | 105 |
| sum of max depth | 35 | 39 |
| town scares | 697 (+2,043 at a level change) | 0 by construction (4 + 398 at a level change; see below) |
| town <-> DL1 moves | 2,831 | 1,286 |
| game turns in town | 484,073 | 298,362 |
| attacks from town monsters | 47 (+42 at a level change) | 73 (+30) |
| thefts in town | 0 (+1 at a level change) | 0 (+2) |
| deaths in town | 0 | 0 |

With the switch at 0 the 18 games are identical to main. Direction only: 18
games, no zoo run. The review of #605 reran borg-zoo's classes-18 starts with
`BORG_CORE=borg-rs`: the same directions (town scares 3,215 to 0, town <->
DL1 moves 3,012 to 1,151, no death in town), with 0 deaths on main and 2 with
the switch, the sum of CL 99 against 97.

The switch covers every scare decided in `borg_near_monster_type`. The door
scare ("You hear a door burst open!", `borg_messages.rs`) is not gated by it;
the town has no doors (its layout places only floor, walls and shop
entrances), so it never fires there.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `caution_town_never_scary` | 0 | flag | 0–1 | `borg_caution.rs` (`town_never_scary`, read in `borg_flow_kill.rs` `borg_near_monster_type`) |

## The scary flag clears after the kill (#590)

The registry now holds **2153** parameters (one added). `caution_scary_unlatch_kill` (0, off): with `caution_scary_stand`, the level's scary flag clears once no scary monster is known and the last one known was killed, with the latch on or off; forgetting the monster is not enough. The scan records the races that made the level scary (a bit per race, no cap), a death message for one of them (both passes) marks the kill, and a scan that still finds a scary monster known spends an earlier kill.

## The twitch and the parked staircase (#597)

The registry now holds **2152** parameters (two added). priest-809881907 died in lava in town: the only known staircase had a monster marked on it, so every stair flow had no goal and the Borg twitched until a random step went into lava (100 + 1d100 fire damage).
- `caution_twitch_avoid_lava` (compiled 0, shipped 1): the twitch refuses lava without fire immunity (`lava_forbids_step`, #458's rule).
- `caution_stair_parked_fallback` (compiled 0, shipped 1): when no staircase entered a stair flow and a monster is marked on known ones, the flow takes those. A staircase the flow refuses as icky or dangerous does not count as entered. In `borg_flow_stair_both` the decision is across both kinds.

## A fleeing Druid takes Fox Form (#551)

The registry now holds **2150** parameters (2145 before; five added). Owner,
2026-11-18: Druids die most (borg-zoo#227), and Fox Form, a level-1 spell,
is the strategy manual's CL1-20 escape (`14-class-playbooks.md:453`). The
fox shape has `MOVES[1]` (each step costs half the energy, `player-util.c`
`energy_per_move`) and Free Action (`shape.txt`). The owner's rules: use
the new speed, make the step threshold a parameter, and once a fox, escape,
or change back with an action before fighting.

With `escape_fox_form = 1`:
- **The cast:** a Druid about to take a flight step (`borg_flow_old` with
  `GOAL_FLEE`) at least `escape_fox_form_min_steps` flow steps from its goal
  casts Fox Form first, if its fail rate is at most `escape_fox_form_fail`.
  Note: `# Fox Form: fleeing (N steps to go)`.
- **Keeping the shape:** `borg_think` keeps it in the dungeon (the game's
  depth) while the Borg flees (the flight flow, or the flee or leave goal)
  or the level is scary, standing included. Otherwise the Borg changes back.
  Keeping it on a scary level stops a flip-flop with #530's stand mode (110
  casts in one game without it).
- **A fox does not fight:** before a melee blow, `borg_attack` (`BF_THRUST`)
  or a flow step into a known monster (`borg_play_step`), the Borg changes
  back (no energy) and fights in its own shape from the next think. Note:
  `# Fox Form: reverting to fight`. Every other attack is an item or a spell
  command. For those the game asks "Change back and <verb> (y/n) or
  (r)eturn to normal?" (`player_get_resume_normal_shape`), and the Borg
  answers `y`: it changes back and acts in one command, with no extra
  energy (`# Fox Form: reverting for an item or a spell`). Its own change
  back sends `v` and answers `r` (`fox_revert`).
- **The speed:** `escape_fox_form_speed` (10: halving a step's energy is +10
  at normal speed, `extract_energy` 10 to 20) is added to `borg_danger`'s
  speed while the Borg is a fox (a fox only moves), and to the player speed
  of #530's stand decision while it is a fox. A Druid that is not yet a fox
  but can cast Fox Form (it will at its first flight step) gets
  `escape_fox_form_stand_speed` (10) there instead. That bonus is granted on
  the ability, so it has a parameter of its own (review of #594). More speed
  means fewer pursuers, so fewer stands and more flights. The flat +10 is
  exact only at speed 110 (normal). At speed S a fox has
  `2 × extract_energy[S]`, which is worth +2 at 100, +7 at 105, +15 at 115,
  +24 at 120 (review of #594).
- **The change-back flag:** `fox_revert` lives as long as its queued `v`. It
  is consumed by the prompt and cleared by `borg_flush` (review of #594:
  otherwise a flushed `v` left it set, and the next item command was
  answered `r`, so the Borg changed back without acting).

Compiled and shipped 0 (C). Evidence, a lead (branch of main `8e7dbad4`,
100,000 turns): the 18 classes-18 starts and 27 Druid starts from
classes-1800 (29 Druids in all):

| arm | Druid deaths | Druid sum of CL | Druid sum of max depth | other classes |
|---|---:|---:|---:|---|
| off | 3 | 161 | 54 | |
| on | 3 | 156 | 56 | 16/16 keys identical |

With `escape_fox_form_stand_speed = 0`, 1 game of 29 changes: 36
stands against 35, and the same deaths, sum of CL and depth.

On, the Druids cast Fox Form 431 times in all. They changed back for an
item or a spell 120 times, and to fight 67 times. A fox's step takes 5 game
turns, not 10. Seven blows were still struck as a fox, all steps into an
unseen monster ("You claw something"): the game turns the step into an
attack the Borg did not know of. The 3 deaths are the same in both arms, at
CL1-2 and before any flight, so these games say nothing about survival: that
needs the zoo (Druid starts).

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `escape_fox_form` | 0 | flag | 0–1 | `borg_escape.rs:548` |
| `escape_fox_form_fail` | 25 | percent | 0–100 | `borg_escape.rs:586` |
| `escape_fox_form_min_steps` | 3 | steps of flow | 1–250 | `borg_escape.rs:683` |
| `escape_fox_form_speed` | 10 | speed | 0–30 | `borg_escape.rs:743` |
| `escape_fox_form_stand_speed` | 10 | speed | 0–30 | `borg_escape.rs:745` |

## Breeders hunted by every class (#558)

The registry now holds **2139** parameters (2137 on main before #558; two
added). Owner, 2026-11-18, from `~/borg-play/priest-1055640847`: a CL6 Priest
with 70 HP never killed a green worm mass it could solo. The breeder hunt
(#503) now takes every class: `caution_breeder_hunt_max_count` decides, with
the common 4 for every class (#561 shipped Warrior 6 and Priest 3; #574,
owner, removed them until borg-zoo#277 is read; a class value of 0 turns a
class's hunt off).
The count is the switch for the new classes (owner): there is no separate
flag, so the expansion plays even with the two switches below at 0. The
configuration that plays as main is the count at 0 for Mage, Druid, Priest,
Necromancer and Ranger and 4 for Warrior, with both switches at 0.
Low-level Mages and Necromancers: the hunt walk (`borg_flow_kill`) targets
breeders only, and only while they have half their mana, so they cast rather
than melee (`borg_flow_kill_direct`, the dig to the closest monster after
3000 turns on a level, is unchanged and has no such filter). All of it is in
the vendored core, so it plays with the borg-rs core (`borg_reborn_core =
borg-rs`, shipped since #479, or `BORG_CORE=borg-rs`); the reborn core
(`BORG_CORE=reborn`) is unchanged. Two new
switches, compiled 0, shipped 1 and 50:

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `recover_breeder_hunt_hp_percent` | 0 | percent | 0–100 | `borg_recover.rs` (`hunt_before_rest`, `borg_flow_kill::breeder_hunt_now`: when a rest is due, no rest while HP is at least this percent of max HP and the Borg is fit to hunt now: the hunt applies, the Borg is not ignoring the breeders, fleeing or leaving, no scary monster is on the level, a low-level caster has half its mana, it is not hungry, confused, blind, hallucinating, afraid or stunned (a rest clears those), and a known breeder passes the walk's danger test (only that test: not the walk's leash to the stairs or reachability); breeders multiply while the Borg rests. The HP rest is skipped only when it is due and those hold; the mana rest is skipped whenever they hold. For acid breeders it depends on the next switch: with the acid fear a green worm mass reads 507 against a limit of 23 at CL6, so the gate never opens) |
| `danger_hunt_breeder_no_acid_fear` | 0 | flag | 0–1 | `borg_danger.rs` (`hunted_breeder`, `borg_caution::breeder_engaged`: while the hunt applies and the Borg is not ignoring the breeders, fleeing, leaving or facing a scary monster, every breeder on the level is judged without `danger_monblow_acid_fear`, the flat 200 per acid blow that put a green worm mass's 1d3 bite at 630. Level-wide, not per monster: the regional fear map and retreat grids see it too) |

## A hurt or afraid monster is not scary (#539)

The registry now holds **2137** parameters (2135 after #562; two added).
Owner, 2026-11-18, from the zoo death `priest-809881907` (Grip): "The dog
stopped being scary as soon as I threw to him a flask of oil, can it stop
being scary when it is low in hp?"

In `borg_near_monster_type`, a monster that has lost at least
`caution_scary_hurt_percent` of its HP (`kill.injury`, from the health bar),
or that is afraid (`kill.afraid`, with `caution_scary_afraid`), is no
named-list or damage-rule scare. Resist-based scares and door scares are not
affected. A calmed monster still counts as a pursuer in stand mode
(`caution_scary_stand`) when it is awake and at least as fast as the
character. Without that, a monster turning afraid while other scary
monsters slept made a stand into a flight from the level: a first version
had two deaths on the 18 starts (a cave spider, a poisoning). With
`caution_scary_latch = 1` (shipped) a calmed monster only keeps a level from
becoming scary; with 0 the level's scare also ends once every scary monster
is calmed, dead or forgotten.

Compiled 0 and 0 (C); `harness/borg.txt` ships 50 and 1. On the 18
classes-18 starts at 100,000 turns, branch of main `162f96af` (a lead, 18
games show direction only):

| arm | deaths | sum of CL | sum of max depth | keys as off |
|---|---:|---:|---:|---:|
| off (0, 0; latch 1) | 0 | 107 | 43 | |
| shipped (50, 1; latch 1) | 0 | 107 | 43 | 17/18 |
| latch 0 alone | 0 | 100 | 39 | 1/18 |
| 50, 1 and latch 0 | 0 | 104 | 41 | 1/18 |

The one shipped game that changes is Ranger 1739161339: Grip appears with 4
HP and the Borg shoots it instead of fleeing the level.

With the owner's `borg.txt` of main `fba1c6e0` (`borg_trip_unknown_stacks
= 2`, `caution_stair_scum_threat = 1`), merged into this branch: off and
shipped play identical keys in 18/18 games. In both arms, 1 death
(Blackguard 1472012981, a cave spider), sum of CL 101 and max depth 38. The
death is the new `borg.txt`'s, not this change's: it comes from
`borg_trip_unknown_stacks = 2` (with 5 the game lives).

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `caution_scary_hurt_percent` | 0 | percent of HP | 0–100 | `borg_caution.rs:8038` |
| `caution_scary_afraid` | 0 | flag | 0–1 | `borg_caution.rs:8038` |

## Fear cures and the see-invisible clock (#516)

The registry now holds **2134** parameters. Owner, 2026-11-17 (purchase audit
of #513). On 18 classes-18 starts on main `aa9ebf49`:
- **Boldness:** 35 bought, 7 drunk. The planner values a Potion of
  Boldness as a fear cure on the same diminishing curve as the confusion
  and blindness cures. With `town_fear_cure_count` > 0 and the character
  not afraid, fear cures are valued linearly up to that many units (one per
  potion while not afraid) and not beyond. Afraid, the cure demand is as
  before. The cap does not make a cure cheaper: with the cap at 2, one
  potion is worth half the support weight and two all of it, far more than
  on the curve (about 495 each), and a third is worth nothing.
- **Detect Invisible:** 187 reads, 57 in town, 171 with no unseen monster
  on the level. After every rest `borg_recover` (C's `borg-recover.c:385`,
  "reset the inviso clock to avoid loops") stamps `need_see_invis` with the
  current time, which `borg_defend_aux_inviso` reads as "hit by an unseen
  monster recently", so every rest armed the defence. With
  `recover_rest_arms_see_invis = 0` a rest leaves the clock alone; only an
  unseen attack (`borg_locate_kill`) arms it. The Light Beam defence
  (`borg_defend_aux_lbeam`) waits for the original 48-turn delay. With
  `light_hallway_repeat_guard=1` (shipped), it also requires a set stamp. Regional fear is kept while the stamp is recent
  (`borg_flow_kill`).

Compiled defaults are C's (0 and 1); `harness/borg.txt` ships 2 and 0. On
the same 18 starts: Detect Invisible read 95 times (0 in town) and bought
81 (1,245 gold against 1,830); Boldness bought 8 (64 gold against 280) and
drunk 10; no deaths in either; summed level 107 against 95, depth 43
against 38 (18 games: direction only).

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `town_fear_cure_count` | 0 | count | 0–100 | `borg_town_capability.rs:2628` |
| `recover_rest_arms_see_invis` | 1 | flag | 0–1 | `borg_recover.rs:450` |


## A living monster keeps some hit points (#546)

The registry now holds **2123** parameters (2122 after #544, which added three; one added). Owner,
2026-11-18, from the floating-eye Mage 2028599180, which stopped attacking an
eye it had left at 1/9 HP and walked next to it: the HP estimate truncated to
0. Compiled 0 (C's estimate); `harness/borg.txt` ships 1.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `kill_live_min_power` | 0 | hp | 0–10 | `borg_flow_kill.rs` (`set_health`/`live_power`: a monster with zero or positive HP is estimated at least this many HP; the attack overkill caps use the estimate) |

## Fleeing: stairs, range, no pointless Phase Door (#539)

The registry now holds **2119** parameters (2116 after #520; three added). Owner,
2026-11-18, from the Priest 809881907 (borg-zoo#227), who read its only Word of
Recall with the up staircase 8 steps away, rested while Grip closed in, phased
twice from a dog twice its speed and died meleeing with 17 flasks of oil: "use
recall only if a stair is not reachable at all", "do not phase door when a
monster is still distant", and with no stairs "the best available ranged
attack" before Recall and Phase Door. Compiled 0 (C's behaviour); `harness/borg.txt`
ships all three at 1.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `caution_flee_stairs_before_recall` | 0 | flag | 0–1 | `borg_caution.rs` (`stairs_before_recall`: no Recall while the flee flows' stair flow reaches a free staircase) |
| `escape_phase_adjacent_only` | 0 | flag | 0–1 | `borg_escape.rs` (`phase_is_pointless`: a Phase Door only with an awake monster adjacent, or one in view with a ranged attack) |
| `caution_scary_ranged_no_stairs` | 0 | flag | 0–1 | `borg_caution.rs` (`scary_ranged_no_stairs`: no staircase reachable, a scary level lets `borg_attack` target an awake monster in view at range; Recall and Phase Door wait while there is one and the attack planner has a missile or a throwable object) |

## Class values and class files (#520)

The registry now holds **2116** parameters (2191 before; 81 per-class
parameters folded into 6 attack-preference families). Owner, 2026-11-17: one
common `borg.txt`, per-class files that can override any setting, and no
per-class parameter families in the code. `params::value` returns the current
character's class value when it has one (`set_class`, from
`params::initialize` and `borg_prepare_race_class_info`), else the common one.
The families `attack_preference_<class>_<family>_permille` (54),
`attack_arrow_point_blank_divisor_<class>`, `town_heal_curve_scale_percent_<class>`
and `town_heal_reserve_hp_percent_<class>` (9 each) are gone from the registry;
their names remain as aliases of the class values (docs/ZOO-INTERFACE.md,
"Class values"). New: `attack_preference_melee_permille`, `_projectile_`,
`_thrown_`, `_spell_`, `_device_`, `_activation_` (1000, 500–2000,
`borg_fight_attack.rs:4575`). The shipped class values live in
`harness/pborg.yaml`.

## M13 inventory gap closure (#433 / P4)

The synchronized registry contains **2,191** parameters. This adds 362 neutral
inventory parameters to the 1,829-entry accepted main registry at `a8ac685a`: 48 power,
23 wear, 14 buy, 34 sell, 6 store-choice and 237 home-valuation entries.
The [M13 inventory contract](M13-INVENTORY-PARAMETERS.md) records scope,
units, bounds, retained mechanics, #293 separation and the P-before-R4 gate;
its JSON companion lists every new default and original source location.
The extraction changes no default decision policy. Historical counts below
remain receipts of their own snapshots.

## Class/family attack preference extension (#403)

The historical P1–P3 counts above describe the original extraction. #403 adds
54 neutral-default parameters to the current M13 registry. The full arithmetic,
family inventory, configuration and trace@2 contract is in
[ATTACK-PREFERENCES.md](ATTACK-PREFERENCES.md). `utility_permille` means a
multiplier of returned utility with neutral 1000, bounds 500..2000; it is distinct
from the existing device-failure `permille` unit. No existing default changes.

## Gold reserve (#493)

The registry now holds **1797** parameters (1795 after #485's follow-up; two added). Before,
the live town planner kept gold only through the soft price
`borg_town_w_gold` (`borg_town_solve::solve_cash`: spending `c` costs
`w x c / (gold left + 1)`), which made the last coins nearly unspendable. The
reserve is now explicit: `Budget::of` (`borg_town_budget.rs`,
`build_with_reserve`) takes the larger of the two below from the gold left
after the urgent needs, which may still use the whole purse. The reserve
bounds the purse at arrival: the proceeds of the visit's sales join the gold
at the purchases stage (`borg_town_record`, `limits.gold + freed.gold`) and
are spendable on top of it. The shipped `harness/borg.txt` sets both to 0 and
`borg_town_w_gold = 0` (owner, 2026-11-17), and the compiled
`borg_town_w_gold` default is 0 too (`borg_init.rs`, a declared deviation from
borg-rs's C table, `OUR_DEFAULTS`; borg-rs's pristine `borg-core/borg.txt`
keeps 25). The soft price came from borg-rs `785f5064` (2026-11-14,
`docs/TOWN-UTILITY.md` "Retaining gold"), vendored with borg-rs #87.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `town_gold_reserve` | 0 | gold | 0–10000000 | `borg_town_budget.rs:268` |
| `town_gold_reserve_percent` | 0 | percent of the purse | 0–100 | `borg_town_budget.rs:264` |

## Point-blank divisor by class (#485)

The registry now holds **1795** parameters (1786 after #491; nine added). The
damage of a shot or throw at an adjacent non-unique is divided by
`attack_arrow_point_blank_divisor` (compiled 5, borg-rs's); since #485 a class
overrides it with `attack_arrow_point_blank_divisor_<class>` (0, the default,
means the general divisor), resolved by `borg_fight_attack::point_blank_divisor`.
The shipped `harness/borg.txt` sets the general divisor to 5, the Ranger's to
2 and the Rogue's to 3 (owner, 2026-11-17: 2 suits Rangers but not Rogues, the
second missile class); #495 had shipped 2 for every class.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `attack_arrow_point_blank_divisor_<class>` (warrior, mage, druid, priest, necromancer, paladin, rogue, ranger, blackguard) | 0 (= `attack_arrow_point_blank_divisor`) | divisor override (0 = the general divisor) | 0–1000 | `borg_fight_attack.rs:3009` |

## Healing reserve (#491)

The registry now holds **1786** parameters (1783 after #483; three added). Owner
(2026-11-17): "we can never have enough healing", as configurable values, and
"budget healing speed as well". All act on the live town planner's healing curve
(`borg_town_capability::observe`), where carrying `x` HP of healing was worth
`w x x / (x + d)` with `w = borg_town_w_bleeding x exposure` and
`d = max HP x exposure`, so each potion was worth less than the one before.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `town_heal_reserve_hp_percent` | 0 (off) | percent of max HP | 0–10000 | `borg_town_capability.rs:1515` |
| `town_heal_speed_percent` | 0 (HP alone) | percent of max HP | 0–100 | `borg_town_capability.rs:1324` |
| `town_heal_curve_scale_percent` | 100 (historical) | percent | 1–10000 | `borg_town_capability.rs:1506` |

- **Reserve:** a new capability row, "healing reserve" (id 58), fed by the
  same HP as healing (`EF_HEAL_HP`, capped at max HP). Up to the reserve,
  each HP is worth the curve's first HP, `w / d = borg_town_w_bleeding /
  max HP`, independent of the trip's exposure, on top of the curve. It is a
  requirement (negative demand, like food's floor), so the planner buys it
  first and never sells below it; past it only the curve remains.
- **Curve scale:** multiplies `w` and `d` together. The first HP keeps its
  value; the curve reaches half its maximum at `scale x d` instead of `d`.
  Its maximum, the most healing can ever be worth, is multiplied by
  `scale / 100` too, so the scale changes the total value as well as the
  shape (#496 review F4).
- **Healing speed:** the HP one HEAL_HP use supplies, to the curve and the
  reserve alike, are weighted by how fast it brings the character back to
  max HP. A use that heals at least `town_heal_speed_percent` of max HP
  counts in full; a smaller one counts `heal x heal / (percent x max HP)`.
  At 66, Cure Light Wounds (20 HP) counts in full up to 30 max HP. The
  planner's best healing per gold, by the character's max HP: CLW up to
  about 30 max HP, Cure Serious Wounds (40 HP) at 60–100 max HP, Healing
  (300 HP) from about 200 max HP. With HP alone it is CLW at every max HP.
  Cure Critical Wounds (60 HP for 200 gold) never wins on healing alone
  (`engine/angband/lib/gamedata/object.txt`: CLW 20 HP / 20 gold, CSW
  40 / 70, CCW 60 / 200, Healing 300+m35 / 800).
  The factor also shrinks each potion's HP on the curve while the curve's
  demand stays in max-HP units: each weak potion is worth less on the curve,
  and more of them are needed to reach half its value. So speed changes the
  curve's shape as well as the ranking of potions (#496 review F4).
- The shipped `harness/borg.txt` sets 400, 100 and 66 (owner, #491;
  measurement in #491's entry of docs/HANDOVER.md, the archive). At 0, 100 and 0 play is byte-identical
  to before.

## Rising to town explores for an up staircase (#483)

The registry now holds **1783** parameters (1781 before; two added). While
the Borg is rising to town (`goal.rising`: a trip or town return), a descent
that is not a desperate escape is held, so that it explores the level for an
up staircase. Before, with connected stairs, it arrived on a down staircase,
took it (the level was "scary", or no up staircase was known), climbed back
onto another down staircase and never reached town (borg-zoo#170 run
44054277431, Ranger 1739161339: DL2/DL3 to the end). The gate is
`borg_caution::rising_holds_descent`, applied in `choose_stairs`, in the flee
block's flow to a down staircase and in `borg_leave_level`'s "no up stairs
found, going down", and since the review every descent `borg_leave_level` decides
(its "Go Down" block: bored, "spent too long on level", the trip policy).

The budget counts Borg ticks, the same clock as "Spent too long on level";
how many game turns a tick spans depends on what the Borg does (a move, a
rest, a search). It is per level, not per return: it bounds the search for an
up staircase on one level.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `caution_rising_explore_ticks` | 0 (300 until #1357) | Borg ticks (one per think, `borg_think`; restarted on each new level) | 0–100000 | `borg_caution.rs:8568` (0 = off, C's behaviour) |
| `caution_rising_descend_danger_tenths` | 10 | tenths | 0–1000 | `borg_caution.rs:8576` (danger here above avoidance x value / 10 lets the descent through) |
| `caution_rising_skip_held_stairs` | 0 | flag | 0–1 | `borg_caution.rs:8592` (1, shipped: exclude down-stair targets held by #483 and cancel a stale route, #1159) |

## Cornered mode (#504)

The registry now holds **1809** parameters (1803 after #505's scary damage, #514; six added). Owner, 2026-11-17 (#488 slice B). `borg_defend`'s buffs fire only in "some
danger but not much" (10–50% of avoidance), so a Borg that is losing a fight
it cannot leave used none: a Blackguard died at 1/41 HP with its Berserk
Strength spell unused. With `caution_cornered`, cornered means: in the
dungeon, no Phase Door, teleport or escape (in the pack or as a spell), a
known monster within the radius, and danger here at or above the HP x tenths /
10. Then, before any retreat, in order and each while not active: a fear cure
when afraid, Speed, Heroism, Berserk Strength, Blessing, and Monster Confusion
against an adjacent unique or higher-level monster that is not immune to confusion.
Buff spells (Haste Self for Druids and Rangers, Heroism, Berserk Strength,
Bless) are cast only at or below `caution_cornered_spell_fail` (25) percent
failure. A melee class (Warrior,
Paladin, Rogue, Blackguard) neither retreats nor backs away. The ordinary heal tiers run earlier in `borg_caution`; #457's outmatched
heal stays at the end, after retreat and back-away (tried first, it kept a
cornered Borg drinking in place where a step away saved it). A monster that
never moves (a mold) does not corner the Borg. Teleport Level counts as an escape; Word of Recall does not (unlike
#503's easy escapes: 15–35 turns is too slow for a fight already lost). Monster Confusion is off the town
planner's worthless list while the mode is on. The compiled defaults leave it
off; `harness/borg.txt` ships 1, 10, 2 and 0. Owner: the same boosts in a
hard breeder fight, `caution_breeder_boost_danger_tenths` (compiled 0 = off,
shipped 5): while standing against breeders with no easy escape (#503's
`breeder_stand`) and danger here at or above half the HP. Blessing is the
Bless spell, a Scroll of Holy Chant or a Scroll of Blessing.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `caution_cornered` | 0 | flag | 0–1 | `borg_caution.rs:8211` (1 = on) |
| `caution_cornered_danger_tenths` | 10 | tenths | 0–1000 | `borg_caution.rs:8212` |
| `caution_cornered_radius` | 2 | grids | 0–100 | `borg_caution.rs:8214` |
| `caution_cornered_big_level_margin` | 0 | levels | 0–100 | `borg_caution.rs:8297` |
| `caution_cornered_spell_fail` | 25 | percent | 0–100 | `borg_caution.rs:8355` (buff spells only at or below this failure rate) |
| `caution_breeder_boost_danger_tenths` | 0 | tenths | 0–1000 | `borg_caution.rs:8268` (0 = off; owner: the same boosts in a hard breeder fight) |

## Healing by class; no Shovel while poor (#487)

The registry now holds **1829** parameters (1809 after #504; twenty added).
Owner, 2026-11-17, from #487's analysis (no melee class bought a weapon; the
gold went to dozens of Cure Light Wounds for #491's 400% reserve and to a
Shovel at the first visit):

- `town_heal_curve_scale_percent_<class>` (`borg_town_capability.rs:368`,
  0 = `town_heal_curve_scale_percent`) and `town_heal_reserve_hp_percent_<class>`
  (`borg_town_capability.rs:387`, -1 = `town_heal_reserve_hp_percent`, 0 = no
  reserve), for warrior, mage, druid, priest, necromancer, paladin, rogue,
  ranger and blackguard. Unit `percent_override`; compiled defaults fall back
  to the general values.
- `town_digger_min_gold` (`borg_town_capability.rs:635`, 0 = off): below this
  gold the live planner values no digging. A Shovel only clears rubble (the
  engine swaps it in, "with your swap digger", 2–6 piles a game); a weapon
  digs rubble too.

- `town_heal_reserve_real_hp` (`borg_town_capability.rs:239`, 0 = #491 as
  first shipped): the healing reserve counts the real HP a potion restores.
  `town_heal_speed_percent` then weights only the healing curve (which kind is
  worth more), not how many potions fill the reserve. Speed-weighted, a Cure
  Light Wounds counted about 5.6 HP at 108 max HP and the reserve took dozens.

Shipped in `harness/borg.txt`: the general reserve 100 (was 400) and the
general curve scale 125 (owner); the reserve counts real HP; scale
Warrior 50, Paladin and Blackguard 75, Rogue and Ranger 100, Priest and Druid
125, Necromancer and Mage 150; reserve Warrior 100, Paladin and Blackguard
150, Rogue and Ranger 200, Priest and Druid 250, Necromancer and Mage 300;
digger 500 gold.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `town_heal_curve_scale_percent_<class>` (nine) | 0 (= `town_heal_curve_scale_percent`) | percent_override | 0–10000 | `borg_town_capability.rs:368` |
| `town_heal_reserve_hp_percent_<class>` (nine) | -1 (= `town_heal_reserve_hp_percent`) | percent_override | -1–10000 | `borg_town_capability.rs:387` |
| `town_heal_reserve_real_hp` | 0 | flag | 0–1 | `borg_town_capability.rs:1316` |
| `town_digger_min_gold` | 0 | gold | 0–10000000 | `borg_town_capability.rs:2595` |
| `town_missiles_percent` | -1 | percent_override | -1–1000 | `borg_town_capability.rs:1464` |
| `town_missiles_other_ranged_percent` | 100 | percent | 0–100 | `borg_town_capability.rs:2315` |
| `town_devices_percent` | 100 | percent | 0–1000 | `borg_town_capability.rs:1784` |
| `town_recall_reserve` | 0 | count | 0–5 | `borg_town_capability.rs:2034` (#557: this many Word of Recall are a requirement at the full trip weight each, at any depth; also in `borg_town_utility.rs`'s need model) |
| `town_recall_value_percent` | 100 | percent | 0–10000 | `borg_town_capability.rs:6217` (#557: a Word of Recall's value in percent of the walk it saves, in the capability and need models) |
| `prepared_recall_depth` | 5 | depth | 0–127 | `borg_prepared.rs:240` (#557: C's "1 recall" for a descent from this depth; 0 = never; gates descents only) |

## Breeders and named scary monsters (#503)

The registry now holds **1802** parameters (1797 after #493; five added). Owner, 2026-11-17 (#488 slice A). The C Borg flees breeders at low level three
ways (the breeder flee of `borg_caution`, the breeder scary trigger of
`borg_near_monster_type`, the "no recall" flee of `borg_check_breeders`), backs
away from their danger, and below clevel 10 never flows to them. With
`caution_breeder_fight` and no easy escape (a free staircase within the steps,
by the engine's `distance`; a Phase Door, teleport, Teleport Level, escape or
Word of Recall) it stands and fights: none of the three flees, and no retreat
or back-away while a breeder is within the radius and no other known monster
is within the danger horizon (`danger_monster_max_distance`, on the larger axis
distance like `borg_danger`); being surrounded
still moves it. The generic low-HP and bleeding/poison flees stay (a Borg
losing the fight is #504's cornered mode). With the named list on
(`caution_scary_named_monsters = 1`) a level made scary by breeders before the
stand engaged (while the Borg still had an escape) stays scary until a new
level: the latch is a known limit of that intermediate arm. Warriors, Paladins,
Rogues and Blackguards hunt breeders while at most the hunt count are known.

`caution_scary_named_monsters` turns off the C Borg's hard-coded scary monsters
by character level (squint-eyed rogue; Grip, Fang, small kobold; soldier,
cutpurse, acolyte, apprentice, kobold, shrieker, Farmer Maggot, street urchin,
veteran, mercenary; Bullroarer and the breeders; cave spider, red naga, giant
red frog, radiation eye; gravity and inertia hounds, ancient dragons, Beorn,
Dread) and the low-level door scares. A scary level stays scary until a new
level: one small kobold seen once kept a Blackguard fleeing for 54,000 game
turns. The resist-based scares (nether, blindness, chaos, confusion, poison)
stay. The compiled defaults are C's; `harness/borg.txt` ships 1, 5, 5, 4 and,
since the owner's decision after borg-zoo#216 (with the breeder stand on: 1
death with the list, 4 without), 1.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `caution_breeder_fight` | 0 | flag | 0–1 | `borg_caution.rs:6214` (1 = stand and fight breeders without an easy escape, melee classes hunt them) |
| `caution_breeder_easy_escape_steps` | 5 | grids | 0–100 | `borg_caution.rs:6215` |
| `caution_breeder_stand_radius` | 5 | grids | 0–100 | `borg_caution.rs:6651` |
| `caution_breeder_hunt_max_count` | 4 | count | 0–1000 | `borg_caution.rs:7459` |
| `caution_breeder_exit` | 0 | flag | 0–1 | `borg_caution.rs:6667` (#544 B: 1 = only breeders near and outmatched or surrounded, walk to a known chokepoint (corridor or doorway: its passable neighbours form two or more groups) away from every breeder) |
| `caution_breeder_exit_distance` | 6 | grids | 1–100 | `borg_caution.rs:6668` (#544 B: the exit's distance from every breeder) |
| `caution_flee_known_down_stairs` | 0 | flag | 0–1 | `borg_caution.rs:1307` (#544 A, narrowed in #548: 1 = fleeing with no up staircase known, a known down staircase, only cornered and within the cost cap below) |
| `caution_flee_known_down_cornered` | 1 | flag | 0–1 | `borg_caution.rs:1312` (#548: 1 = only cornered: a moving monster adjacent (distance 1; #504 uses `caution_cornered_radius`), no Phase Door, teleport, Teleport Level or escape item in the pack (spells not counted), danger here >= HP or surrounded; 0 = any flight, #545 as merged) |
| `caution_flee_known_down_max_cost` | 40 | steps of flow | 0–250 | `borg_caution.rs:1313` (#548: the staircase within this many steps of flow, the walk around walls, not the straight-line distance; 0 = any distance) |
| `caution_jumpstart_keep_stairs` | 0 | flag | 0–1 | `borg_caution.rs:9454` (#548, #544's K: 1 = the stuck jumpstart in `borg_think_dungeon.rs` keeps the known stairs; usually wanted with `caution_flee_known_down_stairs`) |
| `caution_twitch_avoid_lava` | 0 (shipped 1) | flag | 0–1 | `borg_caution.rs:6445` (#597: the twitch never steps into lava without fire immunity) |
| `caution_stair_parked_fallback` | 0 (shipped 1) | flag | 0–1 | `borg_caution.rs:6452` (#597: a monster on every known staircase no longer hides them from the stair flows) |
| `caution_stair_scum_threat` | 0 | flag | 0–1 | `borg_caution.rs:7840` (#549: 1 = after fleeing town, no DL1 stair scum while threatened: scary level, danger here, or hurt; the HP condition is the broad one: any injury stops the scum, and the danger limit only adds grids that are dangerous at full HP. A threat also cancels the scum's own `GOAL_TAKE` flow) |
| `caution_stair_scum_danger` | 0 | danger | 0–10000 | `borg_caution.rs:7842` (#549: the danger here above which the stair scum stops) |
| `caution_rising_hold_flee_descent` | 0 | flag | 0–1 | `borg_caution.rs:7877` (#557: 1 = while rising in the dungeon, no flight down a staircase unless danger here >= HP: `choose_stairs`, `borg_flow_stair_both`, `borg_flow_stair_more(GOAL_FLEE)`; the held staircase is no easy escape in #530's stand) |
| `caution_flee_up_first` | 1 | flag | 0–1 | `borg_caution.rs:7898` (owner, 2026-12-07: 1 = the same hold as `caution_rising_hold_flee_descent`, with its exceptions, while mixed exploration applies, the Borg is not stranded and a free up staircase is known: the up staircase has priority in a flight, and a down one on or beside the way is not taken. Gnome Ranger 1517990203 and Elf Rogue 842608791 fled a small kobold by a down staircase with the arrival up staircase 6 and 12 grids away; hypothesis until the zoo measures it) |
| `caution_flee_recall` | 1 (shipped 1; borg-zoo#255) | flag | 0–1 | `borg_caution.rs:6101` (#557: 0 = a flight reads Word of Recall only on a breeder-swamped level or when chased; Recall then is no easy escape in the stand tests) |
| `caution_flee_recall_breeders` | 0 | monsters | 0–100 | `borg_caution.rs:6137` |
| `caution_flee_recall_chasers` | 3 | monsters | 0–100 | `borg_caution.rs:6138` |
| `caution_flee_recall_chase_distance` | 6 | grids | 1–30 | `borg_caution.rs:6123` |
| `caution_flee_recall_gate_below_depth` | 0 (shipped 1, i.e. off) | dungeon level | 0–127 | `borg_caution.rs:6103` (#557: a ceiling; with `caution_flee_recall` 1, at depths shallower than this a flight's Recall needs the breeder or chaser exception; 2 = DL1 only; 0 or 1 = off) |
| `caution_flee_recall_danger_percent` | 0 | percent of HP | 0–10000 | `borg_caution.rs:6114` (#587: where the gate holds a flight's Recall, danger here at this share of HP allows it; 0 = off; inert at the shipped gate) |
| `caution_scary_named_monsters` | 1 | flag | 0–1 | `borg_caution.rs:7950` (0 = off; read in `borg_flow_kill.rs`, `borg_update.rs`, `borg_messages.rs`) |

## Flee only while the escape is real (#530)

The registry now holds **1830** parameters. Owner, 2026-11-17: the Borg
should flee scary monsters while it has the chance and, once it sees it
does not, stand and fight. With `caution_scary_stand = 1`, in the dungeon,
`borg_near_monster_type` decides the level's scary flag after its scan
(`borg_caution::apply_scary_stand`):
- a monster that never moves (`RF_NEVER_MOVE`) is never scary: it cannot
  follow;
- the level is fled (C) while the escape is real: a free staircase within
  `caution_breeder_easy_escape_steps` or an escape item (#503's easy-escape
  test, `easy_escape_with`), or no scary monster awake and at least as fast
  as the character;
- otherwise the Borg stands: the scary flag is cleared, the leave, flee and
  town flight the scary check itself set (`mon.scary_leaving`,
  `scary_fleeing`, `scary_town`: each was off before it) are withdrawn, and
  the note
  `# Scary guy on level, no escape: standing and fighting.` marks the
  change. #504's cornered mode supplies the boosts when the danger is high.
  The decision is remade at every scan. A door scare (an unseen monster
  opened or burst a door, with the named list on) enters the decision as a
  scary pursuer (`mon.scary_door`). A new level and the jumpstarts forget
  every scary fact (`forget_scary`).

Compiled 0 (C), shipped 1. Evidence: of 1,301 deaths in today's 12,456 zoo
games about 43% were monsters on the list, with it on; in 48 replayed
poison deaths (`e0aa2e0a`) the Borg was fleeing at the end of every one
(25 white worm masses, 11 white jellies). Local, 18 classes-18 starts:
setting 0 plays the same keys as before; at 1, 2 deaths against 3, summed
level 93 against 89, depth 41 against 38, 45 stands. On those 48 poison
starts on the current build: 1 death against 2, 81 stands.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `caution_scary_stand` | 0 | flag | 0–1 | `borg_caution.rs:6254` (read in `borg_flow_kill.rs`) |

### The scary flag stops latching (#515)

With `caution_scary_stand = 1`, a scan that finds no scary monster left the
flag as it was, so a level stayed scary until a new level even after its
scary monsters were dead or forgotten. With `caution_scary_latch = 0`,
`apply_scary_stand` then clears the flag and withdraws only the goals the
scare set (`unlatch_scare`), with the note
`# Scary guy gone: the level is no longer scary.` Door scares stay latched.
The unlatch also ends a stand, so the next stand prints its note again.
"Gone" includes forgotten: a monster not seen for 2000 game turns leaves the
known monsters (`expire_kills`, `borg_update.rs:1726`), so with latch 0
walking away from a scary monster ends its scare too, not only killing it.
Read an arm's results with that in mind (review of #562).

Compiled and shipped 1 (the latch), for a zoo pilot. Evidence (a lead):
from the turn-88,147 save of `priest-1055640847`, 5 seeds to 120,000
turns: latch on, 2 deaths to the worm mass and 1 of 5 in town by 120,000;
latch off, 5 alive and 2 in town. The six borg-play deaths from birth with
stand mode on: the same 3 deaths either way.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `caution_scary_latch` | 1 | flag | 0–1 | `borg_caution.rs:6279` |
| `caution_scary_unlatch_kill` | 0 | flag | 0–1 | `borg_caution.rs:6280` (#590: with `caution_scary_stand`, clear once the last scary monster known was killed, latch on or off; forgetting is not enough) |
| `caution_scary_unlatch_calmed` | 0 | flag | 0–1 | `borg_caution.rs:6281` (#593: with `caution_scary_stand`, clear once a named-list or damage-rule scary monster is known hurt or afraid, or killed, latch on or off) |

## The named scary list as data (#518)

Owner, 2026-11-17: the named list should be flexible, by monster, character
level and class. With `borg_scary_list = FILE` in `borg.txt` (a relative name
is resolved under the user directory), `borg_near_monster_type` reads the
named list from that file instead of the compiled C block
(`borg-core/src/scary_list.rs`); without the key the compiled list stays.
`caution_scary_named_monsters` still switches named scares on and off.

`harness/scary_monsters.txt` gives each monster a range, `tough-fragile`,
and each class a fragility from 0 to 100 (owner, 2026-11-17): a class fears
a monster while its level is at most
`tough + (fragile - tough) x fragility / 100`, rounded. One line per
monster: `monster | tough-fragile | class exceptions | flags`:
- the monster's name as in `monster.txt`, or `base:` and the start of a
  monster base name;
- a single number is the same level for every class;
- `class level` pairs set that class's level for this monster outright;
- the flag `breeders`: only with at least as many known breeders as the
  character's level, and not while standing against breeders (#503).

The shipped fragilities are Warrior, Paladin, Blackguard 0; Ranger, Rogue 33;
Priest, Druid 67; Mage, Necromancer 100. Each range is C's level to C's
level + 3, so Fang (C: 5) is 5-8: 5, 6, 7 and 8 for those four groups. C's
only class exception (the squint-eyed rogue scares Mages and Priests up to 6)
lies inside its range. `harness/scary_monsters_c.txt` is C's list exactly
(single levels plus that exception), a control arm. The borg-core test
`the_c_file_matches_the_compiled_list_on_every_race` checks it against the
compiled condition (`borg_flow_kill::c_named_scary`) over every race in
`monster.txt`, every class, levels 0-60 and the breeder cases, and checks
that the shipped ranges match it for the classes at fragility 0; it also
plays byte-identical keys to the compiled list on the 18 classes-18 starts. With the shipped ranges, 2 of the 18 games change (the
Rogue and the Ranger): the frail casters never passed C's levels within
100,000 turns.

A later line for the same monster replaces the earlier one, `monster | none`
removes it, and a later `fragility:` value replaces an earlier one, so an
experiment can append its changes to the shipped list (borg-zoo#228).

An unknown monster, class or flag, a bad level or a backwards range stops
the run before play
with exit 2 and the line. The shipped `borg.txt` selects `scary_monsters.txt`
(owner, 2026-11-17); `borg_scary_list = none` keeps the compiled C list.
`harness/run.sh` takes `BORG_SCARY_LIST=FILE` first (under its own file
name), otherwise the list the `borg.txt` names from `harness/`, and with
`none` runs the compiled list with no file and no hash. A copied list is
pinned by its SHA-256 in the run's `borg.txt` and recorded in `config.txt`
(`borg_scary_list`, `borg_scary_list_sha256`); the zoo copies and pins it as
well (docs/ZOO-INTERFACE.md).

## Scary by damage (#505)

The registry now holds **1803** parameters (1802 after #503; one added).
Owner, 2026-11-17: scary is a monster that can one- or two-shot you, as a
percentage of HP. Turning the named list off (#503) killed characters in
borg-zoo#216 (run 44147930313): 5 and 4 deaths of 18 against 1 with the
list, two of them at character level 1. The list stood in for this rule:
each name had a character-level cap because Grip, Fang or a kobold is
deadly only to a weak character.

A monster on the level (`borg_near_monster_type`, every known monster, as
the named list) makes the level scary when one character turn of its melee
takes at least `caution_scary_damage_percent` of max HP. The damage is the
monster's own: the average of each blow's `random_value` as the engine
rolls it (`randcalc` AVERAGE: base, dice and level bonus; no blow in
`monster.txt` has a base or bonus today), times its moves per
character turn (`extract_energy` of both speeds, at least one). It is not
`borg_danger`: a first try with it at 50 rated a street urchin (it steals)
at 245 and a floating eye (it paralyses) at 276 against a 10-HP character,
and made a level scary 14,507 times in 18 games. Spells are not counted.
Max HP, not current HP: a wounded character is already the
danger-against-avoidance flight's business. The scary level then works as
before (leave and flee, latched until a new level). The resist-based scares
and the named list's switch stay. Compiled 0 (off); `harness/borg.txt`
ships 60 (owner), with the named list off.

Local check, 18 class starts (borg-zoo's classes-18), 100,000 turns, main
`dd5f026e`:

| arm | deaths | sum of CL | sum of max depth | "Scary guy" notes |
|---|---:|---:|---:|---:|
| list off (main) | 2 | 109 | 42 | 0 |
| named list on | 2 | 83 | 36 | 11,739 |
| damage 30 | 2 | 111 | 43 | 415 |
| damage 50 | 3 | 111 | 44 | 81 |
| damage 60 (shipped) | 3 | 108 | 43 | 4 (16 of 18 games keep list off's keys) |
| damage 80 | 2 | 109 | 42 | 0 (keys identical to list off) |

At 30 the scares come from battle-scarred veterans, mercenaries, grey molds,
centipedes and once Grip; at 50 almost only veterans, against low-HP
characters. 18 games cannot separate the arms' deaths (borg-zoo#216 saw the
list help: 1 death against 5); the zoo decides.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `caution_scary_damage_percent` | 0 | percent of max HP | 0–1000 | `borg_caution.rs:8014` (0 = off; read in `borg_flow_kill.rs`) |

## No unknown items (#470)

The registry now holds **1781** parameters: five removed here, and one added by #469 (`attack_speed_fight_danger_tenths`).
`caution_unknown_danger_multiplier` and `caution_unknown_max_level` set C's
last-resort rule in `borg_caution` that used unknown devices, scrolls,
potions and mushrooms; `attack_unknown_rod_damage` and
`attack_unknown_wand_damage` priced aiming an unknown rod or wand at a
monster, and `attack_staff_paranoia_chance` was that attack's paranoia roll. Both uses are gone (an unidentified item is never used), so the
parameters are too.

## Outmatched healing flag (#457)

The registry now holds **1785** parameters (1783 before; two added). Two
parameters control one study branch, off in the compiled registry (default 0);
since #479 the shipped `harness/borg.txt` sets `caution_heal_when_outmatched = 1`
(#479's entry in docs/HANDOVER.md, the archive):

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `caution_heal_when_outmatched` | 0 | flag | 0-1 | `borg_caution.rs:252` |
| `caution_heal_outmatched_min_loss` | 50 | percent | 0-100 | `borg_caution.rs:256` |

`borg_heal` drinks a cure potion only when `danger < curhp + heal`, so when
the danger estimate reaches the Borg's maximum HP no potion qualifies, and
with no escape left the Borg falls through to `borg_attack` holding potions.
With the flag at 1, at the very end of `borg_caution` (after every stair,
retreat, escape and back-away option declined, so escapes keep precedence), a
Borg that has lost at least `caution_heal_outmatched_min_loss` percent of its
maximum HP and whose danger is at least its current HP drinks Cure Light, else
Serious, else Critical Wounds ("# Healing (outmatched).") instead of attacking.
With the flag at 0 the code path is not entered and play is byte-identical.

## Configuration and records

At core initialization, values are loaded once for the process, including
reincarnations. Precedence is `BORG_PARAM_<UPPERCASE_NAME>`, then
`borg_param_<name>` in the run's `ANGBAND_DIR_USER/borg.txt`, then the default.
Names are case-sensitive: file keys use lowercase, for example
`borg_param_recover_rest_sp_tenths`; environment keys use uppercase,
`BORG_PARAM_RECOVER_REST_SP_TENTHS`. Mixed-case names are rejected.
Other `borg.txt` settings are unchanged. For example:

```text
borg_param_caution_clw_min_loss = 20
```

```sh
BORG_CORE=borg-rs BORG_PARAM_CAUTION_CLW_MIN_LOSS=20 \
  harness/run.sh harness/out/calibration 1010 0 0 100000 menu
```

Values must be integers in the inclusive range. Invalid numbers, unknown
parameter names and duplicate file settings stop initialization with a
specific error on stderr and exit status 2; they are never clamped. An
environment override replaces the file value before numeric validation.

`params-core.json` in `BORG_RUN_DIR` records every name, default, effective
value, origin (`default`, `borg.txt`, `environment`), unit, bounds, source
location and description. A failed write aborts initialization. The harness
hashes this file into `config.txt` as `params_core_sha256`. Death dossiers
keep the file and hash; encounter families include the hash so environment
arms cannot silently merge into one family. Runs of our original core do
not load these settings. Zoo profile wiring is P3.

The parameter table and all marked hooks are ours. Source locations below
refer to **borg_caution.rs at reborn commit `726e04fa`**, before extraction,
not to the file's shifting line numbers after the hooks.

The core selector accepts exactly `reborn`/`0` and `borg-rs`/`1`.
`BORG_CORE` takes precedence over `borg_reborn_core` in borg.txt; absent
both, the compiled fallback is the original reborn core. Since #479 the shipped
`harness/borg.txt` selects `borg-rs`, so a game reading it plays borg-rs's core;
since #606 `harness/run.sh` plays it too when `BORG_CORE` is unset (`BORG_CORE=reborn` selects the reborn core). Invalid selectors,
including an empty environment value, fail with source/value diagnostics
and exit status 2 instead of silently selecting another measured arm.

## Units and arithmetic

- `hp`, `sp`, `gold`, `level`, `depth`, `count`, `grids` and `votes` use
  their literal units. `danger` uses borg-rs's existing danger score.
- `percent` is on the original 0–100 scale; `permille` is the device
  failure scale, 0–1000. Loss means missing HP, not remaining HP.
- `tenths` is the numerator of `x * parameter / 10`. `multiplier` is the
  factor of `x * parameter`; `divisor` is the denominator of `x / parameter`
  and is always positive. `denominator multiplier` means a factor inside
  a denominator: `danger_melee_hit_power_scale` multiplies `(level + power)`
  before division, so its lower bound remains 1. Integer operations keep
  their original order.
- `turns` uses the existing caller's clock: Borg-clock ticks for memory
  and delays, danger horizons in Borg turns, engine rest count for
  `caution_recall_rest_turns` and `recover_rod_rest_turns`, and the original fuel timeout unit for
  `caution_nasty_light_timeout`. There is no clock conversion.
- The two numeric rest parameters queue `R`, decimal digits, Enter.
  These request engine turns (manual `command.rst:186–194`;
  `ui-command.c:textui_cmd_rest:191–226`). Engine
  `cmd-cave.c:do_cmd_rest:1639–1645` treats 1 as the previous rest count,
  so explicit duration bounds are 2–9999. Defaults 500/100 are unchanged;
  disturbances can interrupt rest before that requested duration.
- Protected-summon power citations with default 1 point to the original
  `p += spell_power` branch: its multiplier was implicit. The nearby
  literal `* 3` belongs to a different branch and is not that default.
- Healing band endpoints remain separate parameters. Changing them can
  intentionally create gaps or overlaps; tune the bands as a policy.

## Constants retained, and why

The following numbers in caution remain literals because they describe
representation or game structure rather than an adjustable decision:

- Class IDs 0–5; `GOAL_FLEE = 7`; inventory light offset 5; key encoding
  (`b'0'`, direction 5); raw engine enums and item/spell IDs.
- Zero tests for a boolean/status, town depth, empty inventory, no danger,
  dead/missing monsters or no goal; -1 sentinels; index zero, loop
  increments and one-based monster-table boundaries.
- Eight neighbor directions, adjacency at one grid, the first retreat step and the 2/3 history offsets
  required to recognize the same bounce pattern. Fast-monster safety's
  two-grid reach is tunable separately.
- 100 for percent conversion and random-number domains, 10 for tenths,
  11 for the regional fear-grid indexing. The RNG domain stays fixed. At defaults the number/order of RNG calls
  is preserved; changing landing samples/trials changes draw counts and
  the subsequent stream. Chance cutoffs are parameters.
- `near.unique >= 10` is the encoded questor category. Depth 100 is
  Morgoth's level, the `< 100` questor exclusion is that boundary, and
  `CDEPTH + 1` is the next dungeon level. The strategy's 98/85/80 depth
  gates are parameters.
- The first point per drained stat counts distinct drains; class-specific
  extra votes and HP/SP-dependent weights are parameters. Checks against
  actual current/max HP and SP or computed danger retain their relationships.
- The diagnostic-only danger cutoff `avoidance / 10` controls a printed
  note, not an action. Comment examples (healing dice and an unused C
  estimate) are documentation, not executed decisions.

## Parameter catalogue

The description and original expression are also available in the registry
and at each source location. The prefix `caution_` is part of every name.

| Name | Default | Unit | Range | Original location |
| --- | ---: | --- | --- | --- |
| `caution_bounce_healthy_tenths` | 7 | tenths | 0–100 | `borg_caution.rs:105` |
| `caution_bounce_limit` | 300 | turns | 0–100000 | `borg_caution.rs:111` |
| `caution_caster_stat_vote` | 1 | votes | 0–100 | `borg_caution.rs:186` |
| `caution_priest_stat_vote` | 1 | votes | 0–100 | `borg_caution.rs:169` |
| `caution_druid_stat_vote` | 1 | votes | 0–100 | `borg_caution.rs:172` |
| `caution_necromancer_stat_vote` | 1 | votes | 0–100 | `borg_caution.rs:175` |
| `caution_warrior_stat_vote` | 1 | votes | 0–100 | `borg_caution.rs:178` |
| `caution_stat_fix_hp_high` | 850 | hp | 0–10000 | `borg_caution.rs:180` |
| `caution_stat_fix_vote_high` | 1 | votes | 0–100 | `borg_caution.rs:181` |
| `caution_stat_fix_hp_low` | 700 | hp | 0–10000 | `borg_caution.rs:183` |
| `caution_stat_fix_vote_low` | 3 | votes | 0–100 | `borg_caution.rs:184` |
| `caution_priest_stat_fix_sp` | 100 | sp | 0–10000 | `borg_caution.rs:187` |
| `caution_priest_stat_fix_votes` | 5 | votes | 0–100 | `borg_caution.rs:190` |
| `caution_mage_stat_fix_sp` | 100 | sp | 0–10000 | `borg_caution.rs:193` |
| `caution_mage_stat_fix_votes` | 5 | votes | 0–100 | `borg_caution.rs:196` |
| `caution_heal_spell_fail` | 15 | percent | 0–100 | `borg_caution.rs:349` |
| `caution_clw_estimate_percent` | 15 | percent | 0–100 | `borg_caution.rs:341` |
| `caution_clw_estimate_min` | 15 | hp | 0–10000 | `borg_caution.rs:342` |
| `caution_csw_estimate_percent` | 20 | percent | 0–100 | `borg_caution.rs:346` |
| `caution_csw_estimate_min` | 25 | hp | 0–10000 | `borg_caution.rs:347` |
| `caution_ccw_estimate_percent` | 25 | percent | 0–100 | `borg_caution.rs:366` |
| `caution_ccw_estimate_min` | 30 | hp | 0–10000 | `borg_caution.rs:367` |
| `caution_heal_estimate_percent` | 35 | percent | 0–100 | `borg_caution.rs:338` |
| `caution_heal_estimate_min` | 300 | hp | 0–10000 | `borg_caution.rs:340` |
| `caution_healing_rod_fail` | 500 | permille | 0–1000 | `borg_caution.rs:342` |
| `caution_ranged_vs_immobile` | 0 (shipped 0, #736) | mode | 0–3 | `borg_caution.rs:1936` |
| `caution_confused_heal_loss` | 80 | percent | 0–100 | `borg_caution.rs:361` |
| `caution_confused_star_loss` | 85 | percent | 0–100 | `borg_caution.rs:373` |
| `caution_confused_star_danger_multiplier` | 2 | multiplier | 0–20 | `borg_caution.rs:374` |
| `caution_confused_staff_fail` | 650 | permille | 0–1000 | `borg_caution.rs:338` |
| `caution_confused_cure_danger_tenths` | 15 | tenths | 0–100 | `borg_caution.rs:340` |
| `caution_confused_escape_danger_multiplier` | 2 | multiplier | 0–20 | `borg_caution.rs:351` |
| `caution_blind_cure_chance` | 85 | percent | 0–100 | `borg_caution.rs:368` |
| `caution_blind_escape_danger_tenths` | 25 | tenths | 0–100 | `borg_caution.rs:372` |
| `caution_blind_heal_loss` | 300 | hp | 0–10000 | `borg_caution.rs:377` |
| `caution_blind_warrior_hp_divisor` | 4 | divisor | 1–100 | `borg_caution.rs:385` |
| `caution_blind_confused_star_loss` | 400 | hp | 0–10000 | `borg_caution.rs:402` |
| `caution_blind_confused_danger_multiplier` | 5 | multiplier | 0–20 | `borg_caution.rs:403` |
| `caution_blind_confused_min_loss` | 100 | hp | 0–10000 | `borg_caution.rs:404` |
| `caution_questor_heal_hp` | 700 | hp | 0–10000 | `borg_caution.rs:413` |
| `caution_questor_holy_word_hp` | 250 | hp | 0–10000 | `borg_caution.rs:414` |
| `caution_questor_holy_word_fail` | 14 | percent | 0–100 | `borg_caution.rs:414` |
| `caution_questor_life_stat_votes` | 5 | votes | 0–100 | `borg_caution.rs:416` |
| `caution_questor_life_loss` | 500 | hp | 0–10000 | `borg_caution.rs:418` |
| `caution_questor_emergency_holy_hp` | 250 | hp | 0–10000 | `borg_caution.rs:430` |
| `caution_questor_emergency_holy_fail` | 5 | percent | 0–100 | `borg_caution.rs:430` |
| `caution_questor_safe_holy_hp` | 550 | hp | 0–10000 | `borg_caution.rs:431` |
| `caution_questor_safe_holy_fail` | 15 | percent | 0–100 | `borg_caution.rs:431` |
| `caution_questor_healing_fail` | 15 | percent | 0–100 | `borg_caution.rs:432` |
| `caution_magi_sp_divisor` | 5 | divisor | 1–100 | `borg_caution.rs:442` |
| `caution_magi_chance` | 50 | percent | 0–100 | `borg_caution.rs:443` |
| `caution_restore_mana_sp_divisor` | 10 | divisor | 1–100 | `borg_caution.rs:452` |
| `caution_restore_mana_sp` | 70 | sp | 0–10000 | `borg_caution.rs:453` |
| `caution_restore_mana_maxsp` | 200 | sp | 0–10000 | `borg_caution.rs:453` |
| `caution_restore_mana_danger_multiplier` | 2 | multiplier | 0–20 | `borg_caution.rs:456` |
| `caution_restore_stat_votes` | 5 | votes | 0–100 | `borg_caution.rs:479` |
| `caution_restore_stat_hp` | 650 | hp | 0–10000 | `borg_caution.rs:481` |
| `caution_heal_unique_chance_bonus` | 10 | percent | 0–100 | `borg_caution.rs:500` |
| `caution_heal_lethal_chance_bonus` | 75 | percent | 0–100 | `borg_caution.rs:505` |
| `caution_heal_nonpriest_chance_penalty` | 25 | percent | 0–100 | `borg_caution.rs:507` |
| `caution_heal_risky_chance_penalty` | 5 | percent | 0–100 | `borg_caution.rs:512` |
| `caution_heal_band1_max_loss` | 15 | percent | 0–100 | `borg_caution.rs:515` |
| `caution_heal_band1_skip_chance` | 98 | percent | 0–100 | `borg_caution.rs:516` |
| `caution_heal_band2_min_loss` | 16 | percent | 0–100 | `borg_caution.rs:517` |
| `caution_heal_band2_max_loss` | 25 | percent | 0–100 | `borg_caution.rs:517` |
| `caution_heal_band2_skip_chance` | 95 | percent | 0–100 | `borg_caution.rs:519` |
| `caution_heal_band3_min_loss` | 26 | percent | 0–100 | `borg_caution.rs:520` |
| `caution_heal_band3_max_loss` | 50 | percent | 0–100 | `borg_caution.rs:520` |
| `caution_heal_band3_skip_chance` | 80 | percent | 0–100 | `borg_caution.rs:522` |
| `caution_heal_band4_min_loss` | 51 | percent | 0–100 | `borg_caution.rs:523` |
| `caution_heal_band4_max_loss` | 65 | percent | 0–100 | `borg_caution.rs:523` |
| `caution_heal_band4_skip_chance` | 50 | percent | 0–100 | `borg_caution.rs:525` |
| `caution_heal_band5_min_loss` | 66 | percent | 0–100 | `borg_caution.rs:526` |
| `caution_heal_band5_max_loss` | 74 | percent | 0–100 | `borg_caution.rs:526` |
| `caution_heal_band5_skip_chance` | 25 | percent | 0–100 | `borg_caution.rs:528` |
| `caution_heal_band6_min_loss` | 75 | percent | 0–100 | `borg_caution.rs:529` |
| `caution_heal_band6_skip_chance` | 1 | percent | 0–100 | `borg_caution.rs:530` |
| `caution_clw_min_loss` | 30 | percent | 0–100 | `borg_caution.rs:540` |
| `caution_clw_max_loss` | 40 | percent | 0–100 | `borg_caution.rs:541` |
| `caution_clw_max_level` | 10 | level | 1–51 | `borg_caution.rs:541` |
| `caution_clw_danger_divisor` | 3 | divisor | 1–100 | `borg_caution.rs:543` |
| `caution_csw_min_loss` | 40 | percent | 0–100 | `borg_caution.rs:552` |
| `caution_csw_max_loss` | 50 | percent | 0–100 | `borg_caution.rs:553` |
| `caution_csw_max_level` | 20 | level | 1–51 | `borg_caution.rs:553` |
| `caution_csw_danger_divisor` | 3 | divisor | 1–100 | `borg_caution.rs:555` |
| `caution_ccw_min_loss` | 50 | percent | 0–100 | `borg_caution.rs:564` |
| `caution_ccw_max_loss` | 55 | percent | 0–100 | `borg_caution.rs:564` |
| `caution_ccw_danger_divisor` | 3 | divisor | 1–100 | `borg_caution.rs:566` |
| `caution_emergency_ccw_hp` | 50 | hp | 0–10000 | `borg_caution.rs:576` |
| `caution_deep_ccw_depth` | 80 | depth | 0–127 | `borg_caution.rs:586` |
| `caution_deep_ccw_danger` | 50 | danger | 0–10000 | `borg_caution.rs:587` |
| `caution_deep_ccw_loss` | 20 | percent | 0–100 | `borg_caution.rs:588` |
| `caution_heal_device_min_loss` | 55 | percent | 0–100 | `borg_caution.rs:596` |
| `caution_conserve_heal_depth` | 98 | depth | 0–127 | `borg_caution.rs:616` |
| `caution_heal_potion_min_loss` | 50 | percent | 0–100 | `borg_caution.rs:626` |
| `caution_heal_all_min_loss` | 60 | percent | 0–100 | `borg_caution.rs:640` |
| `caution_heal_unique_reserve_min_loss` | 65 | percent | 0–100 | `borg_caution.rs:659` |
| `caution_heal_last_resort_loss` | 75 | percent | 0–100 | `borg_caution.rs:685` |
| `caution_cure_safe_danger_tenths` | 2 | tenths | 0–100 | `borg_caution.rs:699` |
| `caution_poison_cure_hp_divisor` | 2 | divisor | 1–100 | `borg_caution.rs:706` |
| `caution_poison_cure_fail` | 60 | percent | 0–100 | `borg_caution.rs:708` |
| `caution_poison_herbal_fail` | 60 | percent | 0–100 | `borg_caution.rs:709` |
| `caution_poison_healing_fail` | 60 | percent | 0–100 | `borg_caution.rs:724` |
| `caution_poison_holy_fail` | 60 | percent | 0–100 | `borg_caution.rs:725` |
| `caution_poison_critical_hp` | 2 | hp | 0–10000 | `borg_caution.rs:744` |
| `caution_poison_critical_hp_divisor` | 20 | divisor | 1–100 | `borg_caution.rs:746` |
| `caution_poison_reserve_hp_divisor` | 20 | divisor | 1–100 | `borg_caution.rs:784` |
| `caution_cut_cure_hp_divisor` | 3 | divisor | 1–100 | `borg_caution.rs:799` |
| `caution_cut_cure_chance` | 20 | percent | 0–100 | `borg_caution.rs:800` |
| `caution_cut_critical_ccw_hp` | 10 | hp | 0–10000 | `borg_caution.rs:805` |
| `caution_cut_critical_hp` | 2 | hp | 0–10000 | `borg_caution.rs:814` |
| `caution_cut_critical_hp_divisor` | 20 | divisor | 1–100 | `borg_caution.rs:816` |
| `caution_cut_reserve_hp_divisor` | 20 | divisor | 1–100 | `borg_caution.rs:839` |
| `caution_desperate_stair_distance` | 3 | grids | 1–100 | `borg_caution.rs:1294` |
| `caution_desperate_adjacent_up_distance` | 2 | grids | 1–100 | `borg_caution.rs:1304` |
| `caution_desperate_scary_distance` | 20 | grids | 1–100 | `borg_caution.rs:1299` |
| `caution_desperate_scary_level` | 20 | level | 1–51 | `borg_caution.rs:1283` |
| `caution_desperate_unique_depth` | 5 | depth | 0–127 | `borg_caution.rs:1274` |
| `caution_desperate_adjacent_down_distance` | 2 | grids | 1–100 | `borg_caution.rs:1355` |
| `caution_retreat_max_distance` | 10 | grids | 1–100 | `borg_caution.rs:1450` |
| `caution_retreat_step_hp_tenths` | 4 | tenths | 0–100 | `borg_caution.rs:1434` |
| `caution_retreat_step_danger_tenths` | 5 | tenths | 0–100 | `borg_caution.rs:1439` |
| `caution_retreat_surrounded_level` | 20 | level | 1–51 | `borg_caution.rs:1444` |
| `caution_retreat_surrounded_distance` | 5 | grids | 1–100 | `borg_caution.rs:1445` |
| `caution_retreat_surrounded_hp_tenths` | 15 | tenths | 0–100 | `borg_caution.rs:1446` |
| `caution_retreat_low_level_hp_multiplier` | 4 | multiplier | 0–20 | `borg_caution.rs:1498` |
| `caution_retreat_monster_age` | 2 | turns | 0–100000 | `borg_caution.rs:1527` |
| `caution_back_surrounded_danger_tenths` | 12 | tenths | 0–100 | `borg_caution.rs:1822` |
| `caution_back_monster_age` | 2 | turns | 0–100000 | `borg_caution.rs:1857` |
| `caution_back_fast_monster_distance` | 2 | grids | 1–100 | `borg_caution.rs:1868` |
| `caution_back_high_level` | 35 | level | 1–51 | `borg_caution.rs:1816` |
| `caution_back_high_level_danger_tenths` | 6 | tenths | 0–100 | `borg_caution.rs:1817` |
| `caution_back_low_level` | 35 | level | 1–51 | `borg_caution.rs:1839` |
| `caution_back_low_level_danger_tenths` | 8 | tenths | 0–100 | `borg_caution.rs:1841` |
| `caution_back_injured_level` | 10 | level | 1–51 | `borg_caution.rs:1885` |
| `caution_back_freedom_depth` | 85 | depth | 0–127 | `borg_caution.rs:1937` |
| `caution_move_antisummon_delay` | 50 | turns | 0–100000 | `borg_caution.rs:2355` |
| `caution_move_max_hp` | 500 | hp | 0–10000 | `borg_caution.rs:2343` |
| `caution_one_blow_monster_age` | 2 | turns | 0–100000 | `borg_caution.rs:2450` |
| `caution_nasty_light_timeout` | 250 | turns | 0–100000 | `borg_caution.rs:5159` |
| `caution_questor_arrival_turns` | 10 | turns | 0–100000 | `borg_caution.rs:5158` |
| `caution_escape_limit` | 3 | count | 0–1000 | `borg_caution.rs:5192` |
| `caution_escape_absolute_limit` | 55 | count | 0–1000 | `borg_caution.rs:5193` |
| `caution_escape_limit_max_depth` | 98 | depth | 0–127 | `borg_caution.rs:5195` |
| `caution_escape_flee_limit` | 3 | count | 0–1000 | `borg_caution.rs:5201` |
| `caution_swap_danger_divisor` | 3 | divisor | 1–100 | `borg_caution.rs:5388` |
| `caution_recall_prep_turns` | 2 | turns | 0–100000 | `borg_caution.rs:5421` |
| `caution_restock_town_delay` | 200 | turns | 0–100000 | `borg_caution.rs:5435` |
| `caution_restock_ccw_count` | 2 | count | 0–1000 | `borg_caution.rs:5449` |
| `caution_restock_food_count` | 3 | count | 0–1000 | `borg_caution.rs:5450` |
| `caution_restock_fuel_count` | 2 | count | 0–1000 | `borg_caution.rs:5451` |
| `caution_restock_level_delay` | 400 | turns | 0–100000 | `borg_caution.rs:5452` |
| `caution_flee_danger_hp_multiplier` | 2 | multiplier | 0–20 | `borg_caution.rs:5017` |
| `caution_flee_max_level` | 50 | level | 1–51 | `borg_caution.rs:5473` |
| `caution_town_flee_max_level` | 50 | level | 1–51 | `borg_caution.rs:5487` |
| `caution_stair_low_level` | 5 | level | 1–51 | `borg_caution.rs:5530` |
| `caution_stair_danger_divisor` | 2 | divisor | 1–100 | `borg_caution.rs:5531` |
| `caution_breeder_flee_max_level` | 15 | level | 1–51 | `borg_caution.rs:5267` |
| `caution_desperate_max_level` | 35 | level | 1–51 | `borg_caution.rs:5286` |
| `caution_retreat_danger_divisor` | 3 | divisor | 1–100 | `borg_caution.rs:9324` |
| `caution_back_danger_tenths` | 4 | tenths | 0–100 | `borg_caution.rs:5374` |
| `caution_confused_emergency_loss` | 300 | hp | 0–10000 | `borg_caution.rs:5402` |
| `caution_fear_cure_chance` | 70 | percent | 0–100 | `borg_caution.rs:5425` |
| `caution_fear_berserk_fail` | 25 | percent | 0–100 | `borg_caution.rs:5803` |
| `caution_fear_hero_fail` | 25 | percent | 0–100 | `borg_caution.rs:5804` |
| `caution_fear_holy_fail` | 25 | percent | 0–100 | `borg_caution.rs:5811` |
| `caution_flee_low_hp_divisor` | 3 | divisor | 1–100 | `borg_caution.rs:5819` |
| `caution_flee_moderate_hp_divisor` | 2 | divisor | 1–100 | `borg_caution.rs:5820` |
| `caution_flee_hp_per_level` | 3 | hp_per_level | 0–100 | `borg_caution.rs:5821` |
| `caution_flee_ccw_count` | 3 | count | 0–1000 | `borg_caution.rs:5450` |
| `caution_flee_heal_count` | 1 | count | 0–1000 | `borg_caution.rs:5451` |
| `caution_flee_low_hp_chance` | 25 | percent | 0–100 | `borg_caution.rs:5454` |
| `caution_flee_status_hp_divisor` | 2 | divisor | 1–100 | `borg_caution.rs:5473` |
| `caution_flee_status_chance` | 25 | percent | 0–100 | `borg_caution.rs:5476` |
| `caution_reserve_critical_hp_divisor` | 10 | divisor | 1–100 | `borg_caution.rs:5857` |
| `caution_reserve_escape_count` | 2 | count | 0–1000 | `borg_caution.rs:5859` |
| `caution_reserve_danger_hp_divisor` | 4 | divisor | 1–100 | `borg_caution.rs:5860` |
| `caution_reserve_heal_count` | 5 | count | 0–1000 | `borg_caution.rs:5862` |
| `caution_reserve_surplus_hp_divisor` | 4 | divisor | 1–100 | `borg_caution.rs:5862` |
| `caution_reserve_unique_loss` | 600 | hp | 0–10000 | `borg_caution.rs:5864` |
| `caution_reserve_unique_depth` | 85 | depth | 0–127 | `borg_caution.rs:5866` |
| `caution_recall_danger_multiplier` | 2 | multiplier | 0–20 | `borg_caution.rs:5906` |
| `caution_stair_danger_max_level` | 49 | level | 1–51 | `borg_caution.rs:8914` |
| `caution_stair_min_food` | 2 | count | 0–1000 | `borg_caution.rs:8944` |
| `caution_sell_max_level` | 25 | level | 1–51 | `borg_caution.rs:8919` |
| `caution_sell_max_gold` | 25000 | gold | 0–1000000 | `borg_caution.rs:8953` |
| `caution_sell_min_count` | 13 | count | 0–1000 | `borg_caution.rs:8954` |
| `caution_recall_mana_maxsp` | 60 | sp | 0–10000 | `borg_caution.rs:9164` |
| `caution_recall_mana_divisor` | 4 | divisor | 1–100 | `borg_caution.rs:9165` |
| `caution_recall_phase_tolerance` | 50 | percent | 0–100 | `borg_caution.rs:9178` |
| `caution_recall_phase_horizon` | 1 | turns | 1–100000 | `borg_caution.rs:9179` |
| `caution_recall_phase_fail` | 30 | percent | 0–100 | `borg_caution.rs:9184` |
| `caution_recall_portal_fail` | 30 | percent | 0–100 | `borg_caution.rs:9185` |
| `caution_recall_horde_wait` | 0 (shipped 1) | flag | 0–1 | `borg_caution.rs:6488` |
| `caution_recall_horde_count` | 7 | monsters | 1–100 | `borg_caution.rs:6498` |
| `caution_recall_horde_area_hits` | 2 | monsters | 1–100 | `borg_caution.rs:6515` |
| `caution_recall_horde_radius` | 3 | grids | 1–20 | `borg_caution.rs:6489` |
| `caution_recall_cure_loss` | 100 | hp | 0–10000 | `borg_caution.rs:9204` |
| `caution_recall_heal_loss` | 150 | hp | 0–10000 | `borg_caution.rs:9167` |
| `caution_retreat_danger_horizon` | 1 | turns | 1–10 | `borg_caution.rs:1459` |
| `caution_back_danger_horizon` | 1 | turns | 1–10 | `borg_caution.rs:1917` |
| `caution_danger_horizon` | 1 | turns | 1–10 | `borg_caution.rs:5250` |
| `caution_recall_rest_turns` | 500 | turns | 2–9999 | `borg_caution.rs:5407` |
| `caution_combat_heal` | 0 | flag | 0–1 | `borg_combat_heal.rs:70` |
| `caution_combat_heal_min_loss` | 20 | percent | 0–100 | `borg_combat_heal.rs:108` |
| `caution_heal_when_outmatched` | 0 | flag | 0–1 | `borg_caution.rs:252` |
| `caution_heal_outmatched_min_loss` | 50 | percent | 0–100 | `borg_caution.rs:256` |


## P1.2: danger and escape (#220)

The source locations in this section refer to **reborn `30ab9d66`**, before
these hooks. They are separate from caution's original locations above.
The registry's single generated enum/table keeps indices, names and defaults
in step. Existing configuration precedence, recording and dossier hashes
apply unchanged to the added names.

The new controls cover per-blow hit-power estimates and fear supplements;
per-spell status/inventory/summon risk weights; danger caps; low-level,
sleep/confusion and stuck-monster adjustments; regional fear; the escape
priority ladder; spell-failure tolerances; HP/SP/depth/count cutoffs; and
Phase Door/teleport sampling budgets and danger horizons. These are the
vendored policy's existing values, not recommended tuning settings.

`hit_power`, `save_points`, `sleep_rating`, `energy_tenths`, `ac`,
`coefficient` and `freedom_score` are native model units. The stair-freedom
penalty multiplies doubled distance (the existing `double_distance`), not
ordinary grids. The hit-luck bias is in percentage points and can exceed
100 before the existing probability cap; its default is 150. In contrast,
ordinary probability thresholds stay in 0–100. Level offsets use `levels`.

Sampling tolerances count scary samples, not a newly normalized percentage.
The default sample budget is 100. If that budget changes, choose the
landing tolerances on the same count scale. Sampling budgets and danger
horizons must be positive; divisions have positive denominators. No RNG
call or search order changes when the defaults are used.

The fast-player threshold is bounded at its original 135 or below. Assumed
player speeds are 110–189, leaving room for the unchanged +10 haste in the
200-entry energy table. The low-HP monster-speed bonus is 0–3, so an
override cannot increase it beyond the original adjustment. These bounds
protect table indexing; they are not a measurement of gameplay benefit.
The non-questor unique-count cutoffs stop at 9, below the questor encoding
of 10 (`borg_flow_kill.rs`, the nearby-monster scan).

### Retained constants and mechanics-model data

These remain literals. Extracting policy values does not correct or retune
the vendored mechanics model:

- Engine IDs (classes, spells, blow effects, terrain, curses), feature
  masks, table boundaries, array dimensions, the regional `/ 11` geometry,
  inventory offset 5, the eight adjacent grids, unit adjacency and loop
  counters/sentinels. Zero indicates absent/dead/no damage, or initializes
  an accumulator. A zero protected-summon fear branch remains a categorical
  exemption, not a knob that enables a new risk term.
- Actual blow dice, HP-based breath damage/caps, elemental resistance and
  immunity reductions, and spell-power damage expressions stay with the
  copied attack model. See upstream `lib/gamedata/monster.txt`,
  `monster_spell.txt`, `src/list-elements.h` and the corresponding handlers
  at engine `42cd156ac`. The model is legacy data, **not a claim that every
  expression matches today's engine**. Supplementary fear and status
  penalties are parameters; the direct damage formulas are not.
- A shield's +50 AC is engine data (`src/player-calcs.c:2160–2162`). The
  protection-from-evil divisor is now a parameter: the legacy factor 2 is
  an approximation, while `src/mon-attack.c:597–609` uses the player's level
  in `randint0(100) + level > 50`. Haste/slow's 10 speed,
  the percentage denominator 100, the game's 100 energy per action and
  the danger model's tenth-action conversion/ceiling remain units and
  arithmetic, not tunable thresholds.
- The 10/20 energy branch boundaries delimit one action and move-then-cast
  in the one-step movement simulator. Its cap of 20 belongs to that
  algorithm. `danger_minimum_monster_energy` is the separate policy floor.
- Stat 3 is the minimum drainable stat; saving/theft escape checks at 100
  represent a guaranteed roll. Crush's strict `HP < 4 * clevel` condition
  is game damage (`lib/gamedata/class.txt:1038–1044`,
  `src/project-mon.c:1004–1013`), not a safety margin. The hit-power values
  are deliberately named: for example, the legacy HURT 60 and POISON 5
  differ from `blow_effects.txt`'s current 40 and 20. Defaults preserve the
  old model rather than silently carrying a mechanics correction.
- Questor encoding 10 and game levels 99/100 remain categorical game data.
  Town depth 0 and the starvation check on the first dungeon level remain
  locations, not policy cutoffs. The 80/95/97 depth gates are parameters.
- Phase's radius 10, the legacy teleport radius 100 and half-radius sampling
  interval remain with the copied landing model, as do lash/spit reach
  checks at 3/4. The fixed lash/spit damage estimates themselves are named.
  The landing model is not today's exact teleport distribution: the manual
  ch. 13 and engine `effect_handler_TELEPORT` describe span-based long
  teleports and ±25% distance. Source carry #595 is already flagged by the
  refresh report; that correction would change default play and is not
  part of this extraction.
- Raw keys, direction 5, recall reply characters, local-map boundaries and
  panel offsets are engine interface data. The freedom score's distance
  subtraction is the definition of that score; its base values, close
  range and distance penalty are parameters.

### Additional parameter catalogue

| Name | Default | Unit | Range | Original location |
| --- | ---: | --- | --- | --- |
| `danger_monblow_hurt_fear` | 400 | danger | 0–5000 | `borg_danger.rs:208` |
| `danger_monblow_hurt_hit_power` | 60 | hit_power | 0–1000 | `borg_danger.rs:210` |
| `danger_monblow_poison_hit_power` | 5 | hit_power | 0–1000 | `borg_danger.rs:218` |
| `danger_monblow_poison_fear` | 10 | danger | 0–5000 | `borg_danger.rs:226` |
| `danger_monblow_disenchant_hit_power` | 20 | hit_power | 0–1000 | `borg_danger.rs:234` |
| `danger_monblow_disenchant_fear` | 500 | danger | 0–5000 | `borg_danger.rs:239` |
| `danger_monblow_drain_charges_fear` | 20 | danger | 0–5000 | `borg_danger.rs:248` |
| `danger_monblow_drain_charges_hit_power` | 15 | hit_power | 0–1000 | `borg_danger.rs:249` |
| `danger_monblow_eat_gold_fear` | 50 | danger | 0–5000 | `borg_danger.rs:259` |
| `danger_monblow_eat_gold_hit_power` | 5 | hit_power | 0–1000 | `borg_danger.rs:261` |
| `danger_monblow_eat_gold_fear_2` | 5 | danger | 0–5000 | `borg_danger.rs:274` |
| `danger_monblow_eat_item_hit_power` | 5 | hit_power | 0–1000 | `borg_danger.rs:282` |
| `danger_monblow_eat_item_fear` | 5 | danger | 0–5000 | `borg_danger.rs:289` |
| `danger_monblow_eat_food_hit_power` | 5 | hit_power | 0–1000 | `borg_danger.rs:297` |
| `danger_monblow_eat_food_fear` | 5 | danger | 0–5000 | `borg_danger.rs:302` |
| `danger_monblow_eat_light_hit_power` | 5 | hit_power | 0–1000 | `borg_danger.rs:310` |
| `danger_monblow_eat_light_fear` | 5 | danger | 0–5000 | `borg_danger.rs:319` |
| `danger_monblow_acid_fear` | 200 | danger | 0–5000 | `borg_danger.rs:359` |
| `danger_monblow_elec_hit_power` | 10 | hit_power | 0–1000 | `borg_danger.rs:348` |
| `danger_monblow_elec_damage_multiplier` | 2 | multiplier | 0–50 | `borg_danger.rs:356` |
| `danger_monblow_fire_hit_power` | 10 | hit_power | 0–1000 | `borg_danger.rs:367` |
| `danger_monblow_fire_damage_multiplier` | 2 | multiplier | 0–50 | `borg_danger.rs:375` |
| `danger_monblow_cold_hit_power` | 10 | hit_power | 0–1000 | `borg_danger.rs:386` |
| `danger_monblow_cold_damage_multiplier` | 2 | multiplier | 0–50 | `borg_danger.rs:394` |
| `danger_monblow_blind_hit_power` | 2 | hit_power | 0–1000 | `borg_danger.rs:402` |
| `danger_monblow_blind_fear` | 10 | danger | 0–5000 | `borg_danger.rs:407` |
| `danger_monblow_blind_fear_2` | 75 | danger | 0–5000 | `borg_danger.rs:409` |
| `danger_monblow_confuse_hit_power` | 10 | hit_power | 0–1000 | `borg_danger.rs:418` |
| `danger_monblow_confuse_fear` | 200 | danger | 0–5000 | `borg_danger.rs:423` |
| `danger_monblow_confuse_fear_2` | 200 | danger | 0–5000 | `borg_danger.rs:425` |
| `danger_monblow_terrify_hit_power` | 10 | hit_power | 0–1000 | `borg_danger.rs:434` |
| `danger_monblow_terrify_damage_multiplier` | 2 | multiplier | 0–50 | `borg_danger.rs:439` |
| `danger_monblow_paralyze_hit_power` | 2 | hit_power | 0–1000 | `borg_danger.rs:447` |
| `danger_monblow_paralyze_fear` | 200 | danger | 0–5000 | `borg_danger.rs:451` |
| `danger_monblow_lose_str_fear` | 150 | danger | 0–5000 | `borg_danger.rs:474` |
| `danger_monblow_lose_str_fear_2` | 100 | danger | 0–5000 | `borg_danger.rs:477` |
| `danger_monblow_lose_dex_fear` | 150 | danger | 0–5000 | `borg_danger.rs:498` |
| `danger_monblow_lose_dex_fear_2` | 100 | danger | 0–5000 | `borg_danger.rs:501` |
| `danger_monblow_lose_con_fear` | 150 | danger | 0–5000 | `borg_danger.rs:526` |
| `danger_monblow_lose_con_fear_2` | 100 | danger | 0–5000 | `borg_danger.rs:529` |
| `danger_monblow_lose_int_fear` | 150 | danger | 0–5000 | `borg_danger.rs:553` |
| `danger_monblow_lose_int_fear_2` | 50 | danger | 0–5000 | `borg_danger.rs:556` |
| `danger_monblow_lose_wis_fear` | 150 | danger | 0–5000 | `borg_danger.rs:577` |
| `danger_monblow_lose_wis_fear_2` | 50 | danger | 0–5000 | `borg_danger.rs:580` |
| `danger_monblow_lose_all_hit_power` | 2 | hit_power | 0–1000 | `borg_danger.rs:589` |
| `danger_monblow_shatter_hit_power` | 60 | hit_power | 0–1000 | `borg_danger.rs:596` |
| `danger_monblow_shatter_fear` | 150 | danger | 0–5000 | `borg_danger.rs:598` |
| `danger_monblow_hallu_fear` | 250 | danger | 0–5000 | `borg_danger.rs:636` |
| `danger_rsf_shriek_fear` | 5 | danger | 0–5000 | `borg_danger.rs:795` |
| `danger_rsf_br_acid_fear` | 40 | danger | 0–5000 | `borg_danger.rs:838` |
| `danger_rsf_br_elec_fear` | 20 | danger | 0–5000 | `borg_danger.rs:857` |
| `danger_rsf_br_fire_fear` | 40 | danger | 0–5000 | `borg_danger.rs:876` |
| `danger_rsf_br_cold_fear` | 20 | danger | 0–5000 | `borg_danger.rs:895` |
| `danger_rsf_br_pois_fear` | 20 | danger | 0–5000 | `borg_danger.rs:917` |
| `danger_rsf_br_neth_fear` | 125 | danger | 0–5000 | `borg_danger.rs:931` |
| `danger_rsf_br_light_fear` | 20 | danger | 0–5000 | `borg_danger.rs:947` |
| `danger_rsf_br_light_fear_2` | 20 | danger | 0–5000 | `borg_danger.rs:949` |
| `danger_rsf_br_dark_fear` | 20 | danger | 0–5000 | `borg_danger.rs:968` |
| `danger_rsf_br_dark_fear_2` | 20 | danger | 0–5000 | `borg_danger.rs:970` |
| `danger_rsf_br_soun_fear` | 500 | danger | 0–5000 | `borg_danger.rs:988` |
| `danger_rsf_br_soun_fear_2` | 1000 | danger | 0–5000 | `borg_danger.rs:991` |
| `danger_rsf_br_soun_fear_3` | 50 | danger | 0–5000 | `borg_danger.rs:994` |
| `danger_rsf_br_chao_fear` | 100 | danger | 0–5000 | `borg_danger.rs:1007` |
| `danger_rsf_br_chao_fear_2` | 200 | danger | 0–5000 | `borg_danger.rs:1011` |
| `danger_rsf_br_dise_fear` | 500 | danger | 0–5000 | `borg_danger.rs:1026` |
| `danger_rsf_br_nexu_fear` | 100 | danger | 0–5000 | `borg_danger.rs:1042` |
| `danger_rsf_br_time_fear` | 250 | danger | 0–5000 | `borg_danger.rs:1052` |
| `danger_rsf_br_iner_fear` | 100 | danger | 0–5000 | `borg_danger.rs:1062` |
| `danger_rsf_br_grav_fear` | 100 | danger | 0–5000 | `borg_danger.rs:1072` |
| `danger_rsf_br_grav_fear_2` | 500 | danger | 0–5000 | `borg_danger.rs:1078` |
| `danger_rsf_br_grav_fear_3` | 1000 | danger | 0–5000 | `borg_danger.rs:1081` |
| `danger_rsf_br_shar_fear` | 50 | danger | 0–5000 | `borg_danger.rs:1098` |
| `danger_rsf_br_plas_fear` | 100 | danger | 0–5000 | `borg_danger.rs:1112` |
| `danger_rsf_br_plas_fear_2` | 500 | danger | 0–5000 | `borg_danger.rs:1115` |
| `danger_rsf_br_plas_fear_3` | 1000 | danger | 0–5000 | `borg_danger.rs:1118` |
| `danger_rsf_br_wall_fear` | 100 | danger | 0–5000 | `borg_danger.rs:1133` |
| `danger_rsf_br_wall_fear_2` | 500 | danger | 0–5000 | `borg_danger.rs:1136` |
| `danger_rsf_br_wall_fear_3` | 50 | danger | 0–5000 | `borg_danger.rs:1139` |
| `danger_rsf_ba_acid_fear` | 40 | danger | 0–5000 | `borg_danger.rs:1172` |
| `danger_rsf_ba_elec_fear` | 20 | danger | 0–5000 | `borg_danger.rs:1187` |
| `danger_rsf_ba_fire_fear` | 40 | danger | 0–5000 | `borg_danger.rs:1202` |
| `danger_rsf_ba_cold_fear` | 20 | danger | 0–5000 | `borg_danger.rs:1217` |
| `danger_rsf_ba_pois_fear` | 20 | danger | 0–5000 | `borg_danger.rs:1235` |
| `danger_rsf_ba_shar_fear` | 20 | danger | 0–5000 | `borg_danger.rs:1247` |
| `danger_rsf_ba_neth_fear` | 250 | danger | 0–5000 | `borg_danger.rs:1259` |
| `danger_rsf_ba_wate_fear` | 500 | danger | 0–5000 | `borg_danger.rs:1269` |
| `danger_rsf_ba_wate_fear_2` | 1000 | danger | 0–5000 | `borg_danger.rs:1272` |
| `danger_rsf_ba_wate_fear_3` | 50 | danger | 0–5000 | `borg_danger.rs:1278` |
| `danger_rsf_ba_wate_fear_4` | 20 | danger | 0–5000 | `borg_danger.rs:1280` |
| `danger_rsf_ba_mana_fear` | 50 | danger | 0–5000 | `borg_danger.rs:1287` |
| `danger_rsf_ba_holy_fear` | 50 | danger | 0–5000 | `borg_danger.rs:1293` |
| `danger_rsf_ba_dark_fear` | 20 | danger | 0–5000 | `borg_danger.rs:1308` |
| `danger_rsf_ba_dark_fear_2` | 20 | danger | 0–5000 | `borg_danger.rs:1310` |
| `danger_rsf_ba_light_fear` | 20 | danger | 0–5000 | `borg_danger.rs:1326` |
| `danger_rsf_ba_light_fear_2` | 20 | danger | 0–5000 | `borg_danger.rs:1328` |
| `danger_rsf_storm_fear` | 500 | danger | 0–5000 | `borg_danger.rs:1339` |
| `danger_rsf_storm_fear_2` | 1000 | danger | 0–5000 | `borg_danger.rs:1342` |
| `danger_rsf_drain_mana_fear` | 100 | danger | 0–5000 | `borg_danger.rs:1350` |
| `danger_rsf_brain_smash_fear` | 200 | danger | 0–5000 | `borg_danger.rs:1362` |
| `danger_rsf_bo_acid_fear` | 40 | danger | 0–5000 | `borg_danger.rs:1390` |
| `danger_rsf_bo_elec_fear` | 20 | danger | 0–5000 | `borg_danger.rs:1406` |
| `danger_rsf_bo_fire_fear` | 40 | danger | 0–5000 | `borg_danger.rs:1422` |
| `danger_rsf_bo_cold_fear` | 20 | danger | 0–5000 | `borg_danger.rs:1438` |
| `danger_rsf_bo_neth_fear` | 200 | danger | 0–5000 | `borg_danger.rs:1465` |
| `danger_rsf_bo_wate_fear` | 500 | danger | 0–5000 | `borg_danger.rs:1476` |
| `danger_rsf_bo_wate_fear_2` | 1000 | danger | 0–5000 | `borg_danger.rs:1479` |
| `danger_rsf_bo_wate_fear_3` | 20 | danger | 0–5000 | `borg_danger.rs:1485` |
| `danger_rsf_bo_wate_fear_4` | 20 | danger | 0–5000 | `borg_danger.rs:1487` |
| `danger_rsf_bo_mana_fear` | 50 | danger | 0–5000 | `borg_danger.rs:1495` |
| `danger_rsf_bo_plas_fear` | 500 | danger | 0–5000 | `borg_danger.rs:1506` |
| `danger_rsf_bo_plas_fear_2` | 1000 | danger | 0–5000 | `borg_danger.rs:1509` |
| `danger_rsf_bo_ice_fear` | 20 | danger | 0–5000 | `borg_danger.rs:1517` |
| `danger_rsf_bo_ice_fear_2` | 50 | danger | 0–5000 | `borg_danger.rs:1523` |
| `danger_rsf_bo_ice_fear_3` | 1000 | danger | 0–5000 | `borg_danger.rs:1526` |
| `danger_rsf_scare_fear` | 10 | danger | 0–5000 | `borg_danger.rs:1560` |
| `danger_rsf_blind_fear` | 10 | danger | 0–5000 | `borg_danger.rs:1572` |
| `danger_rsf_conf_fear` | 10 | danger | 0–5000 | `borg_danger.rs:1583` |
| `danger_rsf_slow_fear` | 5 | danger | 0–5000 | `borg_danger.rs:1594` |
| `danger_rsf_hold_fear` | 150 | danger | 0–5000 | `borg_danger.rs:1604` |
| `danger_rsf_haste_fear` | 10 | danger | 0–5000 | `borg_danger.rs:1609` |
| `danger_rsf_heal_fear` | 10 | danger | 0–5000 | `borg_danger.rs:1614` |
| `danger_rsf_tport_fear` | 10 | danger | 0–5000 | `borg_danger.rs:1623` |
| `danger_rsf_tele_to_fear` | 20 | danger | 0–5000 | `borg_danger.rs:1628` |
| `danger_rsf_tele_self_to_fear` | 20 | danger | 0–5000 | `borg_danger.rs:1633` |
| `danger_rsf_tele_away_fear` | 10 | danger | 0–5000 | `borg_danger.rs:1638` |
| `danger_rsf_tele_level_fear` | 50 | danger | 0–5000 | `borg_danger.rs:1644` |
| `danger_rsf_darkness_fear` | 5 | danger | 0–5000 | `borg_danger.rs:1650` |
| `danger_rsf_traps_fear` | 50 | danger | 0–5000 | `borg_danger.rs:1655` |
| `danger_rsf_forget_fear` | 500 | danger | 0–5000 | `borg_danger.rs:1662` |
| `danger_rsf_forget_fear_2` | 30 | danger | 0–5000 | `borg_danger.rs:1664` |
| `danger_rsf_shapechange_fear` | 200 | danger | 0–5000 | `borg_danger.rs:1671` |
| `danger_rsf_s_kin_power_multiplier` | 3 | multiplier | 0–50 | `borg_danger.rs:1688` |
| `danger_rsf_s_kin_power_multiplier_2` | 7 | multiplier | 0–50 | `borg_danger.rs:1691` |
| `danger_summon_unique_percent` | 75 | percent | 0–100 | `borg_danger.rs:1696` |
| `danger_rsf_s_hi_demon_power_multiplier` | 6 | multiplier | 0–50 | `borg_danger.rs:1706` |
| `danger_rsf_s_hi_demon_power_multiplier_2` | 12 | multiplier | 0–50 | `borg_danger.rs:1709` |
| `danger_rsf_s_monster_power_multiplier` | 5 | multiplier | 0–50 | `borg_danger.rs:1723` |
| `danger_rsf_s_monsters_power_multiplier` | 7 | multiplier | 0–50 | `borg_danger.rs:1733` |
| `danger_rsf_s_animal_power_multiplier` | 5 | multiplier | 0–50 | `borg_danger.rs:1747` |
| `danger_rsf_s_hydra_power_multiplier` | 2 | multiplier | 0–50 | `borg_danger.rs:1762` |
| `danger_rsf_s_hydra_power_multiplier_2` | 5 | multiplier | 0–50 | `borg_danger.rs:1765` |
| `danger_rsf_s_ainu_power_multiplier` | 3 | multiplier | 0–50 | `borg_danger.rs:1780` |
| `danger_rsf_s_ainu_power_multiplier_2` | 7 | multiplier | 0–50 | `borg_danger.rs:1783` |
| `danger_rsf_s_demon_power_multiplier` | 3 | multiplier | 0–50 | `borg_danger.rs:1798` |
| `danger_rsf_s_demon_power_multiplier_2` | 7 | multiplier | 0–50 | `borg_danger.rs:1801` |
| `danger_rsf_s_hi_undead_power_multiplier` | 6 | multiplier | 0–50 | `borg_danger.rs:1816` |
| `danger_rsf_s_hi_undead_power_multiplier_2` | 12 | multiplier | 0–50 | `borg_danger.rs:1819` |
| `danger_rsf_s_hi_dragon_power_multiplier` | 6 | multiplier | 0–50 | `borg_danger.rs:1834` |
| `danger_rsf_s_hi_dragon_power_multiplier_2` | 12 | multiplier | 0–50 | `borg_danger.rs:1837` |
| `danger_rsf_s_unique_power_multiplier` | 3 | multiplier | 0–50 | `borg_danger.rs:1852` |
| `danger_rsf_s_unique_power_multiplier_2` | 6 | multiplier | 0–50 | `borg_danger.rs:1855` |
| `danger_unknown_physical` | 1000 | danger | 0–5000 | `borg_danger.rs:175` |
| `danger_knockout_max_sides` | 3 | count | 0–1000 | `borg_danger.rs:207` |
| `danger_knockout_min_dice` | 5 | count | 0–1000 | `borg_danger.rs:207` |
| `danger_gold_theft_low_level` | 5 | level | 1–51 | `borg_danger.rs:258` |
| `danger_gold_theft_min_gold` | 100 | gold | 0–1000000 | `borg_danger.rs:267` |
| `danger_gold_theft_max_gold` | 100000 | gold | 0–1000000 | `borg_danger.rs:270` |
| `danger_food_theft_reserve` | 5 | count | 0–1000 | `borg_danger.rs:298` |
| `danger_fuel_theft_reserve` | 5 | count | 0–1000 | `borg_danger.rs:315` |
| `danger_str_drain_low_stat` | 10 | stat | 3–238 | `borg_danger.rs:476` |
| `danger_dex_drain_low_stat` | 10 | stat | 3–238 | `borg_danger.rs:500` |
| `danger_con_drain_low_stat` | 8 | stat | 3–238 | `borg_danger.rs:528` |
| `danger_shatter_ac_cap` | 150 | ac | 0–1000 | `borg_danger.rs:595` |
| `danger_shatter_ac_divisor` | 250 | divisor | 1–1000 | `borg_danger.rs:595` |
| `danger_exp10_fear` | 100 | danger | 0–5000 | `borg_danger.rs:608` |
| `danger_exp_ignore_level` | 50 | level | 1–51 | `borg_danger.rs:608` |
| `danger_exp20_fear` | 150 | danger | 0–5000 | `borg_danger.rs:609` |
| `danger_exp40_fear` | 200 | danger | 0–5000 | `borg_danger.rs:610` |
| `danger_exp80_fear` | 250 | danger | 0–5000 | `borg_danger.rs:611` |
| `danger_melee_hit_luck_percent` | 150 | percent | 100–300 | `borg_danger.rs:657` |
| `danger_melee_hit_ac_scale` | 300 | coefficient | 0–1000 | `borg_danger.rs:657` |
| `danger_melee_hit_ac_divisor` | 4 | divisor | 1–1000 | `borg_danger.rs:657` |
| `danger_melee_hit_power_scale` | 3 | denominator multiplier | 1–1000 | `borg_danger.rs:657` |
| `danger_melee_hit_floor_percent` | 5 | percent | 0–100 | `borg_danger.rs:663` |
| `danger_summon_protected_divisor` | 100 | divisor | 1–1000 | `borg_danger.rs:739` |
| `danger_summon_corridor_divisor` | 1000 | divisor | 1–10000 | `borg_danger.rs:742` |
| `danger_unknown_spell` | 1000 | danger | 0–5000 | `borg_danger.rs:766` |
| `danger_brain_smash_save_weight` | 2 | multiplier | 0–50 | `borg_danger.rs:1362` |
| `danger_cause4_save_bias` | 120 | save_points | 0–1000 | `borg_danger.rs:1374` |
| `danger_forget_low_sp` | 15 | sp | 0–10000 | `borg_danger.rs:1661` |
| `danger_ignore_side_effects_depth` | 75 | depth | 0–127 | `borg_danger.rs:1876` |
| `danger_corridor_spell_tenths` | 7 | tenths | 0–30 | `borg_danger.rs:1901` |
| `danger_worst_spell_average_tenths` | 15 | tenths | 0–30 | `borg_danger.rs:1948` |
| `danger_worst_spell_hp_tenths` | 8 | tenths | 0–30 | `borg_danger.rs:1948` |
| `danger_sleep_level_margin` | 15 | level | 1–51 | `borg_danger.rs:2052` |
| `danger_ghost_monster` | 100 | danger | 0–5000 | `borg_danger.rs:2183` |
| `danger_monster_max_distance` | 20 | grids | 1–100 | `borg_danger.rs:2215` |
| `danger_fast_player_threshold` | 135 | speed | 110–135 | `borg_danger.rs:2220` |
| `danger_fast_player_unique_speed` | 120 | speed | 110–189 | `borg_danger.rs:2221` |
| `danger_fast_player_normal_speed` | 125 | speed | 110–189 | `borg_danger.rs:2221` |
| `danger_low_hp_speed_limit` | 20 | hp | 0–10000 | `borg_danger.rs:2180` |
| `danger_low_hp_monster_speed_bonus` | 3 | speed | 0–3 | `borg_danger.rs:2181` |
| `danger_minimum_monster_energy` | 10 | energy_tenths | 1–100 | `borg_danger.rs:2235` |
| `danger_stuck_bounce_limit` | 1200 | count | 0–10000 | `borg_danger.rs:2296` |
| `danger_stuck_level_turns` | 25000 | turns | 0–100000 | `borg_danger.rs:2296` |
| `danger_stuck_melee_divisor` | 5 | divisor | 1–1000 | `borg_danger.rs:2297` |
| `danger_breeder_melee_max_level` | 20 | level | 1–51 | `borg_danger.rs:2311` |
| `danger_breeder_melee_extra_tenths` | 15 | tenths | 0–30 | `borg_danger.rs:2313` |
| `danger_friends_melee_max_level` | 20 | level | 1–51 | `borg_danger.rs:2319` |
| `danger_friends_melee_low_level` | 15 | level | 1–51 | `borg_danger.rs:2320` |
| `danger_friends_melee_low_extra_tenths` | 18 | tenths | 0–30 | `borg_danger.rs:2322` |
| `danger_friends_melee_extra_tenths` | 13 | tenths | 0–30 | `borg_danger.rs:2164` |
| `danger_sleeping_melee_alertness` | 5 | sleep_rating | 0–1000 | `borg_danger.rs:2170` |
| `danger_sleeping_melee_min_level` | 25 | level | 1–51 | `borg_danger.rs:2172` |
| `danger_sleeping_melee_divisor` | 2 | divisor | 1–1000 | `borg_danger.rs:2173` |
| `danger_sleep2_melee_weak_level` | 20 | level | 1–51 | `borg_danger.rs:2183` |
| `danger_sleep2_melee_weak_hp_divisor` | 2 | divisor | 1–1000 | `borg_danger.rs:2183` |
| `danger_sleep2_melee_divisor` | 3 | divisor | 1–1000 | `borg_danger.rs:2186` |
| `danger_sleep_melee_weak_level` | 20 | level | 1–51 | `borg_danger.rs:2192` |
| `danger_sleep_melee_weak_hp_divisor` | 2 | divisor | 1–1000 | `borg_danger.rs:2192` |
| `danger_sleep_melee_distance_offset` | 2 | count | 0–1000 | `borg_danger.rs:2195` |
| `danger_confused_melee_divisor` | 2 | divisor | 1–1000 | `borg_danger.rs:2204` |
| `danger_stunned_melee_numerator` | 10 | coefficient | 0–1000 | `borg_danger.rs:2207` |
| `danger_stunned_melee_divisor` | 13 | divisor | 1–1000 | `borg_danger.rs:2207` |
| `danger_confuse_spell_weak_level` | 20 | level | 1–51 | `borg_danger.rs:2211` |
| `danger_confuse_spell_weak_hp_divisor` | 2 | divisor | 1–1000 | `borg_danger.rs:2211` |
| `danger_confuse_spell_distance_offset` | 2 | count | 0–1000 | `borg_danger.rs:2214` |
| `danger_stuck_spell_divisor` | 5 | divisor | 1–1000 | `borg_danger.rs:2401` |
| `danger_breeder_spell_max_level` | 20 | level | 1–51 | `borg_danger.rs:2405` |
| `danger_breeder_spell_extra_tenths` | 12 | tenths | 0–30 | `borg_danger.rs:2406` |
| `danger_friends_spell_max_level` | 20 | level | 1–51 | `borg_danger.rs:2410` |
| `danger_friends_spell_extra_tenths` | 12 | tenths | 0–30 | `borg_danger.rs:2411` |
| `danger_sleeping_spell_alertness` | 5 | sleep_rating | 0–1000 | `borg_danger.rs:2416` |
| `danger_sleeping_spell_min_level` | 25 | level | 1–51 | `borg_danger.rs:2418` |
| `danger_sleeping_spell_divisor` | 2 | divisor | 1–1000 | `borg_danger.rs:2419` |
| `danger_sleep2_spell_linear_level` | 15 | level | 1–51 | `borg_danger.rs:2430` |
| `danger_sleep2_spell_level_subtract` | 10 | levels | 0–1000 | `borg_danger.rs:2430` |
| `danger_sleep2_spell_level_divisor` | 4 | divisor | 1–1000 | `borg_danger.rs:2430` |
| `danger_sleep2_spell_level_multiplier` | 3 | multiplier | 0–50 | `borg_danger.rs:2430` |
| `danger_sleep2_spell_level_add` | 10 | levels | 0–1000 | `borg_danger.rs:2430` |
| `danger_sleep2_spell_divisor` | 3 | divisor | 1–1000 | `borg_danger.rs:2437` |
| `danger_sleep_spell_distance_offset` | 2 | count | 0–1000 | `borg_danger.rs:2448` |
| `danger_confused_spell_divisor` | 2 | divisor | 1–1000 | `borg_danger.rs:2452` |
| `danger_stunned_spell_numerator` | 10 | coefficient | 0–1000 | `borg_danger.rs:2456` |
| `danger_stunned_spell_divisor` | 13 | divisor | 1–1000 | `borg_danger.rs:2456` |
| `danger_confuse_spell_divisor` | 6 | divisor | 1–1000 | `borg_danger.rs:2459` |
| `danger_frequency_low_percent` | 11 | percent | 0–100 | `borg_danger.rs:2098` |
| `danger_frequency_low_tenths` | 4 | tenths | 0–30 | `borg_danger.rs:2099` |
| `danger_frequency_mid_percent` | 26 | percent | 0–100 | `borg_danger.rs:2100` |
| `danger_frequency_mid_tenths` | 6 | tenths | 0–30 | `borg_danger.rs:2101` |
| `danger_frequency_high_percent` | 51 | percent | 0–100 | `borg_danger.rs:2102` |
| `danger_frequency_high_tenths` | 8 | tenths | 0–30 | `borg_danger.rs:2103` |
| `danger_maximum` | 2000 | danger | 0–5000 | `borg_danger.rs:2487` |
| `danger_regional_fear_max_depth` | 80 | depth | 0–127 | `borg_danger.rs:2728` |
| `danger_morgoth_regional_fear_cap` | 300 | danger | 0–5000 | `borg_danger.rs:2712` |
| `danger_monster_fear_bounce_limit` | 200 | count | 0–1000 | `borg_danger.rs:2719` |
| `danger_rsf_s_kin_protected_power_multiplier` | 1 | multiplier | 0–50 | `borg_danger.rs:1685` |
| `danger_rsf_s_hi_demon_protected_power_multiplier` | 1 | multiplier | 0–50 | `borg_danger.rs:1703` |
| `danger_rsf_s_hydra_protected_power_multiplier` | 1 | multiplier | 0–50 | `borg_danger.rs:1759` |
| `danger_rsf_s_ainu_protected_power_multiplier` | 1 | multiplier | 0–50 | `borg_danger.rs:1777` |
| `danger_rsf_s_demon_protected_power_multiplier` | 1 | multiplier | 0–50 | `borg_danger.rs:1795` |
| `danger_rsf_s_hi_undead_protected_power_multiplier` | 1 | multiplier | 0–50 | `borg_danger.rs:1813` |
| `danger_rsf_s_unique_protected_power_multiplier` | 1 | multiplier | 0–50 | `borg_danger.rs:1849` |
| `escape_antisummon_reset_turns` | 50 | turns | 0–100000 | `borg_escape.rs:89` |
| `escape_recall_fail` | 60 | percent | 0–100 | `borg_escape.rs:116` |
| `escape_recall_depth_window` | 5 | depth | 0–127 | `borg_escape.rs:112` |
| `escape_recall_reset_min_depth` | 80 | depth | 0–127 | `borg_escape.rs:116` |
| `escape_recall_reset_unique_count` | 5 | count | 0–1000 | `borg_escape.rs:128` |
| `escape_surround_distance` | 3 | grids | 1–100 | `borg_escape.rs:198` |
| `escape_surround_single_exit_count` | 1 | count | 1–8 | `borg_escape.rs:266` |
| `escape_surround_single_monster_count` | 1 | count | 1–8 | `borg_escape.rs:266` |
| `escape_town_stair_value` | 1000 | freedom_score | 0–5000 | `borg_escape.rs:333` |
| `escape_town_stair_close_distance` | 4 | grids | 1–100 | `borg_escape.rs:336` |
| `escape_town_stair_close_value` | 2000 | freedom_score | 0–5000 | `borg_escape.rs:337` |
| `escape_town_stair_distance_penalty` | 500 | freedom_score | 0–5000 | `borg_escape.rs:337` |
| `escape_dungeon_stair_value` | 1000 | freedom_score | 0–5000 | `borg_escape.rs:355` |
| `escape_dungeon_stair_close_distance` | 4 | grids | 1–100 | `borg_escape.rs:334` |
| `escape_dungeon_stair_close_value` | 2000 | freedom_score | 0–5000 | `borg_escape.rs:335` |
| `escape_dungeon_stair_distance_penalty` | 500 | freedom_score | 0–5000 | `borg_escape.rs:335` |
| `escape_landing_samples` | 100 | count | 1–1000 | `borg_escape.rs:379` |
| `escape_landing_trials` | 100 | count | 1–1000 | `borg_escape.rs:393` |
| `escape_unknown_landing_max_hp` | 30 | hp | 0–10000 | `borg_escape.rs:419` |
| `escape_unknown_teleport_level_turns` | 2000 | turns | 0–100000 | `borg_escape.rs:1681` |
| `escape_shadow_shift_min_hp` | 12 | hp | 0–10000 | `borg_escape.rs:1939` |
| `escape_dimension_door_range` | 50 | grids | 1–100 | `borg_escape.rs:1948` |
| `escape_dimension_door_horizon` | 2 | turns | 1–10 | `borg_escape.rs:1949` |
| `escape_near_unique_max_count` | 8 | count | 1–9 | `borg_escape.rs:2039` |
| `escape_normal_fail` | 25 | percent | 0–100 | `borg_escape.rs:2066` |
| `escape_healthy_hp_percent` | 70 | percent | 0–100 | `borg_escape.rs:2069` |
| `escape_healthy_fail` | 10 | percent | 0–100 | `borg_escape.rs:2070` |
| `escape_stunned_fail` | 35 | percent | 0–100 | `borg_escape.rs:2075` |
| `escape_morgoth_hold_hp_tenths` | 5 | tenths | 0–100 | `borg_escape.rs:2096` |
| `escape_morgoth_hold_glyph_count` | 3 | count | 0–1000 | `borg_escape.rs:2078` |
| `escape_risky_danger_extra_tenths` | 3 | tenths | 0–100 | `borg_escape.rs:2071` |
| `escape_emergency_danger_tenths` | 45 | tenths | 0–100 | `borg_escape.rs:2112` |
| `escape_morgoth_danger_tenths` | 40 | tenths | 0–100 | `borg_escape.rs:2113` |
| `escape_morgoth_max_hp` | 600 | hp | 0–10000 | `borg_escape.rs:2116` |
| `escape_sauron_danger_tenths` | 30 | tenths | 0–100 | `borg_escape.rs:2117` |
| `escape_sauron_max_hp` | 600 | hp | 0–10000 | `borg_escape.rs:2131` |
| `escape_deep_unique_danger_tenths` | 25 | tenths | 0–100 | `borg_escape.rs:2132` |
| `escape_deep_unique_depth` | 95 | depth | 0–127 | `borg_escape.rs:2134` |
| `escape_deep_unique_max_hp` | 550 | hp | 0–10000 | `borg_escape.rs:2135` |
| `escape_unique_danger_tenths` | 17 | tenths | 0–100 | `borg_escape.rs:2153` |
| `escape_ordinary_danger_tenths` | 15 | tenths | 0–100 | `borg_escape.rs:2154` |
| `escape_emergency_fail` | 15 | percent | 0–100 | `borg_escape.rs:2156` |
| `escape_initial_fail_discount` | 10 | percent | 0–100 | `borg_escape.rs:2160` |
| `escape_emergency_fail_extra` | 9 | percent | 0–100 | `borg_escape.rs:2076` |
| `escape_emergency_phase_tolerance` | 75 | count | 0–1000 | `borg_escape.rs:2102` |
| `escape_emergency_phase_horizon` | 2 | turns | 1–10 | `borg_escape.rs:2102` |
| `escape_last_ditch_max_level` | 10 | level | 1–51 | `borg_escape.rs:2137` |
| `escape_last_ditch_hp_divisor` | 10 | divisor | 1–1000 | `borg_escape.rs:2138` |
| `escape_last_ditch_dimension_fail` | 90 | percent | 0–100 | `borg_escape.rs:2140` |
| `escape_critical_phase_hp_divisor` | 10 | divisor | 1–1000 | `borg_escape.rs:2170` |
| `escape_last_ditch_phase_max_level` | 10 | level | 1–51 | `borg_escape.rs:2179` |
| `escape_last_ditch_phase_hp_divisor` | 10 | divisor | 1–1000 | `borg_escape.rs:2180` |
| `escape_last_ditch_phase_fail` | 15 | percent | 0–100 | `borg_escape.rs:2208` |
| `escape_endgame_stay_danger_tenths` | 25 | tenths | 0–100 | `borg_escape.rs:2242` |
| `escape_endgame_stay_unique_count` | 3 | count | 1–9 | `borg_escape.rs:2244` |
| `escape_endgame_stay_min_depth` | 97 | depth | 0–127 | `borg_escape.rs:2245` |
| `escape_mage_danger_tenths` | 3 | tenths | 0–100 | `borg_escape.rs:2271` |
| `escape_mage_max_sp` | 20 | sp | 0–10000 | `borg_escape.rs:2273` |
| `escape_mage_min_level` | 45 | level | 1–51 | `borg_escape.rs:2274` |
| `escape_teleport_unique_danger_tenths` | 13 | tenths | 0–100 | `borg_escape.rs:2275` |
| `escape_teleport_ordinary_danger_tenths` | 11 | tenths | 0–100 | `borg_escape.rs:2276` |
| `escape_teleport_phase_tolerance` | 50 | count | 0–1000 | `borg_escape.rs:2083` |
| `escape_teleport_phase_horizon` | 2 | turns | 1–10 | `borg_escape.rs:2083` |
| `escape_phase_antisummon_delay` | 50 | turns | 0–100000 | `borg_escape.rs:2084` |
| `escape_phase_unique_danger_tenths` | 13 | tenths | 0–100 | `borg_escape.rs:2101` |
| `escape_phase_unique_min_count` | 2 | count | 1–9 | `borg_escape.rs:2101` |
| `escape_phase_ordinary_danger_tenths` | 10 | tenths | 0–100 | `borg_escape.rs:2102` |
| `escape_afraid_warrior_danger_tenths` | 10 | tenths | 0–100 | `borg_escape.rs:2103` |
| `escape_phase_tolerance` | 25 | count | 0–1000 | `borg_escape.rs:2159` |
| `escape_phase_horizon` | 2 | turns | 1–10 | `borg_escape.rs:2159` |
| `escape_fallback_phase_tolerance` | 75 | count | 0–1000 | `borg_escape.rs:2249` |
| `escape_fallback_phase_horizon` | 2 | turns | 1–10 | `borg_escape.rs:2249` |
| `escape_failed_teleport_flee_max_level` | 35 | level | 1–51 | `borg_escape.rs:2291` |
| `escape_failed_teleport_leave_max_level` | 35 | level | 1–51 | `borg_escape.rs:2335` |
| `escape_compromised_danger_tenths` | 8 | tenths | 0–100 | `borg_escape.rs:2347` |
| `escape_compromised_max_level` | 35 | level | 1–51 | `borg_escape.rs:2348` |
| `escape_compromised_hp_divisor` | 3 | divisor | 1–1000 | `borg_escape.rs:2348` |
| `escape_compromised_unique_danger_tenths` | 9 | tenths | 0–100 | `borg_escape.rs:2365` |
| `escape_compromised_unique_max_level` | 35 | level | 1–51 | `borg_escape.rs:2367` |
| `escape_compromised_unique_hp_divisor` | 3 | divisor | 1–1000 | `borg_escape.rs:2367` |
| `escape_compromised_ordinary_danger_tenths` | 6 | tenths | 0–100 | `borg_escape.rs:2368` |
| `escape_compromised_ordinary_max_level` | 20 | level | 1–51 | `borg_escape.rs:2368` |
| `escape_compromised_general_danger_tenths` | 6 | tenths | 0–100 | `borg_escape.rs:2369` |
| `escape_compromised_general_max_level` | 35 | level | 1–51 | `borg_escape.rs:2369` |
| `escape_compromised_phase_tolerance` | 20 | count | 0–1000 | `borg_escape.rs:2373` |
| `escape_compromised_phase_horizon` | 2 | turns | 1–10 | `borg_escape.rs:2373` |
| `escape_failed_compromised_flee_max_level` | 25 | level | 1–51 | `borg_escape.rs:2445` |
| `escape_weak_caster_max_level` | 35 | level | 1–51 | `borg_escape.rs:2493` |
| `escape_weak_caster_phase_tolerance` | 65 | count | 0–1000 | `borg_escape.rs:2494` |
| `escape_weak_caster_phase_horizon` | 2 | turns | 1–10 | `borg_escape.rs:2494` |
| `escape_low_level_max_level` | 10 | level | 1–51 | `borg_escape.rs:2085` |
| `escape_low_level_danger_tenths` | 5 | tenths | 0–100 | `borg_escape.rs:2086` |
| `escape_low_level_unique_danger_tenths` | 7 | tenths | 0–100 | `borg_escape.rs:2086` |
| `escape_low_level_phase_tolerance` | 20 | count | 0–1000 | `borg_escape.rs:2090` |
| `escape_low_level_phase_horizon` | 2 | turns | 1–10 | `borg_escape.rs:2090` |
| `escape_low_caster_max_level` | 8 | level | 1–51 | `borg_escape.rs:2345` |
| `escape_low_caster_phase_tolerance` | 65 | count | 0–1000 | `borg_escape.rs:2346` |
| `escape_low_caster_phase_horizon` | 2 | turns | 1–10 | `borg_escape.rs:2346` |
| `escape_low_mana_danger_tenths` | 6 | tenths | 0–100 | `borg_escape.rs:2367` |
| `escape_low_mana_unique_danger_tenths` | 8 | tenths | 0–100 | `borg_escape.rs:2367` |
| `escape_low_mana_sp_divisor` | 10 | divisor | 1–1000 | `borg_escape.rs:2368` |
| `escape_low_mana_min_maxsp` | 100 | sp | 0–10000 | `borg_escape.rs:2368` |
| `escape_low_mana_phase_tolerance` | 20 | count | 0–1000 | `borg_escape.rs:2372` |
| `escape_low_mana_phase_horizon` | 2 | turns | 1–10 | `borg_escape.rs:2372` |
| `escape_scoot_tolerance` | 20 | count | 0–1000 | `borg_escape.rs:2412` |
| `escape_scoot_horizon` | 2 | turns | 1–10 | `borg_escape.rs:2412` |
| `escape_twitch_limit` | 50 | count | 0–1000 | `borg_escape.rs:2427` |
| `escape_twitch_phase_tolerance` | 20 | count | 0–1000 | `borg_escape.rs:2430` |
| `escape_twitch_phase_horizon` | 2 | turns | 1–10 | `borg_escape.rs:2430` |
| `danger_default_hit_power` | 0 | hit_power | 0–1000 | `borg_danger.rs:197` |
| `danger_rsf_lash_damage` | 100 | danger | 0–5000 | `borg_danger.rs:800` |
| `danger_rsf_spit_damage` | 100 | danger | 0–5000 | `borg_danger.rs:806` |
| `danger_pfe_melee_divisor` | 2 | divisor | 1–1000 | `borg_danger.rs:212` |


## P1.3: recovery (#221)

Recovery's source locations refer to **`30ab9d66`**, before extraction.
The controls cover its danger horizon and avoidance fraction; the injured
and critical-HP chance bonuses; each cheap/expensive cure's chance;
HP/SP gates; Unholy Reprieve's HP cutoff; rod-rest duration; and SP/depth,
food and danger gates for ordinary and munchkin rest.

Fractions retain their original multiply/divide order. Chance thresholds
stay in 0–100; SP tenths in 0–10; denominators/horizons and rod-rest counts
must be positive. The rod rest defaults to the same `R100<Enter>` keys.
The zero-danger requirement for cheap healing remains a categorical
no-danger guard. Status booleans, full-health/full-SP comparisons, rod
presence/charging state, goal and terrain enums, regional fear geometry,
RNG domain 100, tenths denominator 10, anti-bounce resets and the `R&`/`R*`
rest protocol remain representation or game/interface data. No rest order,
item preference, random roll or effect was changed.

| Name | Default | Unit | Range | Original location |
| --- | ---: | --- | --- | --- |
| `recover_danger_horizon` | 1 | turns | 1–10 | `borg_recover.rs:249` |
| `recover_danger_divisor` | 4 | divisor | 1–1000 | `borg_recover.rs:252` |
| `recover_hurt_hp_divisor` | 2 | divisor | 1–1000 | `borg_recover.rs:262` |
| `recover_hurt_chance_bonus` | 10 | percent | 0–100 | `borg_recover.rs:263` |
| `recover_critical_hp_divisor` | 4 | divisor | 1–1000 | `borg_recover.rs:267` |
| `recover_critical_chance_bonus` | 10 | percent | 0–100 | `borg_recover.rs:268` |
| `recover_cheap_stun_chance` | 75 | percent | 0–100 | `borg_recover.rs:242` |
| `recover_cheap_cut_chance` | 75 | percent | 0–100 | `borg_recover.rs:278` |
| `recover_cheap_poison_chance` | 75 | percent | 0–100 | `borg_recover.rs:291` |
| `recover_cheap_fear_chance` | 75 | percent | 0–100 | `borg_recover.rs:304` |
| `recover_cheap_hunger_chance` | 75 | percent | 0–100 | `borg_recover.rs:317` |
| `recover_cheap_image_chance` | 75 | percent | 0–100 | `borg_recover.rs:342` |
| `recover_cheap_heal_hp_divisor` | 2 | divisor | 1–1000 | `borg_recover.rs:349` |
| `recover_cheap_heal_chance` | 75 | percent | 0–100 | `borg_recover.rs:350` |
| `recover_cheap_heal_sp_divisor` | 4 | divisor | 1–1000 | `borg_recover.rs:352` |
| `recover_unholy_min_hp` | 90 | hp | 0–10000 | `borg_recover.rs:237` |
| `recover_costly_stun_chance` | 25 | percent | 0–100 | `borg_recover.rs:266` |
| `recover_costly_heavy_stun_chance` | 95 | percent | 0–100 | `borg_recover.rs:279` |
| `recover_costly_cut_chance` | 25 | percent | 0–100 | `borg_recover.rs:292` |
| `recover_critical_ccw_hp` | 10 | hp | 0–10000 | `borg_recover.rs:298` |
| `recover_costly_poison_chance` | 25 | percent | 0–100 | `borg_recover.rs:305` |
| `recover_costly_blind_chance` | 25 | percent | 0–100 | `borg_recover.rs:321` |
| `recover_costly_confusion_chance` | 25 | percent | 0–100 | `borg_recover.rs:336` |
| `recover_costly_fear_chance` | 25 | percent | 0–100 | `borg_recover.rs:350` |
| `recover_costly_hunger_chance` | 25 | percent | 0–100 | `borg_recover.rs:362` |
| `recover_costly_heal_hp_divisor` | 2 | divisor | 1–1000 | `borg_recover.rs:370` |
| `recover_costly_heal_chance` | 25 | percent | 0–100 | `borg_recover.rs:371` |
| `recover_rest_high_depth` | 85 | depth | 0–127 | `borg_recover.rs:1394` |
| `recover_rest_high_sp_tenths` | 7 | tenths | 0–10 | `borg_recover.rs:1395` |
| `recover_rest_sp_tenths` | 6 | tenths | 0–10 | `borg_recover.rs:1397` |
| `recover_mana_rest_max_level` | 40 | level | 1–51 | `borg_recover.rs:1426` |
| `recover_mana_rest_deep_depth` | 85 | depth | 0–127 | `borg_recover.rs:1424` |
| `recover_mana_rest_sp_tenths` | 8 | tenths | 0–10 | `borg_recover.rs:1425` |
| `recover_mana_rest_danger_divisor` | 10 | divisor | 1–1000 | `borg_recover.rs:463` |
| `recover_mana_rest_min_food` | 2 | count | 0–1000 | `borg_recover.rs:469` |
| `recover_munchkin_rest_min_food` | 2 | count | 0–1000 | `borg_recover.rs:492` |
| `recover_rod_rest_turns` | 100 | turns | 2–9999 | `borg_recover.rs:404` |

## Named decision trace (P1.4)

The vendored core writes `trace-core.jsonl` and death dossiers retain its
last 200 rows. See [CORE-TRACE.md](CORE-TRACE.md) for the schema, sampling
point and opt-out, and [P1.4-VALIDATION.md](validation/P1.4-VALIDATION.md) for default
parity and the recovery override's named divergence.

## Attack (P2.1, #240)

167 attack parameters bring the registry to 770 entries. Source lines below
refer to `borg_fight_attack.rs` at `5d9abb8f`. The existing policy and damage
model are retained; these are not corrections to that model. Reviewed the
combat manual (chapter 4) and Borg notes §§15.5/15.11 before extraction.

Retained data: class/attack/effect identifiers; keycodes/directions; array
sizes, loop/index increments and missing/invalid sentinels (-1, -2, -12,
-500, -999, -9999); zero/status guards; adjacency and projection geometry
(including bolt/beam/dispel radius sentinels, panel/fear-region sizes, angle
table bounds); percentage/decimal units and dice means; slay/brand and
resistance multipliers; copied spell/device/activation damage and range
formulas, including crush self-cost and special strike blow counts.
The item-destruction penalties, mana reserves/failure allowances, paranoia
chances and strategic scoring weights are configurable.

Engine authority: `src/player-attack.c` (melee/ranged damage and hit tests),
`src/project.c` (projection geometry), `lib/gamedata/class.txt`,
`object.txt`, `activation.txt` (spell/item effects). Copied estimates may
differ from these current mechanics; no claim of exact engine modelling is
made. In particular the legacy spell-damage dispatch remains frozen.
Bounds require positive divisors/horizons, restrict leap distance to the
spell's existing four-grid geometry, and keep the multiple-unique cutoff
below questor rank 10. Numeric bounds are exploratory input limits, not
recommended values.

| Name | Default | Unit | Source line |
| --- | ---: | --- | ---: |
| `attack_melee_min_hit_tenths` | 8 | tenths | 380 |
| `attack_melee_bonus_min_level` | 15 | level | 388 |
| `attack_melee_hit_bonus` | 10 | percent | 389 |
| `attack_mage_melee_min_sp` | 1 | mana | 394 |
| `attack_mage_hit_penalty` | 10 | percent | 396 |
| `attack_melee_overkill_multiplier` | 2 | multiplier | 408 |
| `attack_mage_melee_max_level` | 40 | level | 416 |
| `attack_mage_melee_damage_tenths` | 8 | tenths | 419 |
| `attack_melee_unique_bonus` | 5 | multiplier | 430 |
| `attack_melee_town_unique_numerator` | 2 | multiplier | 438 |
| `attack_melee_town_unique_divisor` | 3 | divisor | 438 |
| `attack_town_unique_min_level` | 5 | level | 441 |
| `attack_melee_breeder_numerator` | 3 | multiplier | 448 |
| `attack_melee_breeder_divisor` | 2 | divisor | 448 |
| `attack_melee_summoner_numerator` | 3 | multiplier | 455 |
| `attack_melee_summoner_divisor` | 2 | divisor | 455 |
| `attack_melee_questor_bonus` | 5 | multiplier | 463 |
| `attack_melee_sleep_danger_horizon` | 1 | turns | 478 |
| `attack_melee_sleep_danger_multiplier` | 2 | multiplier | 480 |
| `attack_melee_danger_horizon` | 2 | turns | 491 |
| `attack_melee_partial_min_level` | 15 | level | 494 |
| `attack_melee_partial_danger_divisor` | 10 | divisor | 495 |
| `attack_status_low_level_cutoff` | 13 | level | 660 |
| `attack_status_low_level_limit` | 10 | level | 660 |
| `attack_status_level_offset` | 10 | level | 660 |
| `attack_status_level_divisor` | 4 | divisor | 660 |
| `attack_status_level_numerator` | 3 | multiplier | 660 |
| `attack_status_level_base` | 10 | level | 660 |
| `attack_status_danger_horizon` | 1 | turns | 691 |
| `attack_fear_bonus_max_level` | 10 | level | 694 |
| `attack_fear_danger_bonus` | 20 | danger | 695 |
| `attack_arrow_point_blank_divisor` | 5 | divisor | 766 |
| `attack_arrow_min_hit_tenths` | 8 | tenths | 769 |
| `attack_mana_unique_min_potions` | 3 | count | 777 |
| `attack_mana_unique_multiplier` | 2 | multiplier | 779 |
| `attack_nether_point_blank_divisor` | 5 | divisor | 887 |
| `attack_teleport_unique_injury` | 60 | percent | 995 |
| `attack_teleport_unique_danger_tenths` | 13 | tenths | 1001 |
| `attack_teleport_unique_max_depth` | 98 | depth | 1001 |
| `attack_teleport_unique_min_count` | 2 | count | 1004 |
| `attack_teleport_unique_max_count` | 8 | count | 1004 |
| `attack_teleport_mage_unique_distance` | 2 | grids | 1007 |
| `attack_teleport_vault_min_walls` | 2 | count | 1032 |
| `attack_teleport_glyph_value` | 300 | score | 1062 |
| `attack_teleport_morgoth_value` | 100 | score | 1070 |
| `attack_teleport_low_sp` | 35 | mana | 1076 |
| `attack_teleport_low_sp_value` | 150 | score | 1079 |
| `attack_turn_danger_horizon` | 1 | turns | 1090 |
| `attack_status_slow_speed_margin` | 5 | speed | 1098 |
| `attack_fear_danger_horizon` | 2 | turns | 1160 |
| `attack_fear_danger_multiplier` | 2 | multiplier | 1162 |
| `attack_crush_monster_level_margin` | 5 | level | 1175 |
| `attack_sleep_danger_horizon` | 1 | turns | 1198 |
| `attack_missile_danger_horizon` | 1 | turns | 1236 |
| `attack_missile_danger_tenths` | 2 | tenths | 1236 |
| `attack_missile_level_margin` | 5 | level | 1238 |
| `attack_missile_weak_max_level` | 20 | level | 1244 |
| `attack_ranged_overkill_multiplier` | 2 | multiplier | 1258 |
| `attack_ranged_unique_multiplier` | 3 | multiplier | 1265 |
| `attack_ranged_town_unique_numerator` | 2 | multiplier | 1273 |
| `attack_ranged_town_unique_divisor` | 3 | divisor | 1273 |
| `attack_ranged_breeder_numerator` | 3 | multiplier | 1283 |
| `attack_ranged_breeder_divisor` | 2 | divisor | 1283 |
| `attack_ranged_summoner_numerator` | 3 | multiplier | 1290 |
| `attack_ranged_summoner_divisor` | 2 | divisor | 1290 |
| `attack_ranged_questor_bonus` | 9 | multiplier | 1298 |
| `attack_bolt_max_target_age` | 2 | turns | 1347 |
| `attack_bolt_unknown_min_walls` | 2 | count | 1388 |
| `attack_bolt_unknown_min_grids` | 1 | count | 1388 |
| `attack_bolt_sleep_danger_horizon` | 1 | turns | 1415 |
| `attack_bolt_sleep_danger_divisor` | 2 | divisor | 1418 |
| `attack_bolt_danger_horizon` | 1 | turns | 1428 |
| `attack_bolt_kill_multiplier` | 2 | multiplier | 1432 |
| `attack_destroy_unknown_boots_value` | 20 | score | 1450 |
| `attack_destroy_unknown_ring_value` | 20 | score | 1456 |
| `attack_destroy_speed_ring_value` | 2000 | score | 1459 |
| `attack_destroy_valuable_potion_value` | 2000 | score | 1482 |
| `attack_destroy_unknown_potion_value` | 20 | score | 1485 |
| `attack_unmapped_fear_divisor` | 20 | divisor | 1531 |
| `attack_ego_ammo_multiplier` | 99 | multiplier | 2193 |
| `attack_throw_max_target_age` | 10 | turns | 2307 |
| `attack_throw_fast_monster_margin` | 5 | speed | 2317 |
| `attack_throw_min_item_value` | 100 | gold | 2408 |
| `attack_throw_low_damage` | 5 | damage | 2408 |
| `attack_reserve_mage_sp` | 6 | mana | 2503 |
| `attack_reserve_ranger_sp` | 22 | mana | 2504 |
| `attack_reserve_rogue_sp` | 20 | mana | 2505 |
| `attack_reserve_priest_sp` | 8 | mana | 2506 |
| `attack_reserve_paladin_sp` | 20 | mana | 2507 |
| `attack_reserve_necromancer_sp` | 10 | mana | 2508 |
| `attack_spell_paranoia_max_level` | 2 | level | 2534 |
| `attack_spell_paranoia_chance` | 1 | percent | 2535 |
| `attack_spell_unique_fail` | 40 | percent | 2546 |
| `attack_spell_fail` | 25 | percent | 2546 |
| `attack_primary_teleport_fail` | 15 | percent | 2562 |
| `attack_primary_max_level` | 30 | level | 2562 |
| `attack_spell_low_max_sp` | 50 | mana | 2575 |
| `attack_spell_reserve_divisor` | 2 | divisor | 2580 |
| `attack_spell_reserve_penalty` | 3 | multiplier | 2581 |
| `attack_spell_deep_reserve_divisor` | 3 | divisor | 2585 |
| `attack_spell_deep_reserve_penalty` | 5 | multiplier | 2586 |
| `attack_escape_reserve_min_max_sp` | 30 | mana | 2592 |
| `attack_escape_reserve_penalty` | 750 | multiplier | 2593 |
| `attack_reserve_spell_max_level` | 15 | level | 2631 |
| `attack_reserve_spell_fail` | 25 | percent | 2646 |
| `attack_reserve_spell_danger_horizon` | 1 | turns | 2651 |
| `attack_reserve_spell_danger_multiplier` | 2 | multiplier | 2651 |
| `attack_reserve_spell_near_distance` | 7 | grids | 2679 |
| `attack_reserve_spell_damage_margin` | 4 | damage | 2686 |
| `attack_dispel_paranoia_chance` | 2 | percent | 2757 |
| `attack_dispel_fail` | 25 | percent | 2762 |
| `attack_dispel_reserve_divisor` | 2 | divisor | 2775 |
| `attack_dispel_reserve_penalty` | 3 | multiplier | 2776 |
| `attack_dispel_deep_reserve_divisor` | 3 | divisor | 2780 |
| `attack_dispel_deep_reserve_penalty` | 5 | multiplier | 2781 |
| `attack_dispel_escape_min_max_sp` | 30 | mana | 2786 |
| `attack_dispel_escape_penalty` | 750 | multiplier | 2787 |
| `attack_wand_paranoia_chance` | 2 | percent | 2818 |
| `attack_wand_charge_penalty` | 50 | score | 2831 |
| `attack_dragons_breath_wand` | 0 | flag | 0–1 | `borg_fight_attack.rs:4658` |
| `attack_dispel_undead_scroll` | 0 | flag | 0–1 | `borg_fight_attack.rs:4681` |
| `attack_rod_paranoia_chance` | 2 | percent | 2854 |
| `attack_rod_max_failure` | 500 | permille | 2859 |
| `attack_unknown_device_paranoia_chance` | 2 | percent | 2911 |
| `attack_unknown_wand_max_failure` | 500 | permille | 2929 |
| `attack_unknown_wand_penalty_min_level` | 5 | level | 2937 |
| `attack_unknown_wand_penalty` | 5 | score | 2938 |
| `attack_unknown_wand_danger_horizon` | 1 | turns | 2949 |
| `attack_unknown_wand_danger_tenths` | 7 | tenths | 2949 |
| `attack_unknown_wand_emergency_value` | 999 | score | 2951 |
| `attack_activation_paranoia_chance` | 2 | percent | 3088 |
| `attack_ring_paranoia_chance` | 2 | percent | 3132 |
| `attack_dragon_paranoia_chance` | 2 | percent | 3171 |
| `attack_leap_min_target_score` | 10 | score | 3284 |
| `attack_leap_max_distance` | 4 | grids | 3296 |
| `attack_vampire_max_distance` | 20 | grids | 3513 |
| `attack_vampire_sleep_danger_horizon` | 1 | turns | 3577 |
| `attack_vampire_sleep_danger_multiplier` | 2 | multiplier | 3579 |
| `attack_vampire_danger_horizon` | 2 | turns | 3585 |
| `attack_vampire_partial_min_level` | 15 | level | 3588 |
| `attack_vampire_partial_danger_divisor` | 10 | divisor | 3589 |
| `attack_flag_danger_horizon` | 4 | turns | 3618 |
| `attack_crush_hp_margin` | 10 | hp | 3636 |
| `attack_crush_hp_level_multiplier` | 4 | multiplier | 3636 |
| `attack_crush_post_danger_multiplier` | 2 | multiplier | 3648 |
| `attack_crush_min_post_hp` | 50 | hp | 3648 |
| `attack_crush_reserve_divisor` | 2 | divisor | 3658 |
| `attack_crush_reserve_penalty` | 10 | multiplier | 3659 |
| `attack_trance_reserve_divisor` | 2 | divisor | 3704 |
| `attack_trance_reserve_penalty` | 10 | multiplier | 3705 |
| `attack_holy_word_min_loss` | 300 | hp | 3917 |
| `attack_curse_min_hp` | 120 | hp | 4030 |
| `attack_holy_staff_hp_divisor` | 2 | divisor | 4164 |
| `attack_holy_staff_hurt_value` | 500 | score | 4164 |
| `attack_holy_staff_value` | 120 | score | 4164 |
| `attack_holy_activation_hp_divisor` | 2 | divisor | 4283 |
| `attack_holy_activation_hurt_value` | 500 | score | 4283 |
| `attack_holy_activation_value` | 120 | score | 4283 |
| `attack_max_target_age` | 2 | turns | 4376 |
| `attack_town_mage_max_level` | 10 | level | 4457 |
| `attack_fast_monster_distance` | 2 | grids | 4466 |
| `attack_scary_breeder_max_depth` | 5 | depth | 4476 |
| `attack_scary_max_level_time` | 2000 | turns | 4478 |
| `attack_scary_max_town_time` | 3000 | turns | 4478 |
| `attack_scary_depth_multiplier` | 4 | multiplier | 4487 |
| `attack_scary_min_level` | 10 | level | 4487 |

## Defence (P2.2) (#241)

218 named parameters. Source locations and validated input ranges
are also recorded in `params-core.json` for each run. Defaults retain the
existing policy; no tuning recommendation is implied.

| Name | Default | Unit | Source line |
| --- | ---: | --- | ---: |
| `defend_bless_fail` | 25 | percent | 291 |
| `defend_bless_max_target_age` | 5 | turns | 332 |
| `defend_bless_no_rest_duration` | 11000 | duration | 357 |
| `defend_speed_fail_base` | 25 | percent | 393 |
| `defend_speed_fail_mid_adjustment` | 10 | percent | 393 |
| `defend_speed_fail_low_adjustment` | 10 | percent | 393 |
| `defend_grim_purpose_fail_base` | 25 | percent | 535 |
| `defend_grim_purpose_fail_mid_adjustment` | 10 | percent | 535 |
| `defend_grim_purpose_fail_low_adjustment` | 10 | percent | 535 |
| `defend_grim_purpose_improvement_divisor` | 7 | divisor | 554 |
| `defend_grim_purpose_score_bonus` | 2 | score | 557 |
| `defend_grim_purpose_no_rest_duration` | 13000 | duration | 565 |
| `defend_resist_fecap_improvement_divisor` | 7 | divisor | 630 |
| `defend_resist_fecap_score_bonus` | 2 | score | 633 |
| `defend_resist_fecap_no_rest_duration` | 21000 | duration | 643 |
| `defend_resist_f_fail_base` | 25 | percent | 668 |
| `defend_resist_f_fail_mid_adjustment` | 10 | percent | 668 |
| `defend_resist_f_fail_low_adjustment` | 10 | percent | 668 |
| `defend_resist_f_improvement_divisor` | 7 | divisor | 698 |
| `defend_resist_f_no_rest_duration` | 21000 | duration | 721 |
| `defend_resist_c_fail_base` | 25 | percent | 744 |
| `defend_resist_c_fail_mid_adjustment` | 10 | percent | 744 |
| `defend_resist_c_fail_low_adjustment` | 10 | percent | 744 |
| `defend_resist_c_improvement_divisor` | 7 | divisor | 775 |
| `defend_resist_c_no_rest_duration` | 21000 | duration | 798 |
| `defend_resist_a_fail_base` | 25 | percent | 821 |
| `defend_resist_a_fail_mid_adjustment` | 10 | percent | 821 |
| `defend_resist_a_fail_low_adjustment` | 10 | percent | 821 |
| `defend_resist_a_improvement_divisor` | 7 | divisor | 844 |
| `defend_resist_a_no_rest_duration` | 21000 | duration | 871 |
| `defend_resist_e_fail_base` | 25 | percent | 893 |
| `defend_resist_e_fail_mid_adjustment` | 10 | percent | 893 |
| `defend_resist_e_fail_low_adjustment` | 10 | percent | 893 |
| `defend_resist_e_improvement_divisor` | 7 | divisor | 917 |
| `defend_resist_e_no_rest_duration` | 21000 | duration | 945 |
| `defend_resist_p_fail_base` | 25 | percent | 967 |
| `defend_resist_p_fail_mid_adjustment` | 10 | percent | 967 |
| `defend_resist_p_fail_low_adjustment` | 10 | percent | 967 |
| `defend_resist_p_improvement_divisor` | 7 | divisor | 990 |
| `defend_resist_p_no_rest_duration` | 21000 | duration | 1006 |
| `defend_prot_evil_fail_base` | 25 | percent | 1032 |
| `defend_prot_evil_fail_mid_adjustment` | 5 | percent | 1032 |
| `defend_prot_evil_fail_low_adjustment` | 10 | percent | 1032 |
| `defend_prot_evil_improvement_divisor` | 7 | divisor | 1069 |
| `defend_shield_improvement_divisor` | 7 | divisor | 1126 |
| `defend_shield_no_rest_duration` | 2000 | duration | 1139 |
| `defend_tele_away_fail` | 50 | percent | 1152 |
| `defend_tele_away_max_target_age` | 2 | turns | 1235 |
| `defend_hero_fail` | 15 | percent | 1336 |
| `defend_hero_no_rest_duration` | 10000 | duration | 1374 |
| `defend_regen_fail` | 15 | percent | 1384 |
| `defend_regen_no_rest_duration` | 10000 | duration | 1416 |
| `defend_berserk_fail` | 15 | percent | 1427 |
| `defend_near_evil_max_target_age` | 2 | turns | 1488 |
| `defend_smite_evil_fail` | 15 | percent | 1516 |
| `defend_glyph_fail_base` | 25 | percent | 1587 |
| `defend_glyph_fail_mid_adjustment` | 5 | percent | 1587 |
| `defend_glyph_fail_low_adjustment` | 20 | percent | 1587 |
| `defend_glyph_improvement_divisor` | 7 | divisor | 1622 |
| `defend_create_door_fail_base` | 30 | percent | 1672 |
| `defend_create_door_fail_mid_adjustment` | 5 | percent | 1672 |
| `defend_create_door_fail_low_adjustment` | 20 | percent | 1672 |
| `defend_create_door_improvement_divisor` | 7 | divisor | 1725 |
| `defend_genocide_fail_base` | 25 | percent | 1901 |
| `defend_genocide_fail_mid_adjustment` | 10 | percent | 1901 |
| `defend_genocide_fail_low_adjustment` | 10 | percent | 1901 |
| `defend_earthquake_improvement_divisor` | 5 | divisor | 2359 |
| `defend_banishment_fail` | 15 | percent | 2557 |
| `defend_inviso_fail` | 25 | percent | 2723 |
| `defend_inviso_no_rest_duration` | 18000 | duration | 2789 |
| `defend_inviso_potion_no_rest_duration` | 16000 | duration | 2795 |
| `defend_tele_away_morgoth_fail` | 40 | percent | 3097 |
| `defend_tele_away_morgoth_max_target_age` | 2 | turns | 3151 |
| `defend_banishment_morgoth_fail` | 50 | percent | 3247 |
| `defend_banishment_morgoth_max_target_age` | 2 | turns | 3291 |
| `defend_light_morgoth_fail` | 50 | percent | 3368 |
| `defend_light_morgoth_max_target_age` | 2 | turns | 3418 |
| `defend_scaled_fail_high_adjustment` | 19 | percent | 170 |
| `defend_scaled_fail_mid_numerator` | 2 | multiplier | 171 |
| `defend_scaled_fail_mid_divisor` | 3 | divisor | 171 |
| `defend_scaled_fail_low_divisor` | 3 | divisor | 173 |
| `defend_limit_unique_numerator` | 2 | multiplier | 183 |
| `defend_limit_unique_divisor` | 3 | divisor | 183 |
| `defend_limit_divisor` | 2 | divisor | 185 |
| `defend_some_danger_divisor` | 10 | divisor | 199 |
| `defend_some_danger_unique_tenths` | 7 | tenths | 199 |
| `defend_some_danger_tenths` | 5 | tenths | 199 |
| `defend_danger_horizon` | 1 | turns | 222 |
| `defend_bless_near_distance` | 3 | grids | 337 |
| `defend_bless_danger_divisor` | 12 | divisor | 347 |
| `defend_bless_max_level` | 15 | level | 347 |
| `defend_bless_max_danger_divisor` | 2 | divisor | 347 |
| `defend_speed_morgoth_tenths` | 3 | tenths | 443 |
| `defend_speed_breeder_tenths` | 7 | tenths | 448 |
| `defend_speed_questor_tenths` | 7 | tenths | 452 |
| `defend_speed_sauron_tenths` | 6 | tenths | 456 |
| `defend_speed_unique_tenths` | 6 | tenths | 468 |
| `defend_speed_morgoth_fight_tenths` | 5 | tenths | 473 |
| `defend_speed_no_unique_min_depth` | 97 | depth | 477 |
| `defend_speed_good_unique_numerator` | 2 | multiplier | 485 |
| `defend_speed_good_unique_divisor` | 3 | divisor | 485 |
| `defend_speed_good_divisor` | 2 | divisor | 485 |
| `defend_speed_good_min_danger_divisor` | 5 | divisor | 485 |
| `defend_speed_unique_numerator` | 2 | multiplier | 486 |
| `defend_speed_unique_divisor` | 3 | divisor | 486 |
| `defend_speed_divisor` | 3 | divisor | 486 |
| `defend_speed_min_danger_divisor` | 7 | divisor | 486 |
| `defend_speed_no_rest_per_level` | 1000 | turns | 496 |
| `defend_prayer_unique_tenths` | 8 | tenths | 619 |
| `defend_prayer_bonus_min_level` | 45 | level | 624 |
| `defend_prayer_level_tenths` | 8 | tenths | 625 |
| `defend_resist_fire_unique_tenths` | 8 | tenths | 693 |
| `defend_resist_cold_unique_tenths` | 8 | tenths | 770 |
| `defend_resist_all_no_rest_per_level` | 1000 | turns | 1085 |
| `defend_protection_evil_unique_tenths` | 7 | tenths | 1121 |
| `defend_shield_saving_danger_tenths` | 7 | tenths | 1163 |
| `defend_shield_saving_min_sp` | 30 | mana | 1163 |
| `defend_shield_low_danger_tenths` | 5 | tenths | 1166 |
| `defend_shield_min_danger_tenths` | 4 | tenths | 1171 |
| `defend_shield_high_danger_multiplier` | 3 | multiplier | 1176 |
| `defend_shield_high_fail_adjustment` | 10 | percent | 1177 |
| `defend_shield_mid_danger_multiplier` | 2 | multiplier | 1178 |
| `defend_shield_mid_fail_adjustment` | 5 | percent | 1180 |
| `defend_shield_low_danger_numerator` | 5 | multiplier | 1181 |
| `defend_shield_low_danger_divisor` | 2 | divisor | 1181 |
| `defend_shield_low_fail_adjustment` | 5 | percent | 1183 |
| `defend_shield_remnant_danger_divisor` | 2 | divisor | 1291 |
| `defend_berserk_min_max_hp` | 100 | hp | 1397 |
| `defend_hero_value` | 5 | score | 1453 |
| `defend_regeneration_near_distance` | 3 | grids | 1501 |
| `defend_regeneration_value` | 5 | score | 1542 |
| `defend_create_doors_max_bad_grids` | 6 | count | 1713 |
| `defend_mass_banish_fail` | 40 | percent | 1760 |
| `defend_mass_banish_min_danger_tenths` | 12 | tenths | 1769 |
| `defend_mass_banish_distance` | 20 | grids | 1789 |
| `defend_mass_banish_self_harm_tenths` | 12 | tenths | 1815 |
| `defend_mass_banish_morgoth_min_count` | 8 | count | 1823 |
| `defend_mass_banish_morgoth_tenths` | 6 | tenths | 1824 |
| `defend_banish_min_hp` | 75 | hp | 1933 |
| `defend_banish_threat_min_hp` | 375 | hp | 2045 |
| `defend_banish_threat_hp_multiplier` | 3 | multiplier | 2050 |
| `defend_banish_threat_self_harm_tenths` | 12 | tenths | 2056 |
| `defend_banish_threat_min_count` | 75 | count | 2062 |
| `defend_banish_threat_danger_divisor` | 5 | divisor | 2067 |
| `defend_banish_danger_self_harm_tenths` | 12 | tenths | 2094 |
| `defend_banish_min_danger_tenths` | 7 | tenths | 2102 |
| `defend_banish_deep_depth` | 75 | depth | 2102 |
| `defend_banish_deep_danger_tenths` | 6 | tenths | 2102 |
| `defend_banish_remnant_divisor` | 2 | divisor | 2107 |
| `defend_banish_nasties_min_hp_tenths` | 7 | tenths | 2210 |
| `defend_banish_nasties_min_hp` | 250 | hp | 2210 |
| `defend_banish_nasties_min_depth` | 25 | depth | 2215 |
| `defend_banish_nasties_danger_divisor` | 4 | divisor | 2225 |
| `defend_banish_nasties_fail` | 35 | percent | 2229 |
| `defend_banish_nasties_value` | 10 | score | 2250 |
| `defend_quake_fail` | 35 | percent | 2323 |
| `defend_quake_min_danger_tenths` | 6 | tenths | 2332 |
| `defend_quake_min_monster_distance` | 2 | grids | 2343 |
| `defend_quake_high_threat_count` | 4 | count | 2352 |
| `defend_quake_high_danger_tenths` | 7 | tenths | 2352 |
| `defend_quake_high_reduction_divisor` | 3 | divisor | 2353 |
| `defend_quake_mid_threat_count` | 3 | count | 2355 |
| `defend_quake_mid_danger_tenths` | 7 | tenths | 2355 |
| `defend_quake_mid_reduction_tenths` | 6 | tenths | 2356 |
| `defend_destruction_value` | 500 | score | 2393 |
| `defend_destruction_min_danger_tenths` | 8 | tenths | 2406 |
| `defend_destruction_low_hp_min_depth` | 90 | depth | 2406 |
| `defend_destruction_deep_low_hp` | 300 | hp | 2406 |
| `defend_destruction_unique_max_count` | 4 | count | 2427 |
| `defend_destruction_teleport_min_hp` | 275 | hp | 2428 |
| `defend_destruction_teleport_chance` | 75 | percent | 2429 |
| `defend_destruction_teleport_horizon` | 2 | turns | 2429 |
| `defend_destruction_teleport_min_escapes` | 2 | count | 2435 |
| `defend_destruction_fail` | 55 | percent | 2440 |
| `defend_destruction_emergency_danger_multiplier` | 4 | multiplier | 2448 |
| `defend_destruction_emergency_hp` | 150 | hp | 2448 |
| `defend_destruction_few_unique_count` | 2 | count | 2465 |
| `defend_destruction_few_unique_danger_multiplier` | 2 | multiplier | 2465 |
| `defend_teleport_level_danger_multiplier` | 2 | multiplier | 2496 |
| `defend_teleport_level_safe_chance` | 65 | percent | 2513 |
| `defend_teleport_level_safe_horizon` | 2 | turns | 2513 |
| `defend_teleport_level_min_escapes` | 2 | count | 2519 |
| `defend_teleport_level_fail` | 55 | percent | 2524 |
| `defend_banish_evil_min_danger_divisor` | 10 | divisor | 2563 |
| `defend_banish_evil_high_danger_multiplier` | 4 | multiplier | 2568 |
| `defend_banish_evil_fail_adjustment` | 10 | percent | 2569 |
| `defend_banish_evil_artifact_min_hp` | 100 | hp | 2577 |
| `defend_banish_evil_unique_injury` | 60 | percent | 2649 |
| `defend_banish_evil_sauron_hp` | 250 | hp | 2703 |
| `defend_banish_evil_morgoth_hp` | 350 | hp | 2706 |
| `defend_see_invis_max_age` | 45 | turns | 2735 |
| `defend_see_invis_max_danger_multiplier` | 2 | multiplier | 2740 |
| `defend_see_invis_value` | 10 | score | 2767 |
| `defend_see_invis_short_duration` | 3000 | duration | 2784 |
| `defend_see_invis_spell_duration` | 18000 | duration | 2788 |
| `defend_see_invis_potion_duration` | 30000 | duration | 2794 |
| `defend_light_beam_max_invis_age` | 48 | turns | 2817 |
| `defend_light_beam_danger_numerator` | 3 | multiplier | 2870 |
| `defend_light_beam_danger_divisor` | 4 | divisor | 2870 |
| `defend_light_beam_value` | 10 | score | 2881 |
| `defend_panel_shift_min_depth` | 70 | depth | 2917 |
| `defend_panel_shift_edge_distance` | 5 | grids | 2940 |
| `defend_panel_shift_max_age` | 10 | turns | 2977 |
| `defend_panel_shift_morgoth_max_age` | 10 | turns | 2978 |
| `defend_panel_shift_antisummon_min_age` | 50 | turns | 3020 |
| `defend_panel_shift_teleport_fail` | 30 | percent | 3038 |
| `defend_panel_shift_value` | 200 | score | 3082 |
| `defend_teleport_morgoth_min_glyphs` | 10 | count | 3121 |
| `defend_teleport_morgoth_value_cap` | 1000 | score | 3199 |
| `defend_teleport_distance` | 7 | grids | 3313 |
| `defend_teleport_min_count` | 7 | count | 3322 |
| `defend_teleport_simulated_value` | 1500 | score | 3328 |
| `defend_teleport_value` | 1000 | score | 3358 |
| `defend_smite_max_distance` | 5 | grids | 3430 |
| `defend_smite_simulated_value` | 500 | score | 3452 |
| `defend_smite_value` | 200 | score | 3469 |
| `defend_refresh_resistance_horizon` | 2 | turns | 3532 |
| `defend_refresh_resistance_duration` | 25000 | duration | 3553 |

Defence source lines refer to `5d9abb8f`; total 988 parameters. Retained
data: BD/class/effect identifiers, status and zero guards, unit success
scores (1), invalid score 9999, direction/keycodes, adjacency and panel
geometry, fear-region width 11, percentage units, questor rank 10 and
Sauron/Morgoth floors 99/100, banishment's self-damage model (3 for mass,
4 for selected race), single-monster danger's one-turn primitive.
Timers written to i16 have inclusive range 0..32767 and narrow only after
input validation; divisors and horizons are positive; unique-count
cutoffs stay below questor rank 10. Chapter 7 and Borg notes on defence,
healing and escapes distinguish mechanics from policy. Engine authority:
`src/effect-handler-general.c:effect_handler_BANISH/MASS_BANISH`
(self damage), `src/effect-handler-attack.c:effect_handler_DESTRUCTION`,
and `lib/gamedata/class.txt`/`activation.txt` (effects and durations).
Legacy predicted effects/durations and redundant branch order are retained,
not asserted to be accurate engine models.

## Idle consumable use (#1250)

| Name | Default | Unit | Bounds | Source |
| --- | ---: | --- | --- | --- |
| `item_use_idle` | 0 | flag | 0–1 | `borg_item_use.rs:1645` |
| `item_use_drink_experience` | 0 | flag | 0–1 | `borg_item_use.rs:1316` |
| `item_use_star_enlightenment` | 0 | flag | 0–1 | `borg_item_use.rs:1322` |
| `item_use_cure_light_staff` | 0 | flag | 0–1 | `borg_item_use.rs:610` |
| `item_use_cure_light_cut_max` | 40 | game turns of cut | 0–1000 | `borg_recover.rs:50` |
| `item_use_second_sight` | 0 | flag | 0–1 | `borg_item_use.rs:743` |
| `item_use_emergency_mushroom` | 0 | flag | 0–1 | `borg_caution.rs:714` |
| `item_use_restoration_rod` | 0 | flag | 0–1 | `borg_item_use.rs:618` |
| `item_use_consumables_first` | 0 | flag | 0–1 | `borg_item_use.rs:640` |

`item_use_consumables_first` (#1558, shipped 1) orders the cure chains:
where a potion or mushroom and a staff or rod meet the same need, the
consumable is tried first and the device is the fallback
(`use_order`: each consumable takes the place of the first staff or rod
written before it that would fire now, carried, charged and within its failure
limit; devices, spells and activations keep their order among
themselves). It reorders
`borg_recover`'s costly stun, cuts and blindness cures and its out-of-danger
heal (Cure Serious and Critical Wounds before the Rod of Healing), and
`borg_caution`'s confusion, blindness and poison cures (a Potion of Healing
before the Staffs of Healing and Curing), Healing Levels 7 to 9 (the Potion of
Healing in the place of the Staff or Rod of Healing), `borg_recall` (Word of Recall before
the Rod of Recall) and the Teleportation scroll before the staff in
`borg_escape`'s Danger Levels 2.1 and 3 (review of #1569). A scroll that
cannot be read (blind, confused, amnesiac, no light) leaves the device as the
fallback. Healing Level 6 drinks the Potion of Healing just before the Staff
of Healing (its equal: 300+m35 HP, the same cures) when Level 7 could, outside
the end-game reserve; its Rod of Healing and Emergency mushroom keep their
places, as does the Recall wait. Hypothesis, not measured.

The owner set the shipped value to 1. The Borg uses one item
from the smallest eligible known stack during a quiet dungeon turn. Each
entry owns its minimum depth. The nine initial entries use depth 1.

## Item use (P2.3) (#242)

19 named parameters. Source locations and validated input ranges
are also recorded in `params-core.json` for each run. Defaults retain the
existing policy; no tuning recommendation is implied.

| Name | Default | Unit | Source line |
| --- | ---: | --- | ---: |
| `item_use_ccw_recent_window` | 4 | turns | 148 |
| `item_use_ccw_recent_skip_chance` | 75 | percent | 148 |
| `item_use_ccw_min_stock` | 2 | count | 153 |
| `item_use_food_heal_critical_hp` | 4 | hp | 423 |
| `item_use_rod_equip_max_failure` | 500 | permille | 461 |
| `item_use_rod_use_max_failure` | 500 | permille | 494 |
| `item_use_staff_use_max_failure` | 500 | permille | 586 |
| `item_use_staff_equip_max_failure` | 500 | permille | 641 |
| `item_use_staff_teleport_max_failure` | 650 | permille | 650 |
| `item_use_ring_equip_max_failure` | 500 | permille | 748 |
| `item_use_dragon_equip_max_failure` | 500 | permille | 867 |
| `item_use_unholy_min_hp` | 90 | hp | 1010 |
| `item_use_recharge_wand_max_charges` | 1 | count | 1179 |
| `item_use_recharge_staff_max_charges` | 1 | count | 1196 |
| `item_use_recharge_stacked_min_charges` | 1 | count | 1208 |
| `item_use_recharge_low_charges` | 2 | count | 1188 |
| `item_use_recharge_fail` | 96 | percent | 1189 |
| `item_use_teleport_staff_min_charges` | 3 | count | 1201 |
| `item_use_recharge_min_total_stock` | 4 | count | 1208 |

Item-use source lines refer to `5d9abb8f`; total 1007 entries. Retained
mechanics/interface data: 75% confusion skill modifier, the copied device
failure formula (including its documented zero-divisor case), percentage
and permille scales, EF_NOURISH subtype identifiers 0/2/3, inventory slot
offsets, keys/effect IDs, zero charge/readiness and status guards. Recharge
stock thresholds of one are policy and have names. Rod recall bypass,
activation ordering and unknown-item scans retain their existing behavior.
Read manual chapter7 and its device/recharge sections; engine authority is
`src/player-util.c:get_use_device_chance`, `src/effect-handler-general.c`
(recharge/nourishment), and `lib/gamedata/object.txt`/`activation.txt`. The
legacy failure estimate is retained, not presented as an exact modern
formula or silently corrected.

## Power valuation (P2.4) (#243)

727 named parameters. Source locations and validated input ranges
are also recorded in `params-core.json` for each run. Defaults retain the
existing policy; no tuning recommendation is implied.

| Name | Default | Unit | Source line |
| --- | ---: | --- | ---: |
| `power_activation_tele_other_mage_base` | 500 | score | 109 |
| `power_activation_tele_other_base` | 500 | score | 109 |
| `power_activation_tele_other_nonmage_bonus` | 500 | score | 109 |
| `power_activation_remove_fear_caster_base` | 500 | score | 111 |
| `power_activation_remove_fear_base` | 500 | score | 113 |
| `power_activation_remove_fear_noncaster_bonus` | 200 | score | 113 |
| `power_activation_resist_all_base` | 500 | score | 115 |
| `power_activation_resist_all_extra` | 150 | score | 115 |
| `power_activation_resist_all_nonmage_bonus` | 25000 | score | 115 |
| `power_activation_sleep_base` | 500 | score | 116 |
| `power_activation_sleep_class_bonus` | 200 | score | 118 |
| `power_activation_recharge_base` | 500 | score | 122 |
| `power_activation_recharge_class_bonus` | 100 | score | 124 |
| `power_activation_rage_bless_resist_base` | 500 | score | 128 |
| `power_activation_rage_bless_resist_extra` | 150 | score | 128 |
| `power_activation_rage_bless_resist_nonmage_bonus` | 25000 | score | 128 |
| `power_activation_dispel_evil_base` | 500 | score | 129 |
| `power_activation_illumination_base` | 500 | score | 132 |
| `power_activation_mapping_base` | 550 | score | 133 |
| `power_activation_clairvoyance_base` | 600 | score | 134 |
| `power_activation_fire_bolt_base` | 500 | score | 135 |
| `power_activation_cold_bolt_base` | 500 | score | 136 |
| `power_activation_elec_bolt_base` | 500 | score | 137 |
| `power_activation_acid_bolt_base` | 500 | score | 138 |
| `power_activation_mana_bolt_base` | 500 | score | 139 |
| `power_activation_stinking_cloud_base` | 500 | score | 140 |
| `power_activation_cold_ball50_base` | 500 | score | 141 |
| `power_activation_cold_ball100_base` | 500 | score | 142 |
| `power_activation_fire_ball72_base` | 500 | score | 143 |
| `power_activation_cold_bolt2_base` | 500 | score | 144 |
| `power_activation_fire_ball_base` | 500 | score | 145 |
| `power_activation_confuse2_base` | 0 | score | 147 |
| `power_activation_haste_base` | 0 | score | 148 |
| `power_activation_haste1_base` | 0 | score | 149 |
| `power_activation_haste2_base` | 0 | score | 150 |
| `power_activation_detect_objects_base` | 10 | score | 151 |
| `power_activation_probing_base` | 0 | score | 152 |
| `power_activation_stone_to_mud_base` | 0 | score | 153 |
| `power_activation_drain_life1_base` | 500 | score | 155 |
| `power_activation_drain_life2_base` | 500 | score | 156 |
| `power_activation_berserker_base` | 500 | score | 157 |
| `power_activation_cure_light_base` | 0 | score | 158 |
| `power_activation_cure_serious_base` | 0 | score | 159 |
| `power_activation_cure_critical_base` | 0 | score | 160 |
| `power_activation_cure_full2_base` | 0 | score | 161 |
| `power_activation_loskill_base` | 500 | score | 162 |
| `power_activation_recall_base` | 0 | score | 163 |
| `power_activation_arrow_base` | 500 | score | 164 |
| `power_activation_tele_phase_base` | 500 | score | 166 |
| `power_activation_detect_all_base` | 0 | score | 167 |
| `power_activation_cure_full_base` | 0 | score | 168 |
| `power_activation_heal1_base` | 0 | score | 169 |
| `power_activation_heal2_base` | 0 | score | 170 |
| `power_activation_heal3_base` | 0 | score | 171 |
| `power_activation_cure_nonorlybig_base` | 0 | score | 172 |
| `power_activation_protevil_base` | 0 | score | 173 |
| `power_activation_destroy_doors_base` | 50 | score | 174 |
| `power_activation_banishment_base` | 1000 | score | 175 |
| `power_activation_tele_long_base` | 300 | score | 179 |
| `power_activation_missile_base` | 500 | score | 180 |
| `power_activation_cure_temp_base` | 500 | score | 181 |
| `power_activation_starlight2_base` | 100 | score | 182 |
| `power_activation_bizarre_base` | 999999 | score | 183 |
| `power_activation_star_ball_base` | 500 | score | 184 |
| `power_activation_polymorph_base` | 0 | score | 186 |
| `power_activation_starlight_base` | 100 | score | 187 |
| `power_activation_light_base` | 0 | score | 188 |
| `power_activation_firebrand_base` | 500 | score | 189 |
| `power_activation_restore_life_base` | 0 | score | 190 |
| `power_activation_restore_exp_base` | 0 | score | 191 |
| `power_activation_restore_st_lev_base` | 0 | score | 192 |
| `power_activation_enlightenment_base` | 500 | score | 193 |
| `power_activation_hero_base` | 500 | score | 194 |
| `power_activation_shero_base` | 500 | score | 195 |
| `power_activation_cure_paranoia_base` | 100 | score | 196 |
| `power_activation_cure_mind_base` | 1000 | score | 197 |
| `power_activation_cure_body_base` | 1000 | score | 198 |
| `power_activation_mon_slow_base` | 500 | score | 199 |
| `power_activation_mon_confuse_base` | 500 | score | 200 |
| `power_activation_sleep_all_base` | 500 | score | 201 |
| `power_activation_mon_scare_base` | 500 | score | 202 |
| `power_activation_light_line_base` | 50 | score | 203 |
| `power_activation_disable_traps_base` | 50 | score | 204 |
| `power_activation_drain_life3_base` | 500 | score | 205 |
| `power_activation_drain_life4_base` | 500 | score | 206 |
| `power_activation_elec_ball_base` | 500 | score | 207 |
| `power_activation_elec_ball2_base` | 500 | score | 208 |
| `power_activation_acid_bolt2_base` | 500 | score | 209 |
| `power_activation_acid_bolt3_base` | 500 | score | 210 |
| `power_activation_acid_ball_base` | 500 | score | 211 |
| `power_activation_cold_ball160_base` | 500 | score | 212 |
| `power_activation_cold_ball2_base` | 500 | score | 213 |
| `power_activation_fire_ball2_base` | 500 | score | 214 |
| `power_activation_fire_ball200_base` | 500 | score | 215 |
| `power_activation_fire_bolt2_base` | 500 | score | 216 |
| `power_activation_fire_bolt3_base` | 500 | score | 217 |
| `power_activation_dispel_evil60_base` | 500 | score | 218 |
| `power_activation_dispel_undead_base` | 500 | score | 219 |
| `power_activation_dispel_all_base` | 500 | score | 220 |
| `power_activation_deep_descent_base` | 0 | score | 221 |
| `power_activation_earthquakes_base` | 500 | score | 222 |
| `power_activation_destruction2_base` | 500 | score | 223 |
| `power_activation_losslow_base` | 50 | score | 224 |
| `power_activation_lossleep_base` | 100 | score | 225 |
| `power_activation_losconf_base` | 100 | score | 226 |
| `power_activation_satisfy_base` | 50 | score | 227 |
| `power_activation_blessing_base` | 50 | score | 228 |
| `power_activation_blessing2_base` | 50 | score | 229 |
| `power_activation_blessing3_base` | 50 | score | 230 |
| `power_activation_glyph_base` | 0 | score | 231 |
| `power_activation_tele_level_base` | 5000 | score | 232 |
| `power_activation_confusing_base` | 0 | score | 233 |
| `power_activation_enchant_tohit_base` | 0 | score | 234 |
| `power_activation_enchant_todam_base` | 0 | score | 235 |
| `power_activation_enchant_weapon_base` | 0 | score | 236 |
| `power_activation_enchant_armor_base` | 0 | score | 237 |
| `power_activation_enchant_armor2_base` | 0 | score | 238 |
| `power_activation_remove_curse_base` | 9000 | score | 239 |
| `power_activation_remove_curse2_base` | 10000 | score | 240 |
| `power_activation_detect_treasure_base` | 0 | score | 241 |
| `power_activation_detect_invis_base` | 50 | score | 242 |
| `power_activation_detect_evil_base` | 50 | score | 243 |
| `power_activation_restore_mana_base` | 5000 | score | 244 |
| `power_activation_brawn_base` | 0 | score | 245 |
| `power_activation_intellect_base` | 0 | score | 246 |
| `power_activation_contemplation_base` | 0 | score | 247 |
| `power_activation_toughness_base` | 0 | score | 248 |
| `power_activation_nimbleness_base` | 0 | score | 249 |
| `power_activation_restore_str_base` | 50 | score | 250 |
| `power_activation_restore_int_base` | 50 | score | 251 |
| `power_activation_restore_wis_base` | 50 | score | 252 |
| `power_activation_restore_dex_base` | 50 | score | 253 |
| `power_activation_restore_con_base` | 50 | score | 254 |
| `power_activation_restore_all_base` | 150 | score | 255 |
| `power_activation_tmd_free_act_base` | 0 | score | 256 |
| `power_activation_tmd_infra_base` | 0 | score | 257 |
| `power_activation_tmd_sinvis_base` | 50 | score | 258 |
| `power_activation_tmd_esp_base` | 50 | score | 259 |
| `power_activation_resist_acid_base` | 100 | score | 260 |
| `power_activation_resist_elec_base` | 100 | score | 261 |
| `power_activation_resist_fire_base` | 100 | score | 262 |
| `power_activation_resist_cold_base` | 100 | score | 263 |
| `power_activation_resist_pois_base` | 150 | score | 264 |
| `power_activation_cure_confusion_base` | 50 | score | 265 |
| `power_activation_wonder_base` | 300 | score | 266 |
| `power_activation_wand_breath_base` | 0 | score | 267 |
| `power_activation_staff_magi_base` | 0 | score | 268 |
| `power_activation_staff_holy_base` | 1000 | score | 269 |
| `power_activation_drink_breath_base` | 0 | score | 270 |
| `power_activation_food_waybread_base` | 50 | score | 271 |
| `power_activation_shroom_emergency_base` | 0 | score | 272 |
| `power_activation_shroom_terror_base` | 0 | score | 273 |
| `power_activation_shroom_stone_base` | 50 | score | 274 |
| `power_activation_shroom_debility_base` | 0 | score | 275 |
| `power_activation_shroom_sprinting_base` | 0 | score | 276 |
| `power_activation_shroom_purging_base` | 50 | score | 277 |
| `power_activation_ring_acid_base` | 10000 | score | 278 |
| `power_activation_ring_flames_base` | 25000 | score | 279 |
| `power_activation_ring_ice_base` | 15000 | score | 280 |
| `power_activation_ring_lightning_base` | 10000 | score | 281 |
| `power_activation_dragon_blue_base` | 1100 | score | 282 |
| `power_activation_dragon_green_base` | 2750 | score | 283 |
| `power_activation_dragon_red_base` | 1100 | score | 284 |
| `power_activation_dragon_multihued_base` | 3250 | score | 285 |
| `power_activation_dragon_gold_base` | 5150 | score | 286 |
| `power_activation_dragon_chaos_base` | 5150 | score | 287 |
| `power_activation_dragon_law_base` | 5150 | score | 288 |
| `power_activation_dragon_balance_base` | 5150 | score | 289 |
| `power_activation_dragon_shining_base` | 5150 | score | 290 |
| `power_activation_dragon_power_base` | 5150 | score | 291 |
| `power_equipment_unidentified_weapon_bonus` | 1000000 | score | 321 |
| `power_equipment_melee_dice_weight` | 20 | score | 327 |
| `power_equipment_blows_weight` | 1 | score | 330 |
| `power_equipment_tohit_weight` | 100 | score | 333 |
| `power_equipment_todam_weight` | 30 | score | 336 |
| `power_equipment_tohit_weight_2` | 15 | score | 340 |
| `power_equipment_maxdepth_threshold` | 75 | depth | 344 |
| `power_equipment_tohit_weight_3` | 15 | score | 345 |
| `power_equipment_blows_weight_2` | 20 | score | 347 |
| `power_equipment_blows_weight_3` | 2 | score | 347 |
| `power_equipment_ws_animal_weight` | 2 | score | 354 |
| `power_equipment_ws_evil_weight` | 7 | score | 357 |
| `power_equipment_wk_undead_weight` | 5 | score | 369 |
| `power_equipment_wk_demon_weight` | 3 | score | 372 |
| `power_equipment_wk_dragon_weight` | 6 | score | 375 |
| `power_equipment_ws_giant_weight` | 4 | score | 378 |
| `power_equipment_wb_acid_weight` | 4 | score | 381 |
| `power_equipment_wb_elec_weight` | 5 | score | 384 |
| `power_equipment_wb_fire_weight` | 3 | score | 387 |
| `power_equipment_wb_cold_weight` | 3 | score | 390 |
| `power_equipment_ws_orc_weight` | 1 | score | 394 |
| `power_equipment_ws_troll_weight` | 2 | score | 397 |
| `power_equipment_ws_evil_weight_2` | 1 | score | 401 |
| `power_equipment_ws_evil_weight_3` | 1 | score | 404 |
| `power_equipment_wk_undead_weight_2` | 5 | score | 416 |
| `power_equipment_wk_demon_weight_2` | 5 | score | 419 |
| `power_equipment_wk_dragon_weight_2` | 5 | score | 422 |
| `power_equipment_w_impact_weight` | 50 | score | 431 |
| `power_equipment_heavywepon_weight` | 500000 | score | 436 |
| `power_equipment_clevel_threshold` | 10 | level | 440 |
| `power_equipment_blows_weight_4` | 45000 | score | 441 |
| `power_equipment_unidentified_bow_bonus` | 6000000 | score | 454 |
| `power_equipment_reward_damage_weight` | 11 | score | 467 |
| `power_equipment_reward_damage_weight_2` | 9 | score | 469 |
| `power_equipment_clevel_threshold_2` | 15 | level | 473 |
| `power_equipment_clevel_weight` | 200 | score | 474 |
| `power_equipment_str_threshold` | 9 | stat | 479 |
| `power_equipment_str_weight` | 5000 | score | 480 |
| `power_equipment_clevel_threshold_3` | 1 | level | 484 |
| `power_equipment_str_threshold_2` | 9 | stat | 484 |
| `power_equipment_str_weight_2` | 8000 | score | 485 |
| `power_equipment_tohit_weight_4` | 100 | score | 489 |
| `power_equipment_tohit_weight_5` | 25 | score | 493 |
| `power_equipment_ammo_tval_weight` | 30000 | score | 498 |
| `power_equipment_it_is_hard_to_hold_a_heavy_weapon_weight` | 500000 | score | 503 |
| `power_equipment_light_threshold` | 3 | count | 512 |
| `power_equipment_light_weight` | 10000 | score | 513 |
| `power_equipment_light_threshold_2` | 3 | count | 514 |
| `power_equipment_light_weight_2` | 30000 | score | 515 |
| `power_equipment_light_weight_3` | 1000 | score | 515 |
| `power_equipment_mod_moves_weight` | 3000 | score | 518 |
| `power_equipment_dam_red_weight` | 10000 | score | 519 |
| `power_equipment_reward_higher_for_10_than_50_speed_dec_threshold` | 150 | speed | 528 |
| `power_equipment_speed_tier_base` | 120 | speed | 529 |
| `power_equipment_speed_tier_slope` | 1500 | score | 529 |
| `power_equipment_speed_tier_offset` | 185000 | score | 529 |
| `power_equipment_reward_higher_for_10_than_50_speed_dec_threshold_2` | 145 | speed | 531 |
| `power_equipment_reward_higher_for_10_than_50_speed_dec_threshold_3` | 149 | speed | 531 |
| `power_equipment_speed_tier_base_2` | 120 | speed | 532 |
| `power_equipment_speed_tier_slope_2` | 1500 | score | 532 |
| `power_equipment_speed_tier_offset_2` | 180000 | score | 532 |
| `power_equipment_reward_higher_for_10_than_50_speed_dec_threshold_4` | 140 | speed | 534 |
| `power_equipment_reward_higher_for_10_than_50_speed_dec_threshold_5` | 144 | speed | 534 |
| `power_equipment_speed_tier_base_3` | 120 | speed | 535 |
| `power_equipment_speed_tier_slope_3` | 1500 | score | 535 |
| `power_equipment_speed_tier_offset_3` | 175000 | score | 535 |
| `power_equipment_reward_higher_for_10_than_50_speed_dec_threshold_6` | 135 | speed | 537 |
| `power_equipment_reward_higher_for_10_than_50_speed_dec_threshold_7` | 139 | speed | 537 |
| `power_equipment_speed_tier_base_4` | 120 | speed | 538 |
| `power_equipment_speed_tier_slope_4` | 1500 | score | 538 |
| `power_equipment_speed_tier_offset_4` | 175000 | score | 538 |
| `power_equipment_reward_higher_for_10_than_50_speed_dec_threshold_8` | 130 | speed | 540 |
| `power_equipment_reward_higher_for_10_than_50_speed_dec_threshold_9` | 134 | speed | 540 |
| `power_equipment_speed_tier_base_5` | 120 | speed | 541 |
| `power_equipment_speed_tier_slope_5` | 1500 | score | 541 |
| `power_equipment_speed_tier_offset_5` | 160000 | score | 541 |
| `power_equipment_reward_higher_for_10_than_50_speed_dec_threshold_10` | 125 | speed | 543 |
| `power_equipment_reward_higher_for_10_than_50_speed_dec_threshold_11` | 129 | speed | 543 |
| `power_equipment_speed_tier_base_6` | 110 | speed | 544 |
| `power_equipment_speed_tier_slope_6` | 1500 | score | 544 |
| `power_equipment_speed_tier_offset_6` | 135000 | score | 544 |
| `power_equipment_reward_higher_for_10_than_50_speed_dec_threshold_12` | 120 | speed | 546 |
| `power_equipment_reward_higher_for_10_than_50_speed_dec_threshold_13` | 124 | speed | 546 |
| `power_equipment_speed_tier_base_7` | 110 | speed | 547 |
| `power_equipment_speed_tier_slope_7` | 1500 | score | 547 |
| `power_equipment_speed_tier_offset_7` | 110000 | score | 547 |
| `power_equipment_reward_higher_for_10_than_50_speed_dec_threshold_14` | 115 | speed | 549 |
| `power_equipment_reward_higher_for_10_than_50_speed_dec_threshold_15` | 119 | speed | 549 |
| `power_equipment_speed_tier_base_8` | 110 | speed | 550 |
| `power_equipment_speed_tier_slope_8` | 1500 | score | 550 |
| `power_equipment_speed_tier_offset_8` | 85000 | score | 550 |
| `power_equipment_reward_higher_for_10_than_50_speed_dec_threshold_16` | 110 | speed | 552 |
| `power_equipment_reward_higher_for_10_than_50_speed_dec_threshold_17` | 114 | speed | 552 |
| `power_equipment_speed_tier_base_9` | 110 | speed | 553 |
| `power_equipment_speed_tier_slope_9` | 1500 | score | 553 |
| `power_equipment_speed_tier_offset_9` | 65000 | score | 553 |
| `power_equipment_reward_higher_for_10_than_50_speed_dec_threshold_18` | 110 | speed | 555 |
| `power_equipment_speed_tier_base_10` | 110 | speed | 556 |
| `power_equipment_speed_tier_slope_10` | 2500 | score | 556 |
| `power_equipment_speed_tier_offset_10` | 0 | score | 556 |
| `power_equipment_reward_higher_for_10_than_50_speed_dec_threshold_19` | 140 | speed | 559 |
| `power_equipment_speed_tier_base_11` | 120 | speed | 560 |
| `power_equipment_speed_tier_slope_11` | 1000 | score | 560 |
| `power_equipment_speed_tier_offset_11` | 175000 | score | 560 |
| `power_equipment_reward_higher_for_10_than_50_speed_dec_threshold_20` | 135 | speed | 562 |
| `power_equipment_reward_higher_for_10_than_50_speed_dec_threshold_21` | 139 | speed | 562 |
| `power_equipment_speed_tier_base_12` | 120 | speed | 563 |
| `power_equipment_speed_tier_slope_12` | 1000 | score | 563 |
| `power_equipment_speed_tier_offset_12` | 165000 | score | 563 |
| `power_equipment_reward_higher_for_10_than_50_speed_dec_threshold_22` | 130 | speed | 565 |
| `power_equipment_reward_higher_for_10_than_50_speed_dec_threshold_23` | 134 | speed | 565 |
| `power_equipment_speed_tier_base_13` | 120 | speed | 566 |
| `power_equipment_speed_tier_slope_13` | 1000 | score | 566 |
| `power_equipment_speed_tier_offset_13` | 150000 | score | 566 |
| `power_equipment_reward_higher_for_10_than_50_speed_dec_threshold_24` | 125 | speed | 568 |
| `power_equipment_reward_higher_for_10_than_50_speed_dec_threshold_25` | 129 | speed | 568 |
| `power_equipment_speed_tier_base_14` | 110 | speed | 569 |
| `power_equipment_speed_tier_slope_14` | 1000 | score | 569 |
| `power_equipment_speed_tier_offset_14` | 125000 | score | 569 |
| `power_equipment_reward_higher_for_10_than_50_speed_dec_threshold_26` | 120 | speed | 571 |
| `power_equipment_reward_higher_for_10_than_50_speed_dec_threshold_27` | 124 | speed | 571 |
| `power_equipment_speed_tier_base_15` | 110 | speed | 572 |
| `power_equipment_speed_tier_slope_15` | 1000 | score | 572 |
| `power_equipment_speed_tier_offset_15` | 100000 | score | 572 |
| `power_equipment_reward_higher_for_10_than_50_speed_dec_threshold_28` | 115 | speed | 574 |
| `power_equipment_reward_higher_for_10_than_50_speed_dec_threshold_29` | 119 | speed | 574 |
| `power_equipment_speed_tier_base_16` | 110 | speed | 575 |
| `power_equipment_speed_tier_slope_16` | 1000 | score | 575 |
| `power_equipment_speed_tier_offset_16` | 75000 | score | 575 |
| `power_equipment_reward_higher_for_10_than_50_speed_dec_threshold_30` | 110 | speed | 577 |
| `power_equipment_reward_higher_for_10_than_50_speed_dec_threshold_31` | 114 | speed | 577 |
| `power_equipment_speed_tier_base_17` | 110 | speed | 578 |
| `power_equipment_speed_tier_slope_17` | 1000 | score | 578 |
| `power_equipment_speed_tier_offset_17` | 55000 | score | 578 |
| `power_equipment_reward_higher_for_10_than_50_speed_dec_threshold_32` | 110 | speed | 580 |
| `power_equipment_speed_tier_base_18` | 110 | speed | 581 |
| `power_equipment_speed_tier_slope_18` | 2500 | score | 581 |
| `power_equipment_speed_tier_offset_18` | 0 | score | 581 |
| `power_equipment_str_index_weight` | 100 | score | 586 |
| `power_equipment_str_index_weight_2` | 500 | score | 591 |
| `power_equipment_other_fail_rates_threshold` | 1 | count | 609 |
| `power_equipment_other_fail_rates_weight` | 30000 | score | 610 |
| `power_equipment_dex_index_weight` | 120 | score | 618 |
| `power_equipment_con_index_weight` | 250 | score | 624 |
| `power_equipment_hp_adj_threshold` | 800 | hp | 629 |
| `power_equipment_hp_adj_weight` | 450 | score | 630 |
| `power_equipment_hp_adj_weight_2` | 800 | score | 632 |
| `power_equipment_hp_adj_weight_3` | 100 | score | 632 |
| `power_equipment_hp_adj_weight_4` | 350 | score | 632 |
| `power_equipment_hp_adj_weight_5` | 500 | score | 632 |
| `power_equipment_con_index_weight_2` | 150 | score | 636 |
| `power_equipment_hp_adj_threshold_2` | 500 | hp | 641 |
| `power_equipment_hp_adj_weight_6` | 350 | score | 642 |
| `power_equipment_hp_adj_weight_7` | 500 | score | 644 |
| `power_equipment_hp_adj_weight_8` | 100 | score | 644 |
| `power_equipment_hp_adj_weight_9` | 350 | score | 644 |
| `power_equipment_hp_adj_weight_10` | 500 | score | 644 |
| `power_equipment_disp_weight` | 2 | score | 660 |
| `power_equipment_dism_weight` | 2 | score | 661 |
| `power_equipment_dev_weight` | 25 | score | 662 |
| `power_equipment_sav_weight` | 25 | score | 663 |
| `power_equipment_sav_threshold` | 99 | count | 665 |
| `power_equipment_sav_weight_2` | 10000 | score | 666 |
| `power_equipment_stl_weight` | 2 | score | 668 |
| `power_equipment_thn_weight` | 5 | score | 670 |
| `power_equipment_thb_weight` | 35 | score | 671 |
| `power_equipment_tht_weight` | 2 | score | 672 |
| `power_equipment_dig_weight` | 2 | score | 673 |
| `power_equipment_sdig_weight` | 750 | score | 679 |
| `power_equipment_ishungry_weight` | 7500 | score | 682 |
| `power_equipment_isweak_weight` | 7500 | score | 685 |
| `power_equipment_maxdepth_threshold_2` | 20 | depth | 689 |
| `power_equipment_feath_weight` | 500 | score | 691 |
| `power_equipment_feath_weight_2` | 50 | score | 694 |
| `power_equipment_light_weight_4` | 2000 | score | 698 |
| `power_equipment_sinv_weight` | 500 | score | 702 |
| `power_equipment_sinv_weight_2` | 5000 | score | 706 |
| `power_equipment_fract_weight` | 10000 | score | 710 |
| `power_equipment_hlife_weight` | 2000 | score | 716 |
| `power_equipment_hlife_weight_2` | 200 | score | 719 |
| `power_equipment_reg_weight` | 2000 | score | 722 |
| `power_equipment_esp_weight` | 80000 | score | 725 |
| `power_equipment_icold_weight` | 65000 | score | 730 |
| `power_equipment_ielec_weight` | 40000 | score | 733 |
| `power_equipment_ifire_weight` | 80000 | score | 736 |
| `power_equipment_iacid_weight` | 50000 | score | 739 |
| `power_equipment_rcold_weight` | 3000 | score | 744 |
| `power_equipment_relec_weight` | 4000 | score | 747 |
| `power_equipment_racid_weight` | 6000 | score | 750 |
| `power_equipment_rfire_weight` | 8000 | score | 753 |
| `power_equipment_rcold_weight_2` | 10000 | score | 757 |
| `power_equipment_rpois_weight` | 20000 | score | 760 |
| `power_equipment_rsnd_weight` | 3500 | score | 763 |
| `power_equipment_rlite_weight` | 800 | score | 766 |
| `power_equipment_rdark_weight` | 800 | score | 769 |
| `power_equipment_rkaos_weight` | 5000 | score | 772 |
| `power_equipment_rconf_weight` | 80000 | score | 777 |
| `power_equipment_rconf_weight_2` | 2000 | score | 782 |
| `power_equipment_rdis_weight` | 5000 | score | 785 |
| `power_equipment_rshrd_weight` | 100 | score | 788 |
| `power_equipment_rnxus_weight` | 100 | score | 791 |
| `power_equipment_rblind_weight` | 5000 | score | 794 |
| `power_equipment_rnthr_weight` | 5500 | score | 797 |
| `power_equipment_rfear_weight` | 2000 | score | 800 |
| `power_equipment_sstr_weight` | 50 | score | 805 |
| `power_equipment_sint_weight` | 50 | score | 808 |
| `power_equipment_swis_weight` | 50 | score | 811 |
| `power_equipment_scon_weight` | 50 | score | 814 |
| `power_equipment_sdex_weight` | 50 | score | 817 |
| `power_equipment_sstr_weight_2` | 1000 | score | 826 |
| `power_equipment_esp_threshold` | 10 | depth | 835 |
| `power_equipment_esp_weight_2` | 100000 | score | 836 |
| `power_equipment_fract_threshold` | 20 | depth | 840 |
| `power_equipment_fract_weight_2` | 100000 | score | 841 |
| `power_equipment_rfire_threshold` | 25 | depth | 845 |
| `power_equipment_rfire_weight_2` | 100000 | score | 846 |
| `power_equipment_rpois_threshold` | 40 | depth | 850 |
| `power_equipment_rpois_weight_2` | 100000 | score | 851 |
| `power_equipment_relec_threshold` | 40 | depth | 853 |
| `power_equipment_relec_weight_2` | 100000 | score | 854 |
| `power_equipment_racid_threshold` | 40 | depth | 856 |
| `power_equipment_racid_weight_2` | 100000 | score | 857 |
| `power_equipment_rcold_threshold` | 40 | depth | 859 |
| `power_equipment_rcold_weight_3` | 100000 | score | 860 |
| `power_equipment_maxclevel_weight` | 100000 | score | 865 |
| `power_equipment_speed_threshold` | 115 | speed | 867 |
| `power_equipment_speed_threshold_2` | 46 | speed | 867 |
| `power_equipment_speed_weight` | 100000 | score | 868 |
| `power_equipment_rconf_threshold` | 46 | depth | 870 |
| `power_equipment_rconf_weight_3` | 100000 | score | 871 |
| `power_equipment_rnthr_threshold` | 50 | depth | 875 |
| `power_equipment_rnthr_weight_2` | 55000 | score | 876 |
| `power_equipment_rsnd_threshold` | 50 | depth | 880 |
| `power_equipment_rsnd_weight_2` | 100000 | score | 881 |
| `power_equipment_rblind_threshold` | 55 | depth | 885 |
| `power_equipment_rblind_weight_2` | 100000 | score | 886 |
| `power_equipment_esp_threshold_2` | 55 | depth | 888 |
| `power_equipment_esp_weight_3` | 100000 | score | 889 |
| `power_equipment_rnthr_threshold_2` | 60 | depth | 891 |
| `power_equipment_rnthr_weight_3` | 55000 | score | 892 |
| `power_equipment_rkaos_threshold` | 60 | depth | 896 |
| `power_equipment_rkaos_weight_2` | 104000 | score | 897 |
| `power_equipment_rdis_threshold` | 60 | depth | 899 |
| `power_equipment_rdis_weight_2` | 90000 | score | 900 |
| `power_equipment_speed_threshold_3` | 120 | speed | 902 |
| `power_equipment_speed_threshold_4` | 60 | speed | 902 |
| `power_equipment_speed_weight_2` | 100000 | score | 903 |
| `power_equipment_speed_threshold_5` | 130 | speed | 907 |
| `power_equipment_speed_threshold_6` | 80 | speed | 907 |
| `power_equipment_speed_weight_3` | 100000 | score | 908 |
| `power_equipment_rnthr_threshold_3` | 80 | depth | 915 |
| `power_equipment_rnthr_weight_4` | 15000 | score | 916 |
| `power_equipment_rdark_threshold` | 80 | depth | 918 |
| `power_equipment_rdark_weight_2` | 25000 | score | 919 |
| `power_equipment_speed_threshold_7` | 140 | speed | 921 |
| `power_equipment_speed_threshold_8` | 80 | speed | 921 |
| `power_equipment_class_weight` | 100000 | score | 922 |
| `power_equipment_reward_armor_threshold` | 15 | armor | 930 |
| `power_equipment_reward_armor_weight` | 2500 | score | 931 |
| `power_equipment_reward_armor_threshold_2` | 15 | armor | 933 |
| `power_equipment_reward_armor_threshold_3` | 75 | armor | 933 |
| `power_equipment_reward_armor_weight_2` | 2000 | score | 934 |
| `power_equipment_reward_armor_weight_3` | 28250 | score | 934 |
| `power_equipment_reward_armor_threshold_4` | 75 | armor | 936 |
| `power_equipment_reward_armor_weight_4` | 1500 | score | 937 |
| `power_equipment_reward_armor_weight_5` | 73750 | score | 937 |
| `power_equipment_reward_armor_threshold_5` | 15 | armor | 940 |
| `power_equipment_reward_armor_weight_6` | 2000 | score | 941 |
| `power_equipment_reward_armor_threshold_6` | 15 | armor | 943 |
| `power_equipment_reward_armor_threshold_7` | 75 | armor | 943 |
| `power_equipment_reward_armor_weight_7` | 500 | score | 944 |
| `power_equipment_reward_armor_weight_8` | 28350 | score | 944 |
| `power_equipment_reward_armor_threshold_8` | 75 | armor | 946 |
| `power_equipment_reward_armor_weight_9` | 100 | score | 947 |
| `power_equipment_reward_armor_weight_10` | 73750 | score | 947 |
| `power_equipment_crsagrv_weight` | 800000 | score | 955 |
| `power_equipment_crshpimp_weight` | 35000 | score | 958 |
| `power_equipment_crsmpimp_weight` | 15000 | score | 961 |
| `power_equipment_class_weight_2` | 15000 | score | 969 |
| `power_equipment_crsfear_weight` | 400000 | score | 972 |
| `power_equipment_class_weight_3` | 200000 | score | 975 |
| `power_equipment_crsdrain_xp_weight` | 400000 | score | 978 |
| `power_equipment_crsfvuln_weight` | 30000 | score | 981 |
| `power_equipment_crsevuln_weight` | 30000 | score | 984 |
| `power_equipment_crscvuln_weight` | 30000 | score | 987 |
| `power_equipment_crsavuln_weight` | 30000 | score | 990 |
| `power_equipment_crstele_weight` | 100000 | score | 994 |
| `power_equipment_crsenveloping_weight` | 50000 | score | 997 |
| `power_equipment_crsirritation_weight` | 20000 | score | 1000 |
| `power_equipment_crspois_weight` | 10000 | score | 1003 |
| `power_equipment_crssiren_weight` | 800000 | score | 1006 |
| `power_equipment_crshalu_weight` | 100000 | score | 1009 |
| `power_equipment_crspara_weight` | 800000 | score | 1012 |
| `power_equipment_crssdem_weight` | 100000 | score | 1015 |
| `power_equipment_crssdra_weight` | 100000 | score | 1018 |
| `power_equipment_crssund_weight` | 100000 | score | 1021 |
| `power_equipment_speed_threshold_9` | 140 | speed | 1023 |
| `power_equipment_speed_weight_4` | 10000 | score | 1024 |
| `power_equipment_speed_threshold_10` | 140 | speed | 1026 |
| `power_equipment_speed_weight_5` | 10000 | score | 1027 |
| `power_equipment_crsnotel_weight` | 700000 | score | 1030 |
| `power_equipment_crstwep_weight` | 100000 | score | 1033 |
| `power_equipment_crsairswing_weight` | 10000 | score | 1036 |
| `power_equipment_crsunkno_weight` | 9999999 | score | 1039 |
| `power_equipment_multiple_bonuses_weight` | 3000 | score | 1045 |
| `power_equipment_worn_need_id_weight` | 10000 | score | 1048 |
| `power_equipment_powers_weight` | 999999 | score | 1067 |
| `power_equipment_str_index_threshold` | 15 | count | 1075 |
| `power_equipment_powers_threshold` | 200 | count | 1076 |
| `power_equipment_str_index_weight_3` | 200 | score | 1077 |
| `power_equipment_str_index_weight_4` | 15 | score | 1077 |
| `power_equipment_powers_threshold_2` | 30 | count | 1079 |
| `power_equipment_str_index_weight_5` | 250 | score | 1080 |
| `power_equipment_powers_threshold_3` | 10 | count | 1082 |
| `power_equipment_str_index_weight_6` | 250 | score | 1083 |
| `power_equipment_powers_threshold_4` | 50 | count | 1085 |
| `power_equipment_str_index_weight_7` | 250 | score | 1086 |
| `power_equipment_mega_hack_penalize_heavy_armor_which_h_threshold` | 300 | mana | 1109 |
| `power_equipment_mega_hack_penalize_heavy_armor_which_h_threshold_2` | 350 | mana | 1109 |
| `power_equipment_mega_hack_penalize_heavy_armor_which_h_weight` | 400 | score | 1110 |
| `power_equipment_mega_hack_penalize_heavy_armor_which_h_threshold_3` | 200 | mana | 1112 |
| `power_equipment_mega_hack_penalize_heavy_armor_which_h_threshold_4` | 299 | mana | 1112 |
| `power_equipment_mega_hack_penalize_heavy_armor_which_h_weight_2` | 800 | score | 1113 |
| `power_equipment_mega_hack_penalize_heavy_armor_which_h_threshold_5` | 100 | mana | 1115 |
| `power_equipment_mega_hack_penalize_heavy_armor_which_h_threshold_6` | 199 | mana | 1115 |
| `power_equipment_mega_hack_penalize_heavy_armor_which_h_weight_3` | 1600 | score | 1116 |
| `power_equipment_mega_hack_penalize_heavy_armor_which_h_threshold_7` | 99 | mana | 1118 |
| `power_equipment_mega_hack_penalize_heavy_armor_which_h_weight_4` | 3200 | score | 1119 |
| `power_inventory_afuel_limit` | 6 | count | 1146 |
| `power_inventory_afuel_weight` | 60000 | score | 1146 |
| `power_inventory_str_threshold` | 15 | stat | 1147 |
| `power_inventory_reward_fuel_threshold` | 10 | count | 1148 |
| `power_inventory_food_limit` | 7 | count | 1160 |
| `power_inventory_food_weight` | 50000 | score | 1160 |
| `power_inventory_str_threshold_2` | 15 | stat | 1161 |
| `power_inventory_food_limit_2` | 10 | count | 1162 |
| `power_inventory_food_weight_2` | 200 | score | 1162 |
| `power_inventory_clevel_threshold` | 15 | level | 1164 |
| `power_inventory_food_limit_3` | 15 | count | 1166 |
| `power_inventory_food_weight_3` | 700 | score | 1166 |
| `power_inventory_food_hi_limit` | 7 | count | 1171 |
| `power_inventory_food_hi_weight` | 52 | score | 1171 |
| `power_inventory_food_lo_limit` | 15 | count | 1173 |
| `power_inventory_food_lo_weight` | 2 | score | 1173 |
| `power_inventory_acsw_limit` | 5 | count | 1186 |
| `power_inventory_acsw_weight` | 25000 | score | 1186 |
| `power_inventory_acurepois_threshold` | 20 | count | 1193 |
| `power_inventory_arespois_limit` | 4 | count | 1195 |
| `power_inventory_arespois_weight` | 300 | score | 1195 |
| `power_inventory_maxdepth_threshold` | 20 | depth | 1199 |
| `power_inventory_aresheat_limit` | 4 | count | 1204 |
| `power_inventory_aresheat_weight` | 500 | score | 1204 |
| `power_inventory_arescold_limit` | 4 | count | 1209 |
| `power_inventory_arescold_weight` | 500 | score | 1209 |
| `power_inventory_arespois_limit_2` | 4 | count | 1214 |
| `power_inventory_arespois_weight_2` | 500 | score | 1214 |
| `power_inventory_clevel_threshold_2` | 10 | level | 1221 |
| `power_inventory_aid_limit` | 5 | count | 1222 |
| `power_inventory_aid_weight` | 6000 | score | 1222 |
| `power_inventory_str_threshold_3` | 15 | stat | 1223 |
| `power_inventory_aid_limit_2` | 15 | count | 1224 |
| `power_inventory_aid_weight_2` | 600 | score | 1224 |
| `power_inventory_apfe_limit` | 10 | count | 1239 |
| `power_inventory_apfe_weight` | 10000 | score | 1239 |
| `power_inventory_apfe_limit_2` | 25 | count | 1240 |
| `power_inventory_apfe_weight_2` | 2000 | score | 1240 |
| `power_inventory_aglyph_limit` | 10 | count | 1244 |
| `power_inventory_aglyph_weight` | 10000 | score | 1244 |
| `power_inventory_aglyph_limit_2` | 25 | count | 1245 |
| `power_inventory_aglyph_weight_2` | 2000 | score | 1245 |
| `power_inventory_maxdepth_threshold_2` | 100 | depth | 1246 |
| `power_inventory_aglyph_limit_3` | 10 | count | 1248 |
| `power_inventory_aglyph_weight_3` | 2500 | score | 1248 |
| `power_inventory_aglyph_limit_4` | 75 | count | 1249 |
| `power_inventory_aglyph_weight_4` | 2500 | score | 1249 |
| `power_inventory_maxdepth_threshold_3` | 100 | depth | 1253 |
| `power_inventory_amassban_limit` | 99 | count | 1255 |
| `power_inventory_amassban_weight` | 2500 | score | 1255 |
| `power_inventory_clevel_threshold_3` | 7 | level | 1260 |
| `power_inventory_recall_limit` | 3 | count | 1261 |
| `power_inventory_recall_weight` | 50000 | score | 1261 |
| `power_inventory_str_threshold_4` | 15 | stat | 1262 |
| `power_inventory_recall_limit_2` | 7 | count | 1263 |
| `power_inventory_recall_weight_2` | 5000 | score | 1263 |
| `power_inventory_maxdepth_threshold_4` | 50 | depth | 1266 |
| `power_inventory_aphase_limit` | 8 | count | 1278 |
| `power_inventory_aphase_weight` | 500 | score | 1278 |
| `power_inventory_str_threshold_5` | 15 | stat | 1279 |
| `power_inventory_aphase_limit_2` | 15 | count | 1280 |
| `power_inventory_aphase_weight_2` | 500 | score | 1280 |
| `power_inventory_aescape_limit` | 2 | count | 1287 |
| `power_inventory_aescape_weight` | 10000 | score | 1287 |
| `power_inventory_maxdepth_threshold_5` | 70 | depth | 1288 |
| `power_inventory_aescape_limit_2` | 3 | count | 1290 |
| `power_inventory_aescape_weight_2` | 10000 | score | 1290 |
| `power_inventory_clevel_threshold_4` | 3 | level | 1296 |
| `power_inventory_clevel_threshold_5` | 7 | level | 1299 |
| `power_inventory_ateleport_limit` | 3 | count | 1300 |
| `power_inventory_ateleport_weight` | 10000 | score | 1300 |
| `power_inventory_clevel_threshold_6` | 30 | level | 1302 |
| `power_inventory_ateleport_limit_2` | 10 | count | 1303 |
| `power_inventory_ateleport_weight_2` | 10000 | score | 1303 |
| `power_inventory_clevel_threshold_7` | 15 | level | 1308 |
| `power_inventory_ateleportlvl_limit` | 5 | count | 1309 |
| `power_inventory_ateleportlvl_weight` | 5000 | score | 1309 |
| `power_inventory_maxdepth_threshold_6` | 46 | depth | 1315 |
| `power_inventory_aezheal_limit` | 1 | count | 1317 |
| `power_inventory_aezheal_weight` | 10000 | score | 1317 |
| `power_inventory_aezheal_limit_2` | 2 | count | 1319 |
| `power_inventory_aezheal_weight_2` | 10000 | score | 1319 |
| `power_inventory_aheal_limit` | 15 | count | 1329 |
| `power_inventory_aheal_weight` | 8000 | score | 1329 |
| `power_inventory_rod_healing_limit` | 6 | count | 1335 |
| `power_inventory_rod_healing_weight` | 20000 | score | 1335 |
| `power_inventory_aheal_limit_2` | 10 | count | 1342 |
| `power_inventory_aheal_weight_2` | 4000 | score | 1342 |
| `power_inventory_potion_healing_limit` | 3 | count | 1349 |
| `power_inventory_potion_healing_weight` | 5000 | score | 1349 |
| `power_inventory_rod_healing_limit_2` | 4 | count | 1354 |
| `power_inventory_rod_healing_weight_2` | 20000 | score | 1354 |
| `power_inventory_clevel_threshold_8` | 1 | level | 1359 |
| `power_inventory_potion_healing_limit_2` | 10 | count | 1361 |
| `power_inventory_potion_healing_weight_2` | 2000 | score | 1361 |
| `power_inventory_potion_healing_limit_3` | 5 | count | 1365 |
| `power_inventory_potion_healing_weight_3` | 2000 | score | 1365 |
| `power_inventory_maxdepth_threshold_7` | 99 | depth | 1373 |
| `power_inventory_potion_healing_limit_4` | 99 | count | 1375 |
| `power_inventory_potion_healing_weight_4` | 8000 | score | 1375 |
| `power_inventory_aezheal_limit_3` | 99 | count | 1377 |
| `power_inventory_aezheal_weight_3` | 10000 | score | 1377 |
| `power_inventory_aspeed_limit` | 99 | count | 1379 |
| `power_inventory_aspeed_weight` | 8000 | score | 1379 |
| `power_inventory_alife_limit` | 99 | count | 1381 |
| `power_inventory_alife_weight` | 10000 | score | 1381 |
| `power_inventory_potion_restore_mana_limit` | 99 | count | 1384 |
| `power_inventory_potion_restore_mana_weight` | 5000 | score | 1384 |
| `power_inventory_mush_stoneskin_limit` | 40 | count | 1387 |
| `power_inventory_mush_stoneskin_weight` | 5000 | score | 1387 |
| `power_inventory_amassban_limit_2` | 99 | count | 1393 |
| `power_inventory_amassban_weight_2` | 2500 | score | 1393 |
| `power_inventory_maxsp_threshold` | 100 | mana | 1398 |
| `power_inventory_potion_restore_mana_limit_2` | 10 | count | 1400 |
| `power_inventory_potion_restore_mana_weight_2` | 4000 | score | 1400 |
| `power_inventory_astfmagi_limit` | 100 | count | 1402 |
| `power_inventory_astfmagi_weight` | 4000 | score | 1402 |
| `power_inventory_clevel_threshold_9` | 35 | level | 1406 |
| `power_inventory_clevel_threshold_10` | 10 | level | 1406 |
| `power_inventory_accw_limit` | 10 | count | 1408 |
| `power_inventory_accw_weight` | 5000 | score | 1408 |
| `power_inventory_clevel_threshold_11` | 35 | level | 1409 |
| `power_inventory_accw_limit_2` | 10 | count | 1412 |
| `power_inventory_accw_weight_2` | 5000 | score | 1412 |
| `power_inventory_str_threshold_6` | 15 | stat | 1413 |
| `power_inventory_accw_limit_3` | 15 | count | 1414 |
| `power_inventory_accw_weight_3` | 500 | score | 1414 |
| `power_inventory_accw_threshold` | 5 | count | 1419 |
| `power_inventory_maxclevel_threshold` | 10 | level | 1419 |
| `power_inventory_clevel_threshold_12` | 35 | level | 1419 |
| `power_inventory_acsw_limit_2` | 7 | count | 1421 |
| `power_inventory_acsw_weight_2` | 50 | score | 1421 |
| `power_inventory_str_threshold_7` | 15 | stat | 1422 |
| `power_inventory_acsw_limit_3` | 10 | count | 1423 |
| `power_inventory_acsw_weight_3` | 5 | score | 1423 |
| `power_inventory_acsw_threshold` | 5 | count | 1428 |
| `power_inventory_clevel_threshold_13` | 8 | level | 1428 |
| `power_inventory_aclw_limit` | 5 | count | 1430 |
| `power_inventory_aclw_weight` | 550 | score | 1430 |
| `power_inventory_maxclevel_threshold_2` | 10 | level | 1435 |
| `power_inventory_food_cure_conf_limit` | 10 | count | 1439 |
| `power_inventory_food_cure_conf_weight` | 400 | score | 1439 |
| `power_inventory_food_cure_blind_limit` | 5 | count | 1445 |
| `power_inventory_food_cure_blind_weight` | 300 | score | 1445 |
| `power_inventory_acurepois_limit` | 5 | count | 1451 |
| `power_inventory_acurepois_weight` | 250 | score | 1451 |
| `power_inventory_adettrap_limit` | 1 | count | 1459 |
| `power_inventory_adettrap_weight` | 4000 | score | 1459 |
| `power_inventory_adetdoor_limit` | 1 | count | 1463 |
| `power_inventory_adetdoor_weight` | 2000 | score | 1463 |
| `power_inventory_adetevil_limit` | 1 | count | 1468 |
| `power_inventory_adetevil_weight` | 1000 | score | 1468 |
| `power_inventory_amagicmap_limit` | 1 | count | 1473 |
| `power_inventory_amagicmap_weight` | 4000 | score | 1473 |
| `power_inventory_alite_limit` | 1 | count | 1478 |
| `power_inventory_alite_weight` | 1000 | score | 1478 |
| `power_inventory_maxdepth_threshold_8` | 100 | depth | 1482 |
| `power_inventory_scroll_mass_banishment_limit` | 10 | count | 1484 |
| `power_inventory_scroll_mass_banishment_weight` | 10000 | score | 1484 |
| `power_inventory_scroll_mass_banishment_limit_2` | 25 | count | 1485 |
| `power_inventory_scroll_mass_banishment_weight_2` | 2000 | score | 1485 |
| `power_inventory_aspeed_limit_2` | 20 | count | 1491 |
| `power_inventory_aspeed_weight_2` | 5000 | score | 1491 |
| `power_inventory_maxdepth_threshold_9` | 99 | depth | 1495 |
| `power_inventory_amissiles_limit` | 40 | count | 1504 |
| `power_inventory_amissiles_weight` | 100 | score | 1504 |
| `power_inventory_str_threshold_8` | 15 | stat | 1505 |
| `power_inventory_str_threshold_9` | 18 | stat | 1505 |
| `power_inventory_amissiles_limit_2` | 80 | count | 1506 |
| `power_inventory_amissiles_weight_2` | 10 | score | 1506 |
| `power_inventory_str_threshold_10` | 18 | stat | 1508 |
| `power_inventory_amissiles_limit_3` | 180 | count | 1509 |
| `power_inventory_amissiles_weight_3` | 8 | score | 1509 |
| `power_inventory_penalize_use_of_too_many_quiver_slots_threshold` | 4 | count | 1513 |
| `power_inventory_amissiles_limit_4` | 20 | count | 1520 |
| `power_inventory_amissiles_weight_4` | 100 | score | 1520 |
| `power_inventory_str_threshold_11` | 15 | stat | 1521 |
| `power_inventory_amissiles_limit_5` | 50 | count | 1522 |
| `power_inventory_amissiles_weight_5` | 10 | score | 1522 |
| `power_inventory_str_threshold_12` | 15 | stat | 1525 |
| `power_inventory_amissiles_threshold` | 20 | count | 1525 |
| `power_inventory_penalize_use_of_too_many_quiver_slots_threshold_2` | 2 | count | 1529 |
| `power_inventory_astfdest_limit` | 9 | count | 1549 |
| `power_inventory_astfdest_weight` | 200 | score | 1549 |
| `power_inventory_atportother_limit` | 15 | count | 1561 |
| `power_inventory_atportother_weight` | 5000 | score | 1561 |
| `power_inventory_maxdepth_threshold_10` | 30 | depth | 1565 |
| `power_inventory_cdepth_threshold` | 30 | depth | 1569 |
| `power_inventory_clevel_threshold_14` | 20 | level | 1573 |
| `power_inventory_good_s_chg_limit` | 3 | count | 1589 |
| `power_inventory_good_s_chg_weight` | 500 | score | 1589 |
| `power_inventory_arod1_limit` | 6 | count | 1593 |
| `power_inventory_arod1_weight` | 8000 | score | 1593 |
| `power_inventory_arod2_limit` | 6 | count | 1595 |
| `power_inventory_arod2_weight` | 12000 | score | 1595 |
| `power_inventory_aench_arm_threshold` | 1000 | count | 1662 |
| `power_inventory_aench_toh_threshold` | 1000 | count | 1667 |
| `power_inventory_aench_tod_threshold` | 1000 | count | 1672 |
| `power_inventory_empty_limit` | 6 | count | 1688 |
| `power_inventory_empty_weight` | 40 | score | 1688 |
| `power_inventory_maxdepth_threshold_11` | 40 | depth | 1696 |
| `power_inventory_maxdepth_threshold_12` | 25 | depth | 1697 |
| `power_inventory_gold_threshold` | 100000 | gold | 1698 |
| `power_inventory_ignore_difficult_normal_books_threshold` | 5 | level | 1759 |
| `power_inventory_maxclevel_threshold_3` | 2 | level | 1759 |
| `power_inventory_reward_the_book_limit` | 1 | count | 1766 |
| `power_inventory_reward_the_book_weight` | 500000 | score | 1766 |
| `power_inventory_str_threshold_13` | 5 | stat | 1767 |
| `power_inventory_reward_the_book_limit_2` | 2 | count | 1768 |
| `power_inventory_reward_the_book_weight_2` | 10000 | score | 1768 |
| `power_inventory_aench_arm_threshold_2` | 1000 | count | 1800 |
| `power_inventory_aench_toh_threshold_2` | 1000 | count | 1803 |
| `power_inventory_aench_tod_threshold_2` | 1000 | count | 1806 |
| `power_prepared_depth_weight` | 40000 | score | 1856 |
| `power_equipment_unidentified_weapon_max_depth` | 10 | depth | 320 |
| `power_equipment_unidentified_weapon_max_level` | 15 | level | 320 |
| `power_equipment_unidentified_bow_max_depth` | 10 | depth | 453 |
| `power_equipment_unidentified_bow_max_level` | 15 | level | 453 |
| `power_equipment_bow_enchant_floor` | 8 | damage | 461 |
| `power_equipment_light_penalty` | 10000 | score | 511 |
| `power_equipment_sp_warrior_divisor` | 2 | divisor | 595 |
| `power_equipment_sp_warrior_weight` | 255 | score | 595 |
| `power_equipment_sp_caster_divisor` | 2 | divisor | 597 |
| `power_equipment_sp_caster_weight` | 155 | score | 597 |
| `power_equipment_bow_enchant_threshold` | 8 | damage | 458 |
| `power_equipment_bow_enchant_min_level` | 25 | level | 458 |
| `power_equipment_hold_life_depth` | 46 | depth | 864 |
| `power_prepared_depth_lookahead` | 50 | depth | 1849 |
| `power_equipment_spell_reliability_weight` | 100 | score | 603 |

Power adds 727 parameters for **1734 total**. Source lines refer to
`borg_power.rs` at `5d9abb8f`; every selected literal has its own stable
registry entry. Suffixes distinguish separate existing tiers/branches; the
source line identifies the exact term. Activation entries with an existing
zero valuation can also be calibrated, without changing effect IDs.

Retained data: equipment slots, class/trait/activation identifiers, array
sizes and loop/index increments, absent/invalid sentinels, raw-stat encoding
18+100 and final stat index37, level50's completed-experience condition,
slay/brand damage multipliers and fixed half-damage normalization, copied
activation effect damage formulas, percentage complement100, book/spell
iteration sizes and unknown-level99, item weight units (10), spell-point
units (100), and the engine's half-carry encumbrance rule with tenth-carry
steps. First-item/index baselines remain categorical; tier quantity limits,
weights, speed/armour breakpoints and strategic readiness bonuses are named.
The legacy C int/long wrapping arithmetic is retained, including overflow
semantics; no new arithmetic simplification or sorting changes were made.
Input bounds require positive divisors, cap readiness lookahead at the
existing50 levels and speed inputs at199, and bound count loops.

Read equipment chapter6 (§§2,19), combat chapter4 and Borg notes §15.10.
Engine authority: `src/player-calcs.c` (carry, mana/weight and stat indexing),
`src/player-attack.c` (slays/brands), `lib/gamedata/class.txt`, `object.txt`,
`activation.txt` and `slay.txt`/`brand.txt`. Reward magnitudes and creature
frequency weights are hypotheses, not game facts or recommendations. The
copied activation damage estimates remain legacy model data, not a claim
of exact agreement with every current effect.

The power weights govern static valuation (`borg_uses_dynamic_calcs = FALSE`).
The existing dynamic formula subsystem and its configuration switch are
unchanged; enabling it delegates valuation to the borg.txt formula rules.

## M13 parameter migration (#328)

The earlier tables describe the historical v12 registry. M13 changes potion
healing estimate defaults to zero percent plus fixed 20/40/60 HP for
CLW/CSW/CCW and removes five parameters whose branches no longer exist.
See [M13 integration](validation/M13-INTEGRATION.md) for the complete list and sources.
The live registry remains borg-core/src/params.rs; historical profiles are
not rewritten or repinned. Both optional town/trip policies default off.

## Class/family preference catalogue (#403)

| Name | Default | Unit | Range | Source |
| --- | ---: | --- | --- | --- |
| `attack_preference_warrior_melee_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_warrior_projectile_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_warrior_thrown_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_warrior_spell_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_warrior_device_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_warrior_activation_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_mage_melee_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_mage_projectile_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_mage_thrown_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_mage_spell_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_mage_device_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_mage_activation_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_druid_melee_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_druid_projectile_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_druid_thrown_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_druid_spell_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_druid_device_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_druid_activation_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_priest_melee_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_priest_projectile_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_priest_thrown_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_priest_spell_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_priest_device_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_priest_activation_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_necromancer_melee_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_necromancer_projectile_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_necromancer_thrown_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_necromancer_spell_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_necromancer_device_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_necromancer_activation_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_paladin_melee_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_paladin_projectile_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_paladin_thrown_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_paladin_spell_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_paladin_device_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_paladin_activation_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_rogue_melee_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_rogue_projectile_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_rogue_thrown_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_rogue_spell_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_rogue_device_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_rogue_activation_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_ranger_melee_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_ranger_projectile_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_ranger_thrown_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_ranger_spell_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_ranger_device_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_ranger_activation_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_blackguard_melee_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_blackguard_projectile_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_blackguard_thrown_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_blackguard_spell_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_blackguard_device_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |
| `attack_preference_blackguard_activation_permille` | 1000 | utility_permille | 500–2000 | `borg_fight_attack.rs:4575` (#403 ranking seam) |

## Speed for a dangerous fight (#469)

Owner, 2026-11-17: when the danger is very high and the Borg fights rather
than retreats, drink a Potion of Speed. `borg_defend_aux_speed` drinks only
when being fast would bring the danger under a fraction of avoidance, so it
skips exactly the fights speed cannot make safe. In `borg_attack`, once a
positive best attack other than waiting is chosen (the Borg has committed to
fighting this turn: `borg_caution` took no action), the Borg drinks a carried
Potion of Speed first when it is in the dungeon, not already fast, and the
danger where it stands from the monsters that can move (`borg_danger_one_kill`
summed over every monster without NEVER_MOVE, `defend_danger_horizon`) is
above avoidance x value / 10. Never-moving monsters (mushroom patches, floating
eyes) are left out: the Borg can step away, and in the first 180-start trial
their spores or gaze pushed the danger past every threshold tried. The note is `# Speed for a dangerous fight (danger X of
avoidance Y)`; the attack follows next turn. The potion is `TIMED_INC:FAST`,
20+2d10 turns, +10 speed (`object.txt`, Potion of Speed).

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `attack_speed_fight_danger_tenths` | 0 (off) | tenths | 0–1000 | `borg_fight_attack.rs:7411` |

## C Borg dive gates (#768)

`prepared_clevel_depth_margin` is the main dive-speed control. Below
character level 50, static preparedness requires maximum CL ≥ DL − margin.
Positive values let the Borg qualify for deeper levels. The check follows
restock and applies even with `borg_plays_risky` on. At CL50 it stops
applying. `borg-prepared.c:borg_prepared:560-562` at `574b618c`.

The shipped DL2 minimum is one character level above the class's mixed
exploration cap. DL3 and DL5 have separate class-specific minimums. The
DL5 minimum applies while the Borg is already in the dungeon (#1217).
The shipped DL2, DL3 and DL5 maximum-HP minimums are zero. The CL and HP
checks skip risky play. From DL3 the Borg also needs two CLW, CSW or CCW
potions in total below CL30, including in risky play. Recall is required
from DL5.
The DL2 CL check applies to proposals for DL2. The other shallow checks
still apply at later depths that reach their code. The inherited shallow
checks are from
`borg-prepared.c:borg_prepared_aux:82-200` at `574b618c`.

The offset check starts at DL10, after the light and escape checks. For
Mage and Necromancer, it applies through CL28, including checks for depths
past DL19. For the other classes, it applies through DL19. The DL21 class
gate has its own offset and inclusive CL bounds. Above their DL21 upper CL
bound, Mage and Necromancer require DL ≤ 30 + 2 × (CL − 40) from CL41 through CL46.
DL34 adds a minimum of CL42. `borg-prepared.c:borg_prepared_aux:221-253`
and `304-377` at `574b618c`.

| Class | Mixed exploration cap | DL2 min CL / HP | DL3–4 min CL / HP | DL5–9 min CL / HP | DL10 offset | DL21 offset / min CL / max CL |
|---|---:|---:|---:|---:|---:|---:|
| Warrior | 5 | 6 / 0 | 7 / 0 | 8 / 0 | −4 | +7 / 0 / 40 |
| Mage | 8 | 9 / 0 | 11 / 0 | 13 / 0 | +5 | +10 / 0 / 40 |
| Druid | 7 | 8 / 0 | 10 / 0 | 12 / 0 | 0 | +15 / 0 / 48 |
| Priest | 9 | 10 / 0 | 12 / 0 | 14 / 0 | 0 | +15 / 0 / 48 |
| Necromancer | 9 | 10 / 0 | 13 / 0 | 14 / 0 | +5 | +10 / 0 / 40 |
| Paladin | 8 | 9 / 0 | 10 / 0 | 12 / 0 | 0 | +9 / 0 / 42 |
| Rogue | 6 | 7 / 0 | 8 / 0 | 10 / 0 | 0 | +12 / 0 / 45 |
| Ranger | 7 | 8 / 0 | 9 / 0 | 11 / 0 | 0 | +10 / 0 / 43 |
| Blackguard | 6 | 7 / 0 | 9 / 0 | 10 / 0 | −4 | +7 / 0 / 40 |

The compiled defaults preserve older profiles, including an off-by-default
DL2 CL gate. The shipped DL21 offsets and upper CL bounds are two levels
higher than the inherited values. Ranger uses the same rule below CL29.
The class sections in `harness/pborg.yaml` supply the class
values folded as `borg_param_<name>__<class>` in `harness/borg.txt`.
Set that class-specific key to sweep a threshold in the zoo.
`borg_no_deeper` still provides an explicit depth limit (the `borg_plan`
overlay was retired with the plans, #1339). Profiles with the
retired #693 settings load with a warning and use these checks.

| Parameter | Compiled default | Unit | Range | Source |
|---|---|---|---|---|
| `prepared_clevel_depth_margin` | 0 | levels | -50–50 | `borg_prepared.rs:931` |
| `prepared_recall_depth` | 5 | depth | 0–127 | `borg_prepared.rs:240` |
| `prepared_dl2_min_clevel` | 0 | level | 0–50 | `borg_prepared.rs:277` |
| `prepared_dl2_min_hp` | 30 | hp | 0–10000 | `borg_prepared.rs:269` |
| `prepared_dl34_min_hp` | By class | hp | 0–10000 | `borg_prepared.rs:293` |
| `prepared_dl34_min_clevel` | By class | level | 0–50 | `borg_prepared.rs:297` |
| `prepared_cure_min` | 2 | potions | 0–99 | `borg_prepared.rs:305` |
| `prepared_cure_until_clevel` | 30 | level | 0–50 | `borg_prepared.rs:306` |
| `prepared_dl59_min_hp` | By class | hp | 0–10000 | `borg_prepared.rs:321` |
| `prepared_dl59_min_clevel` | By class | level | 0–50 | `borg_prepared.rs:325` |
| `prepared_mid_clevel_offset` | By class | levels | -50–50 | `borg_prepared.rs:410` |
| `prepared_mid_max_depth` | 19 | depth | 0–127 | `borg_prepared.rs:408` |
| `prepared_mid_caster_max_clevel` | 28 | level | 0–50 | `borg_prepared.rs:406` |
| `prepared_deep_clevel_offset` | By class | levels | -50–50 | `borg_prepared.rs:510` |
| `prepared_deep_min_clevel` | By class | level | 0–50 | `borg_prepared.rs:511` |
| `prepared_deep_max_clevel` | By class | level | 0–50 | `borg_prepared.rs:509` |
| `prepared_deep_caster_ramp_max_clevel` | 44 | level | 0–50 | `borg_prepared.rs:517` |
| `prepared_deep_caster_ramp_base_depth` | 30 | depth | 0–127 | `borg_prepared.rs:518` |
| `prepared_deep_caster_ramp_depth_per_level` | 2 | levels | 0–127 | `borg_prepared.rs:519` |
| `prepared_dl34_plus_min_clevel` | 40 | level | 0–50 | `borg_prepared.rs:577` |

### Configurable preparedness and restock bands (#1283)

The approved stricter values are unmeasured hypotheses about readiness.
The smoke suite reached DL2. The paired DL21+ comparison requested in
[#1283](https://github.com/diegoami/borg-reborn-rs/issues/1283) remains open.

The shared values are in [`harness/pborg.yaml`](../harness/pborg.yaml).
Append `__<class>` to a key to override it for a class. For example,
`borg_param_prepared_dl20_min_depth__paladin = 18` moves the Paladin's
Free Action requirement to DL18. Every other class uses DL19. A band's
`min_depth` is inclusive, and earlier bands remain in force at later depths.
A cure or Hold Life check with an `until_clevel` applies below that level.

| Check | Depth | Shipped requirement |
|---|---:|---|
| Preparedness | 10 | Light radius 2 (Necromancer 0), 3 teleport or staff escapes, 3 CCW below CL30, and See Invisible, Detect Invisible or telepathy |
| Preparedness | 19 | Free Action |
| Preparedness | 21 | Fire resistance, 2 of acid/cold/lightning resistance, STR/spell stat/DEX/CON ≥ 9, and the class-level rules above |
| Preparedness | 26 | Swap-aware cold, lightning and acid resistance, 8 teleport or staff escapes, and 12 CSW/CCW below CL30 |
| Preparedness | 34 | CL42 |
| Preparedness | 39 | Poison and confusion resistance plus STR/spell stat/DEX/CON ≥ 16 |
| Preparedness | 46 | Speed 117, 2 Healing or 1 *Healing*, 550 max HP in ordinary play, STR 18/40, DEX and CON 18/60, spell stat 18/100, Hold Life below CL50 |
| Preparedness | 56 | 3 Healing or 2 *Healing*, blindness resistance, and telepathy |
| Preparedness | 60, 81 | Speed 122 and chaos/disenchantment resistance from DL60, then speed 132 from DL81 |
| Endgame stock | 82 | 12 *Healing*/Life in either home or pack, 35 across both after visiting DL97, and collect reserves from home after visiting DL99 |
| Auxiliary Morgoth kit | 100 | 15 Restore Mana above 100 max SP, 5 Healing, 15 *Healing*/Life, and 10 speed potions before defeating Morgoth |
| Restock | 20 | 5 teleport or staff escapes and 5 CSW/CCW below CL30 |
| Restock | 36 | 3 Teleport or Teleport Level escapes |
| Restock | 65 | 2 across Healing, Rod of Healing and *Healing* |
| Restock | 100 | 17 *Healing* during the first 10 turns |

The shallower supply floors are also configurable. The preparedness defaults
are radius 1 and 5 food, 5 fuel at DL2+ without light, and 1 Recall where
`prepared_recall_depth` applies. Restock checks radius 1, fuel when dark, 3
food from DL2, 1 Phase Door and 1 cure below CL30 from DL6, and from DL10
radius 2 (Necromancer 0), 2 cures below CL30 and 2 teleport or staff escapes.

The live static entry point evaluates auxiliary preparedness bands only
through DL99, as it did before #1283. The default Morgoth inventory band
is retained in that helper. The live DL100 restock and endgame checks
still run on their existing paths.

| Parameter | Compiled default | Shipped value | Unit | Range | Source |
|---|---|---|---|---|---|
| `prepared_dl10_min_light_radius` | 2 (Necromancer 0) | 2 (Necromancer 0) | radius | 0–99 | `borg_prepared.rs:412` |
| `prepared_dl10_min_teleports` | 2 | 1 | count | 0–999 | `borg_prepared.rs:421` |
| `prepared_dl10_cure_critical_until_clevel` | 30 | 30 | level | 0–50 | `borg_prepared.rs:418` |
| `prepared_dl10_min_cure_critical` | 3 | 3 | count | 0–999 | `borg_prepared.rs:420` |
| `prepared_dl10_min_see_invisible_detection_or_esp` | 1 | 1 | flag | 0–1 | `borg_prepared.rs:430` |
| `prepared_dl10_min_depth` | 10 | 10 | depth | 0–127 | `borg_prepared.rs:397` |
| `prepared_dl20_min_free_action` | 1 | 1 | flag | 0–1 | `borg_prepared.rs:441` |
| `prepared_dl20_min_depth` | 20 | 19 | depth | 0–127 | `borg_prepared.rs:438` |
| `prepared_dl21_min_resist_fire` | 1 | 1 | flag | 0–1 | `borg_prepared.rs:461` |
| `prepared_dl21_min_strength` | 7 | 9 | stat | 0–118 | `borg_prepared.rs:476` |
| `prepared_dl21_min_spell_stat` | 7 | 9 | stat | 0–118 | `borg_prepared.rs:485` |
| `prepared_dl21_min_dexterity` | 7 | 9 | stat | 0–118 | `borg_prepared.rs:493` |
| `prepared_dl21_min_constitution` | 7 | 9 | stat | 0–118 | `borg_prepared.rs:500` |
| `prepared_dl21_min_basic_resists` | 2 | 1 | count | 0–3 | `borg_prepared.rs:468` |
| `prepared_dl21_min_depth` | 21 | 21 | depth | 0–127 | `borg_prepared.rs:449` |
| `prepared_dl26_min_resist_cold` | 1 | 0 | flag | 0–1 | `borg_prepared.rs:533` |
| `prepared_dl26_min_resist_electricity` | 1 | 0 | flag | 0–1 | `borg_prepared.rs:540` |
| `prepared_dl26_min_resist_acid` | 1 | 0 | flag | 0–1 | `borg_prepared.rs:547` |
| `prepared_dl26_min_basic_resists` | 0 | 2 | count | 0–3 | `borg_prepared.rs:540` |
| `prepared_dl26_min_teleports` | 6 | 2 | count | 0–999 | `borg_prepared.rs:556` |
| `prepared_dl26_cure_serious_or_critical_until_clevel` | 30 | 30 | level | 0–50 | `borg_prepared.rs:564` |
| `prepared_dl26_min_cure_serious_or_critical` | 10 | 8 | count | 0–999 | `borg_prepared.rs:566` |
| `prepared_dl26_min_depth` | 26 | 26 | depth | 0–127 | `borg_prepared.rs:530` |
| `prepared_dl34_min_depth` | 34 | 34 | depth | 0–127 | `borg_prepared.rs:575` |
| `prepared_dl40_min_resist_poison` | 1 | 1 | flag | 0–1 | `borg_prepared.rs:586` |
| `prepared_dl40_min_resist_confusion` | 1 | 1 | flag | 0–1 | `borg_prepared.rs:593` |
| `prepared_dl40_min_strength` | 16 | 16 | stat | 0–118 | `borg_prepared.rs:601` |
| `prepared_dl40_min_spell_stat` | 16 | 16 | stat | 0–118 | `borg_prepared.rs:610` |
| `prepared_dl40_min_dexterity` | 16 | 16 | stat | 0–118 | `borg_prepared.rs:618` |
| `prepared_dl40_min_constitution` | 16 | 16 | stat | 0–118 | `borg_prepared.rs:625` |
| `prepared_dl40_min_depth` | 40 | 39 | depth | 0–127 | `borg_prepared.rs:450` |
| `prepared_dl46_min_speed` | 115 | 117 | speed | 0–255 | `borg_prepared.rs:636` |
| `prepared_dl46_min_star_heal` | 1 | 1 | count | 0–999 | `borg_prepared.rs:644` |
| `prepared_dl46_min_heal` | 1 | 2 | count | 0–999 | `borg_prepared.rs:646` |
| `prepared_dl46_min_strength` | 58 | 58 | stat | 0–118 | `borg_prepared.rs:666` |
| `prepared_dl46_min_spell_stat` | 118 | 118 | stat | 0–118 | `borg_prepared.rs:675` |
| `prepared_dl46_min_dexterity` | 78 | 78 | stat | 0–118 | `borg_prepared.rs:683` |
| `prepared_dl46_min_constitution` | 78 | 78 | stat | 0–118 | `borg_prepared.rs:690` |
| `prepared_dl46_hold_life_until_clevel` | 50 | 50 | level | 0–50 | `borg_prepared.rs:698` |
| `prepared_dl46_min_hold_life` | 1 | 1 | flag | 0–1 | `borg_prepared.rs:700` |
| `prepared_dl46_min_max_hp` | 500 | 550 | hp | 0–10000 | `borg_prepared.rs:656` |
| `prepared_dl46_min_depth` | 46 | 46 | depth | 0–127 | `borg_prepared.rs:451` |
| `prepared_dl56_min_star_heal` | 1 | 2 | count | 0–999 | `borg_prepared.rs:711` |
| `prepared_dl56_min_heal` | 2 | 3 | count | 0–999 | `borg_prepared.rs:713` |
| `prepared_dl56_min_resist_blindness` | 1 | 1 | flag | 0–1 | `borg_prepared.rs:723` |
| `prepared_dl56_min_esp` | 1 | 1 | flag | 0–1 | `borg_prepared.rs:731` |
| `prepared_dl56_min_depth` | 56 | 56 | depth | 0–127 | `borg_prepared.rs:709` |
| `prepared_dl60_min_speed` | 120 | 122 | speed | 0–255 | `borg_prepared.rs:739` |
| `prepared_dl60_min_resist_chaos` | 1 | 1 | flag | 0–1 | `borg_prepared.rs:748` |
| `prepared_dl60_min_resist_disenchantment` | 1 | 1 | flag | 0–1 | `borg_prepared.rs:755` |
| `prepared_dl60_min_depth` | 60 | 60 | depth | 0–127 | `borg_prepared.rs:736` |
| `prepared_dl81_min_speed` | 130 | 132 | speed | 0–255 | `borg_prepared.rs:766` |
| `prepared_dl81_min_depth` | 81 | 81 | depth | 0–127 | `borg_prepared.rs:763` |
| `prepared_dl100_min_depth` | 100 | 100 | depth | 0–127 | `borg_prepared.rs:774` |
| `prepared_dl100_restore_mana_above_sp` | 100 | 100 | sp | 0–10000 | `borg_prepared.rs:776` |
| `prepared_dl100_min_restore_mana` | 15 | 15 | count | 0–999 | `borg_prepared.rs:778` |
| `prepared_dl100_min_healing_potions` | 5 | 5 | count | 0–999 | `borg_prepared.rs:786` |
| `prepared_dl100_min_star_heal_or_life` | 15 | 15 | count | 0–999 | `borg_prepared.rs:793` |
| `prepared_dl100_min_speed_potions` | 10 | 10 | count | 0–999 | `borg_prepared.rs:800` |
| `restock_light_turns` | 250 | 250 | fuel turns | 0–100000 | `borg_prepared.rs:1122` |
| `restock_dl1_min_light_radius` | 1 | 1 | radius | 0–99 | `borg_prepared.rs:1150` |
| `restock_dl1_min_fuel` | 1 | 1 | count | 0–999 | `borg_prepared.rs:1160` |
| `restock_dl2_min_fuel` | 2 | 2 | count | 0–999 | `borg_prepared.rs:1175` |
| `restock_dl2_min_food` | 3 | 3 | count | 0–999 | `borg_prepared.rs:1163` |
| `restock_dl2_min_depth` | 2 | 2 | depth | 0–127 | `borg_prepared.rs:1168` |
| `restock_dl6_min_phase_door` | 1 | 0 (#1606) | count | 0–999 | `borg_prepared.rs:1175` |
| `restock_dl6_cures_until_clevel` | 30 | 30 | level | 0–50 | `borg_prepared.rs:1160` |
| `restock_dl6_min_cures` | 1 | 1 | count | 0–999 | `borg_prepared.rs:1162` |
| `restock_dl6_min_depth` | 6 | 6 | depth | 0–127 | `borg_prepared.rs:1191` |
| `restock_dl10_min_light_radius` | 2 (Necromancer 0) | 2 (Necromancer 0) | radius | 0–99 | `borg_prepared.rs:1179` |
| `restock_dl10_cures_until_clevel` | 30 | 30 | level | 0–50 | `borg_prepared.rs:1199` |
| `restock_dl10_min_cures` | 2 | 2 | count | 0–999 | `borg_prepared.rs:1201` |
| `restock_dl10_min_teleports` | 2 | 1 | count | 0–999 | `borg_prepared.rs:1217` |
| `restock_dl10_min_depth` | 10 | 10 | depth | 0–127 | `borg_prepared.rs:1171` |
| `restock_dl20_cure_serious_or_critical_until_clevel` | 30 | 30 | level | 0–50 | `borg_prepared.rs:1246` |
| `restock_dl20_min_cure_serious_or_critical` | 4 | 5 | count | 0–999 | `borg_prepared.rs:1248` |
| `restock_dl20_min_teleports` | 4 | 2 | count | 0–999 | `borg_prepared.rs:1261` |
| `restock_dl20_min_depth` | 20 | 20 | depth | 0–127 | `borg_prepared.rs:1244` |
| `restock_dl36_min_teleport_or_teleport_level` | 2 | 2 | count | 0–999 | `borg_prepared.rs:1158` |
| `restock_dl36_min_depth` | 36 | 36 | depth | 0–127 | `borg_prepared.rs:1155` |
| `restock_dl65_min_healing` | 1 | 2 | count | 0–999 | `borg_prepared.rs:1169` |
| `restock_dl65_min_depth` | 65 | 65 | depth | 0–127 | `borg_prepared.rs:1166` |
| `restock_dl100_arrival_turns` | 10 | 10 | turns | 0–10000 | `borg_prepared.rs:1180` |
| `restock_dl100_min_star_heal` | 15 | 17 | count | 0–999 | `borg_prepared.rs:1182` |
| `restock_dl100_min_depth` | 100 | 100 | depth | 0–127 | `borg_prepared.rs:1177` |
| `prepared_endgame_stock_min_depth` | 82 | 82 | depth | 0–127 | `borg_prepared.rs:968` |
| `prepared_endgame_min_home_or_pack_heals` | 10 | 12 | count | 0–999 | `borg_prepared.rs:969` |
| `prepared_endgame_total_heals_min_max_depth` | 97 | 97 | depth | 0–127 | `borg_prepared.rs:990` |
| `prepared_endgame_min_total_heals` | 30 | 35 | count | 0–999 | `borg_prepared.rs:1004` |
| `prepared_endgame_collect_heals_min_max_depth` | 99 | 99 | depth | 0–127 | `borg_prepared.rs:936` |
| `prepared_early_min_light_radius` | 1 | 1 | radius | 0–99 | `borg_prepared.rs:239` |
| `prepared_early_min_food` | 5 | 5 | count | 0–999 | `borg_prepared.rs:259` |
| `prepared_early_min_recall` | 1 | 1 | count | 0–999 | `borg_prepared.rs:243` |
| `prepared_early_min_fuel` | 5 | 5 | count | 0–999 | `borg_prepared.rs:260` |

## Fox Form's study rating (#694)

The registry now holds **2212** parameters (2211 on main before it; one added).

`magic_fox_form_study_rating` (compiled and shipped 0 = C's rating 5): above 0,
the rating Fox Form is studied by (`borg_magic::study_rating`). C's 5 is below
the 50 a spell needs unless the Borg is bored, so a Druid learns it once bored;
100 puts it above Detect Life and Stinking Cloud (95), learned first. On 6
Druid starts (100k turns) first cost levels: sum of max CL 45 → 33, one death.

## Cornered: attack at range before the boost (#719)

The registry now holds **2222** parameters (2221 on main before it; one added).

Owner (2026-11-20): "if I am cornered I should throw missile and then boost
myself". `cornered_boost` (#504) runs in `borg_caution`, before
`borg_attack`, so a cornered Borg always buffs first.

`caution_cornered_throw_first` (compiled 0, shipped 1, owner 2026-11-20):
- **1:** in the cornered boost, while no monster is adjacent and an attack
  from range would do damage (the attack planner's dry run,
  `borg_attack_estimate`, with the Borg's random numbers and the waiting flag
  restored), the Borg attacks first. It buffs once a monster is next to it,
  or when nothing reaches.
- **2:** the same for the hard breeder fight's boost. (The Phase Door rule's
  boost is reached only after its own `borg_attack` found nothing to do, so
  there mode 2 adds nothing: that site already attacks first.)

**Local check** (100,000 turns, main 2026-11-20):

| starts | mode | deaths | sum of max CL | sum of max DL | games as mode 0 | throws before the boost |
|---|---|---:|---:|---:|---:|---:|
| classes-18 | 0 | 0 | 109 | 40 | – | – |
| classes-18 | 1, 2 | 0 | 109 | 40 | 18 / 18 | 0 |
| classes-1800 starts 1–90 | 0 | 4 | 517 | 206 | – | – |
| classes-1800 starts 1–90 | 2 | 4 | 518 | 206 | 89 / 90 | 4 (two Blackguard games, one Druid) |

**The shipped mode 1** (classes-1800 starts 1–90, 100k, rebuilt on main
2026-11-20 after merging it): it never acts. Modes 0 and 1 play 90/90
identical games (5 deaths, sum of CL 544, DL 213). The 4 actions of mode 2
above were all at the cornered boost, on the earlier main.

The rule is rarely reached: when the Borg is cornered (a known monster
within 2 grids), the monster is almost always already adjacent. A first
version that didn't restore the dry run's random numbers changed games where
the rule never acted; the restore fixed it (18/18 identical).

## The wait for Word of Recall on a scary level (#754)

The registry now holds **2234** parameters (2232 on main before it; two added).
In the Ranger analysis (borg-zoo#488) two games read Word of Recall on DL1 and
then had the note "Scary guy on level, no escape: standing and fighting".
That is #530's stand: a Recall that is already counting down doesn't count as
an escape. One of the games (432972050) then explored while it waited and walked
back into the cutpurse.

- **`caution_recall_pending_escape`** (flag, compiled and shipped 0): 1 = a
  Recall already counting down (`goal.recalling`) counts as an escape in
  `apply_scary_stand`, so a scary level keeps its flight. #603's gates
  (`recall_restricts`) still hold the flee flows and the down stairs, but an
  up staircase the Borg walks onto is still taken (`choose_stairs`, "Take
  stairs up"). On DL1 that is town, where the pending Recall fires and takes
  the Borg back to its maximum depth (review of #762).
- **`caution_recall_wait_no_explore`** (flag, compiled and shipped 0): 1 =
  while Recall counts down in the dungeon, `borg_think_dungeon` stops before
  its "Explore the dungeon" block, and the think ends there. That block
  covers vaults, far kills, items and veins (250), and `borg_flow_dark`. What
  follows it is skipped too: `borg_leave_level`, the shops, and C's own late
  "Wait for recall", which this wait replaces. The Borg waits where it
  stands. It rests for Recall (`caution_recall_rest_turns`, like caution's
  own site) only when `borg_check_rest` allows it there and `borg_danger` is
  0 (#567's hold first). Otherwise it stays still one turn and keeps #567's
  watch current (review of #762). Everything above the hook still runs:
  caution, attack, recovery, the #603 flight and leave under
  `caution_recall_wait_as_usual`, and the near kill and item flows.

**DL1 for `caution_recall_wait_as_usual`** (the issue's third question): not
extended. On DL1 the up staircase leads to town, where the Recall then fires
and takes the Borg back down to its maximum depth. Only the down staircase
would be safe, which would need a DL1 rule of its own (down stairs only).

**Local check** (100,000 turns; literal seeds 1–18, Human 1–9 and Half-Elf
10–18, classes 0–8 in turn, which is not the zoo's `classes-18` seed set; plus
the two Ranger starts 432972050 Half-Elf and 2049259432 Gnome; the first
version of the switches, before the review's `borg_check_rest` gate):

| arm | deaths | sum of max CL | sum of max DL | games as off | "not exploring" notes |
|---|---:|---:|---:|---:|---:|
| off | 1 | 122 | 44 | – | 0 |
| pending escape | 1 | 124 | 44 | 18 / 20 | 0 |
| no explore | 1 | 123 | 45 | 14 / 20 | 89 |
| both | 1 | 124 | 46 | 13 / 20 | 93 |

**After the review's gate** (same starts; the switches as merged):

| arm | deaths | sum of max CL | sum of max DL | games as off | rests / stays still |
|---|---:|---:|---:|---:|---:|
| off | 1 | 122 | 44 | – | – |
| pending escape | 1 | 124 | 44 | 18 / 20 | – |
| no explore | 1 | 123 | 45 | 13 / 20 | 0 / 104 |
| both | 1 | 124 | 46 | 12 / 20 | 0 / 108 |

In practice the wait only stays still. Caution's own rest for Recall
(`borg_caution`, earlier in the think) already rests whenever
`borg_check_rest` passes, so the wait's rest is left for the rare states
caution's site skips (`BI_ISHUNGRY` with food left).

- **The death is Fang (2049259432) in every arm.** At CL1 with 13 HP, Fang is
  adjacent and twice as fast, and the Borg has no escape left. The switches
  change only the note.
- **432972050 no longer dies on main** (it did on fde8025a).
- **With both switches off,** smoke-borg-rs is 3/3 identical.

| name | default | unit | range | cited |
|---|---:|---|---|---|
| `caution_recall_pending_escape` | 0 | flag | 0–1 | `borg_caution.rs:6307` |
| `caution_recall_wait_no_explore` | 0 | flag | 0–1 | `borg_caution.rs:6556` |

## Attack categories and winning fights (#760, #759)

These independent switches compile to **0** and ship **1** by the owner's
2026-11-20 adoption decision. Their enabled
behavior and class ranges are hypotheses pending the paired validation;
no improvement is claimed from implementing the policy.

| Parameter | Compiled / shipped | Meaning |
| --- | --- | --- |
| `attack_on_sight` | 0 / 1 | Give an active attack category priority before flight, and exclude that monster from scare classification. |
| `caution_winning_fight` | 0 / 1 | Attack while turns to kill all attackers are strictly fewer than turns to die; otherwise use ordinary caution. |

`harness/scary_monsters.txt` remains the common database. Its new form is
`monster | level | class exceptions | attack[,breeders] | reason`.
Scare, ignore and attack entries replace/remove only their own kind. An
attack entry requires a reason; `monster | none | | attack` removes it.
The existing class interpolation and explicit class ceilings apply.
The new entries use CL50 for all classes, an unmeasured range rather than
an inferred class-specific cutoff. The reasons are `fast-fragile` (wild
cat, crow) and `breeder` (giant white mouse, giant white louse, giant fruit
fly, white/green worm masses). The file cites the engine data, including
MULTIPLY inherited from the insect base. Breeder entries defer to the
existing stand/stoppable-colony policy; a lost colony is still fled.
Spiders and crow of Durthang are deferred: groups, poison and WOUND need
separate evidence. This does not implement the YAML migration of #678.

The fight rung runs before light/countdown and depth-return flight rungs,
so they cannot preempt a winning fight. The focused planner considers every
native attack kind against the chosen
observed target, retaining availability and projection checks. Both the category and
winning-fight policies maximize expected damage across families. The requested
missile, spell/device, throw, melee ordering breaks damage ties; it never
puts a weak projectile ahead of a stronger available attack.
`caution_winning_fight=2` is a diagnostic logging mode: it evaluates the
original control fights without taking the priority attack. Its key/state
neutrality must be checked; it is not a measurement arm.
`caution_winning_fight_margin_percent` (#992) is compiled and shipped 0.
Above 0, the race-certified priority attack needs strictly more than the
configured percentage of current HP left after expected damage. A rejection
yields to ordinary caution. Attack on sight, the lone-target attack, and the
Phase Door caller of the race keep their own rules. Mode 2 reports a trial
rejection alongside the original verdict. An isolated trial at 20% is a
hypothesis motivated by the Elf Paladin 1194051723 and Human Priest
1512540769 fights with Fang.
The ordinary attack preference weights are utility, not damage, and are
not used to certify a win. The dry run restores Borg RNG and temporary
simulation/target state before any real action.

The fight comparison retains exact HP/max HP from the same permitted
`set_health` observation, with no additional engine read. The health-bar
`kill.power` has already applied injury and can round down; it is not used
to certify a win. A monster at zero HP still needs one damage point
(`mon-util.c:1300`); the comparison therefore uses observed HP plus one.
Regeneration is charged at its continuous mean from the start of the fight
(`mon-move.c:1842-1853`), conservatively. Overkill is capped before hit
probability, so it cannot erase the chance of missing a finishing hit. Melee and missile
hit chances come from `player-attack.c:196-219` at `574b618c`; throws use
that file's throwing damage/hit mechanics. Critical bonuses are omitted.
The model reads the player's own computed `num_blows` (hundredths),
`num_shots` (tenths), and displayed speed through the engine boundary
(`player-attack.c:991-1021,1087`). It converts per-hit damage to a normal
100-energy Borg turn. A finite arrow stack pays for individual fractional
shots, not that many whole turns of fire. Fixed-blow weapon spells use a
guaranteed one-blow lower bound; unmodelled projections/self-costs cannot
certify a win. The early priority action still decrements `no_retreat`.

Mana, ammunition, thrown stack sizes and device uses are finite; after a
finite primary the estimate uses the available unlimited fallback. Uses
are consumed as whole actions across foes, with a shared mana budget.
The incoming sum is retained throughout the fight as foes die. Observed
monster Haste is added to base speed; Slow is not credited as persisting
throughout a forecast. The focused executor preserves the native free
fox-to-normal revert before melee and recomputes the plan before attacking. Plain HURT
blows use their dice mean, hit chance and monster/player energy ratio;
armor's damage reduction is omitted conservatively. Unmodelled status or
spell contributions prevent a winning certificate; native fear scores are
not quantities of HP and are not included in that race. Poison, bleeding,
confused commands, an attacker without a current observable target, unknown HP or an unmodelled damage projection cannot
certify a winning fight. These bounds can decline a fight that is actually
winnable; they are not a proof against a run of misses.

Validation starts from clean `08f94e1fed0b80fd854584d893209983079157ea`,
borg-rs core, shipped settings. All six owner-specified deaths reproduced
with the supplied off arm's exact key streams before implementation.
Named-case validation is complete; canonical details are
[borg-cemetery PR #88](https://github.com/diegoami/borg-cemetery/pull/88),
`studies/reborn-flight-fights-20261120/local-cases.md`. The seven selected
starts were replayed with individual switches/combinations. The corrected
all-three specimen reaches 100k in six; 1976035382 still dies. The Rogue
control was already alive. These are case
checks, not a population improvement claim. Non-acting mode 2 preserves
control keys/states on all seven and evaluates the original 425904011
finishing opportunity as winning (1.044 turns versus about 1.064).
Population measurement is [borg-zoo #511](https://github.com/diegoami/borg-zoo/issues/511),
whose initial pilot ran on `78b8f297`. Owner 2026-11-20: local builds/smoke/named replays only;
no local population arms. The source tree does not own gameplay dossiers.


The first zoo pilot on `78b8f297` found no survival-leading arm and exposed
an attack selector defect. Expected damage now sorts before attack family;
family preference resolves ties, covered by an oil/pebble regression test.
The corrected all-switch specimen is `5acb8104`, including possible-wake
Recall. Its local checks reach the cap in six of seven named starts;
1976035382 still dies. Full evidence and pilot investigation belong to
[Cemetery #88](https://github.com/diegoami/borg-cemetery/pull/88). The updated
specimen remains unmeasured; [Zoo #511](https://github.com/diegoami/borg-zoo/issues/511)
preserves the initial pilot provenance and pins the future specimen.


Review corrections on2379b3fb (historical; superseded by the unit separation below):

- Race time now rounds to complete commands, including the unlimited melee
  fallback and each attacker's finishing command. A shot retains its fractional
  energy duration. Booking a full melee command is conservative when an early
  kill saves unused blow energy (player-attack.c:990-1020). The earlier original
  425904011 estimate of 1.044 turns was continuous-rate arithmetic and does not
  certify a win under the corrected command model; earlier case observations
  above remain historical until the new replay ledger is published.
- Owner approved the real-threat exception: a category target remains no scare,
  but does not pre-empt ordinary caution if its awake one-turn damage reaches
  current HP, or other foes' danger exceeds today's excessive-danger threshold
  (`caution_flee_danger_hp_multiplier`, reused unchanged). A lone cat at full HP
  remains a first-sight target. Winning-fight comparison still follows a category
  refusal, so a separately certified win may attack.
- Execution restores the borrowed grid monster index. Fixed-blow weapon spells
  credit all their engine blows, sharing the HP cap before hit chance. Leap is
  only certified against an adjacent target; uncertain movement remains outside
  the forecast. Observed Haste also reaches native status/spell danger on a copy.
  Own blessed-weapon to-hit is included; monster stun is conservatively not
  assumed to persist, just as Slow is not assumed to persist.
- Category lookup already gates runtime scare suppression on the active range.
  Attack and scare rows are independent kinds; an attack-only row never creates
  a scare outside its range. `mage 3` overrides that class's ceiling rather than
  excluding every other class. Additional regressions cover these distinctions.

The shared reviewed specimen is `394f2aea1f7c218359f182b0e55a3f6ae56ddeca`,
after accepted main #768. New named-case checks reach100k in five of the
original seven all-switch lives;425 and151 still die. Both reviewer-named
pebble/oil starts reach100k, with actual spell/oil choices recorded. Full
before/after controls, all failures and old versions are in Cemetery #88's
`review-cases.md`. The original425 control-neutral diagnostic now charges two
commands at3650 and does not certify that finishing state as winning. The
future Zoo specimen is explicitly repinned after these corrections;5acb8104
is a previous unmeasured proposal. No population improvement is claimed.


Third-review units correction (#763/#764): incoming forecasts now carry
literal contact HP separately from unmodelled risks. Basic elemental blows
use their dice, actual static hit power and speed ratio, without AC or
resistance discounts (known vulnerability uses the engine4/3 factor).
Native fear scores never become HP/turn. Unknown spell/status HP makes a
fight uncertified. Recall explicitly refuses unmodelled risks without
printing a fabricated damage total; heal/scare and the other explicitly
non-damaging, non-moving spell effects do not add HP or generic fear prices.
The other-monster exception still uses today's threshold multiplier on the
other monsters' native danger sum, omitting the target and regional/map fear;
only the multiplier is shared, not the complete quantity.

The new bow finding was checked against the engine: ranged_damage does not
multiply an arrow by shooting rate (player-attack.c:554-582); the command's
energy is reduced instead (:1087). The focused value is HP per Borg turn,
not HP per arrow. An18HP arrow at3 shots/turn therefore gives54HP/turn and
kills30HP in2 arrows/2/3turn; the actual formula already books that. Tests
now exercise the real rate conversion and finite-ammo/fallback cases. Changing
to ceil(HP/rate) without duration would over-credit each arrow. Regeneration
is gated by turn%100, not by each monster attack (mon-move.c:1893-1897), so
its conversion through player energy remains unchanged. Older forecast
figures and specimen394f2aea are historical; the new specimen must be
explicitly pinned after verification. No switch is enabled for shipping.


Verified shared unit-separation specimen:
`a4e4d91546cd9a2e1b43a03c0321feaa14b9893f`, with accepted main #779.
42 new named attempts (nine explicitly named starts, repeated across flags
plus one diagnostic) have no harness failures. All-switch reaches100k in
five original lives;425 dies to Fang3621 and151 to rock lizard6299. Both
reviewer-added starts survive; Magic Missile/oil choices are in the canonical
Cemetery #88 `units-cases.md` at4672f20c. Original425's non-acting diagnostic
remains control-neutral. The sound naga calculation still gives155.61HP;
unmodelled risk is a separate refusal reason. This supersedes394f2aea as the
future Zoo proposal; the original78b8 pilot retains its own provenance.
Both implementation CI runs and the shipped-off smoke checks pass. No
population improvement or shipment is claimed; only the owner schedules
Zoo #511 and accepts re-review.

## Flight Recall survival gate (#758)

The registry now holds **2258** parameters after accepted main #768
(2256 in the parent fight branch; two Recall parameters added).

`caution_recall_survival` compiles to **0** and ships **1** by owner
decision (2026-11-20). At 1, only a
flight's Recall read is refused when modelled contact HP during the delay
reaches current HP, or a reachable spell/status contribution remains unmodelled.
Sleepers that may wake are included; unknown risk is reported separately,
not converted from a fear score into HP. The switch
does not change trip-home Recall or the handling of a pending Recall.

`caution_recall_survival_delay` is compiled/shipped **34 world ticks**,
a conservative, unmeasured horizon. The engine rolls `15 + randint0(20)`
(`effect-handler-general.c:1145` at `574b618c`) and decrements Recall in
`process_world`, once per ten game turns (`game-world.c:709-714,1080-1082`).
The guard converts world time through player/monster energy, so a hasted
Borg does not incorrectly halve the delay's total monster actions.

`caution_recall_blow_model` (#880) compiles to **0** and ships **1**
(owner, 2026-11-22: a POISON crawl and breeders must not veto Recall). At 1
the forecast prices every blow by its dice, since no status stops the Recall
countdown (`game-world.c:709-714`). A POISON blow adds the poison timer, one
HP per world tick (`game-world.c:513-515`), from the earliest tick a poisoner
can strike to the end of the delay, but no more than the timer the poisoners
can add: 5 + rlev ticks per action (`mon-blows.c:683-684`; POISONED stacks,
`player-timed.c:1059-1070`). Already poisoned, the whole delay counts (the
remaining duration is not observed); resist poison blocks it (`player_timed.txt`
POISONED `fail:2:POIS`). Only SHATTER (an earthquake, `mon-blows.c:1086-1110`)
and ranged spells stay unmodelled. A breeder's (`RF_MULTIPLY`) unmodelled risk
is waived (future-proofing: no breeder at `574b618c` has a dangerous spell or
SHATTER). Contact HP is capped at the k fastest attackers for the whole delay,
k being the neighbours of the Borg that are not known rubble or wall (8 if a reachable
attacker passes walls; `mon-move.c:1620-1632`), and a RAND_25/RAND_50 monster's
rate is scaled by its attack share, 1 − s + s·(1 − (7/8)^5) for stagger chance
s (`mon-move.c:1087-1103,1571-1632`). A hypothesis
until borg-zoo measures it (RULES 14).

Reachability uses the Borg's remembered terrain and race movement flags.
Known permanent walls block every route; other known walls and closed doors
respect pass/kill-wall and open/bash-door abilities. Unknown terrain is
allowed conservatively. Monsters occupying a route may move during the
wait. An immobile monster at range contributes only if it has a current
projectable ranged attack. Physical approach consumes time before damage
is counted. Current ranged attacks have no approach discount. A mobile caster with a
possible route also gets no approach discount: it can gain line of fire
before reaching melee. Observed Haste is included; Slow is not credited as
persisting throughout the delay.

Only literal modelled contact HP is summed over the delay. Native danger
contains fear prices and is not HP. Basic elemental blows use raw dice,
static hit power and speed; AC/resistance discounts are omitted and known
vulnerability uses the engine factor. Harmless non-damaging/non-moving spell
effects such as HEAL/SCARE do not add HP or remove melee travel time.
Unmodelled spell/status contributions refuse separately with an explicit
risk reason, never a score multiplied by time and printed as damage. This can decline a Recall
that would have succeeded through early engagement, cures, attacks or
repositioning; it does not assume those future actions will save the Borg.
No unobserved engine map or future Recall random roll is read.

On this base `borg_escape`'s “Leaving (failed to teleport)” sets flight
flags. It does not itself read Recall. Its subsequent read is the common
caution site, now routed through `borg_recall_for_flight`; the two stated
paths therefore share one survival gate. #582/#583/#754/#641 were read;
no countdown, light-wait or exploration policy from those issues is redone.

Unit checks cover world time at different player speeds, travel consuming
the whole delay, blocked/open routes and immobile contact. The seven named
before/after cases are complete at 100k engine turns. Recall-only reaches
the cap for 425904011, 1976035382 and 807683971; the other three Ranger
controls still die with this switch alone. All three switches together
historically reached the cap in six of seven on superseded specimen `5acb8104`;
1976035382 dies to a large white snake at engine turn 17873.
The Rogue control was already alive. These are selected case checks, not a population improvement claim.
Canonical results/builds/deaths are in [Cemetery #88](https://github.com/diegoami/borg-cemetery/pull/88).
Measurement is [borg-zoo #511](https://github.com/diegoami/borg-zoo/issues/511),
whose first pilot used `78b8f297`; later specimens and the default-on
adoption remain unmeasured. The current pre-adoption result below is five
of seven on `a4e4d915`, not the historical six-of-seven result. No local population comparison was started.


Owner clarification, 2026-11-20: include possible wake-up during Recall.
Seed 807683971's naga was asleep at the read at 1390, then woke and killed
the Borg at 1534. The guard therefore forecasts a reachable sleeper as
awake, using a copy of its observed record rather than mutating knowledge.
Sleep is not guaranteed to last throughout 34 world ticks. This is a
conservative bound; it can decline a Recall that would have finished before
that creature actually woke. Pending Recall is checked before forecasting,
so a read already underway is not falsely logged as a new blocked read.


Review follow-up: ranged reachability explicitly distinguishes a walking route
from a current line of fire. A projectable immobile caster must still contribute
when it has no route to melee. A new regression covers this case; the review
suggestion to drop the projectability branch would remove that exposure.
Any spell flag remains the conservative ranged proxy, not measured HP damage.
Status/spell danger remains a conservative risk estimate rather than literal
HP loss. The corrected shared fight model requires a new explicit Zoo pin.


Third-review correction: qualitative unknown risk and quantified contact HP
are separate fields and refusal reasons. A distant acolyte's HEAL/SCARE does
not give its melee blow a zero-time approach; a projectable immobile caster
with an unmodelled offensive/status spell still refuses on risk, even without
a walking route. The actual contact-path exposure is computed separately.
This deliberately conservative fallback can refuse a safe unknown case; it
is not a claim that the monster's unmodelled spell is lethal. The new shared
specimen must be explicitly repinned after named checks. No population
comparison or shipped adoption is implied.


Latest verification uses shared specimen a4e4d915:42 additional named attempts,
no harness failures, with fresh controls, all three switches individually/all,
two reviewer-named starts and the original425 diagnostic. Recall-only still
reaches100k for425,197 and807; all-switch reaches five original lives, with
Fang425 and rock-lizard151 retained as deaths. Both added starts survive;
actual Magic Missile/oil choices are retained in Cemetery #88 `units-cases.md`
at4672f20c. The naga's155.61HP exposure is preserved, while unknown spell/status
risk is qualitatively labelled. Both code-pin CI runs and3/3 off smoke pass.
The future Zoo proposal is explicitly repinned to a4e4d915 and remains
unmeasured. Earlier394/5acb proposals and78b8 pilot keep separate provenance.


Owner adoption, 2026-11-20 (#760/#759): ship `attack_on_sight=1` and
`caution_winning_fight=1`; compiled defaults remain zero. This explicitly
supersedes the earlier shipped-zero descriptions for these two switches.
The owner authorized adoption before population confirmation; it is not a
claim of measured improvement. Numerical roundoff at whole-command boundaries
is removed using a machine-epsilon error bound; finite-ammunition fallback
still books complete commands and genuine excess residuals round upward.
The conservative Recall unknown-risk policy is retained for the paired
experiments, with HP-based and qualitative refusals reported separately.


Owner decision after fourth review, 2026-11-20: retain the explicitly
conservative unknown-risk refusal and ship all three switches at1 (compiled0).
This includes reachable poison/status attacks whose total consequences are
not modelled; it means modelling uncertainty, not proven lethality. Zoo must
report quantified-HP refusals and qualitative-risk refusals separately,
including outcomes/new deaths and actual Recall initiations. The owner
adopts this policy before population confirmation; no measured benefit is
claimed. Known awake/asleep counts in notes cover all known monsters; the
reachable count is a subset. The note now states that relationship explicitly.


Default-on adoption checks use f827f844 (source e0451e3e), after accepted
main#778/#777:14 fresh named attempts, explicit off1/7 alive versus all1
5/7, no named harness failures.425Fang3621 and151rock-lizard6299 remain
deaths; the old a4 result is historical and agrees on these endpoints.
Full canonical versioned evidence is [Cemetery adopted-cases.md](https://github.com/diegoami/borg-cemetery/blob/eecd3a4345fa4abaadb59ca9ffaf17dd14983d44/studies/reborn-flight-fights-20261120/adopted-cases.md).
Both default-on smoke references were re-recorded with the repository script.
Required local Rust/vendor/citation checks pass (527 core tests,2265
parameters, zero wrong/disagreeing rows). Prepared population measurement is
[Zoo#511](https://github.com/diegoami/borg-zoo/issues/511) (five-arm ablation)
and [Zoo#528](https://github.com/diegoami/borg-zoo/issues/528) (original600,
explicit off versus shipped, nested owner-gated tiers). No Zoo dispatch or
population benefit claim; this known600 set is not independent confirmation.

## Unseen occupants inferred from a failed step (#781)

This section records 2273 parameters after synchronizing main 2b67266d
(2269 before this task; four added). Earlier section counts are historical
snapshots and are not rewritten.

The behavior switches compile off. The shipped borg-rs profile enables
200 game turns of memory, the response, and a cure threshold of 50% HP,
with up to three oil throws per grid (#802). A flow or twitch move
followed by unseen player-melee feedback and an unchanged observed position
marks its intended grid occupied. Incoming attacks alone do not locate a
source. Blind, confused and hallucinating steps supply no grid. All flow
seeds, spreads and old-flow steps refuse the remembered grid. Memory expires
in game turns, resets on a new level and clears on successful entry or a
confirmed directional oil kill. No race, HP, AC or monster index is invented.

| Parameter | Default | Range | Unit | Source | Meaning |
| --- | --- | --- | --- | --- | --- |
| `caution_unseen_bump_turns` | 0 | 0–100000 | game turns | `borg_caution.rs:11138` | #781: a queued step with unseen melee feedback and no movement marks its destination occupied for this many game turns. All flows refuse it. 0 = off. |
| `caution_unseen_bump_response` | 0 | 0–1 | flag | `borg_caution.rs:11261` | #781: after ordinary healing, defence, Recall and food, before stair walking, try one carried Detect Invisible scroll under the existing detection danger/darkness gates, bounded directional oil throws with normal fuel reserves, then Phase Door under the emergency landing test. Requires caution_unseen_bump_turns. Counts successful phases toward level escape accounting. 0 = off. |
| `caution_unseen_bump_heal_hp_percent` | 0 | 0–100 | percent | `borg_caution.rs:11253` | #781: below this HP percentage with a recent adjacent unseen bump, drink CLW, CSW, then CCW after ordinary healing/defence/Recall but before stair walking, even while fleeing. Intentionally ignores danger, including survivable-healing and no-rope-a-doping gates: regional fear does not quantify the unseen blow. Requires caution_unseen_bump_turns; independent of response. 0 = off. |
| `caution_unseen_bump_throw_tries` | 3 | 0–100 | throws per grid | `borg_caution.rs:11272` | #781: maximum queued oil attempts at one remembered bump grid before trying Phase Door. Cancels also spend an attempt; only one command is queued per response. Expiry or a confirmed kill clears that grid and its budget. 0 = phase after detection; hypothesis, not calibrated. |

Ordinary healing, defence, swaps, Recall handling and emergency food keep
priority. The bump cure and response follow those checks and precede stair
walking. Detection shares the existing See Invisible danger/darkness gates;
`borg_read_scroll` also refuses no-light, blindness, confusion and amnesia.
`detection_read` records a queued read, not an unsuccessful inventory query.
The new cure deliberately ignores both ordinary danger gates: it is an
independent experiment for regional fear without a located monster. It can
spend a potion that does not outheal actual damage; this is a stated risk,
not an assertion of safety.

Oil uses the normal fuel reserve and a direction, not a monster target. Each
queued attempt reserves one of the grid's throws, even if input is cancelled.
A pending shot survives intermediate updates until confirmed dead, resolved
by the oil-break message, cancelled, superseded or its grid expires/is entered.
A resolved miss cannot claim a later unrelated death. A kill deletes the grid
and its budget; a later new bump starts a new budget.

The Phase Door site bypasses the known-race fight/adjacency tests because
bump evidence supplies adjacency, but now keeps the ordinary emergency
landing tolerance/horizon. A successful phase increments `borg.escapes` and
cancels the old flow, as the ordinary escape call does. `caution_escape_limit`
is a threshold that starts leaving, not a hard cap prohibiting further escapes.
These settings are hypotheses for Zoo measurement. The owner chose to ship
the profile used in the #781 review trials.

Historical controls reproduce `8b21c6b94e80e969` and death at37,759. Current
main already survives after #768, so historical reconstruction is distinct
from current-main checks. Canonical prior attempts and reproduction patches
are pinned in the [Cemetery case](https://github.com/diegoami/borg-cemetery/tree/b20537c68830e415c79a8766135a1b32c7e539c2/validation/borg-reborn-rs/unseen-bump-781).
Review follow-up receipts are published with Cemetery PR #92. Those trials
did not measure a population effect.

## A teleport curse stops every teleport (#829)

One flag. Compiled 0 (the Borg plays as before); shipped 1 in `harness/borg.txt`.
A zoo comparison sets `borg_param_escape_teleport_block = 0` for its control
(see docs/PHASE-DOOR.md for where the check sits).

| Parameter | Default | Range | Unit | Source | Meaning |
| --- | --- | --- | --- | --- | --- |
| `escape_teleport_block` | 0 | 0–1 | flag | `borg_escape.rs:1822` | #829: 1 = a teleport curse stops every teleport of the player. The Borg learns it from "Your X prevents you teleporting." and "Teleportation forbidden!" (the engine's own words, whatever the item's identification state) and keeps it while the watched equipment is unchanged or until "The anti-teleportation curse is removed!"; Phase Door (every site, inside phase_door), Teleportation and Teleport Level scrolls, the staff of Teleportation, the teleport activations and the teleporting spells are then refused, so the site goes on with its next escape. A no-teleport grid is not asked for Phase Door (the engine does not stop it). 0 = as before (BI_CRSNOTEL only, at the sites that ask borg_allow_teleport). |

## Fast-fragile monsters (#842)

Owner, 2026-11-21: attack a fast, fragile monster "with all that we have got,
unless we want a phase door or a stair", and never drink a cure against it.
Nine parameters, all compiled **0** / their defaults. **Shipped** (owner,
2026-11-21, after the review of #847 and before the zoo result of borg-zoo#596):
`fast_fragile_policy = 1` and `fast_fragile_no_heal = 1`, on the named entries.
`fast_fragile_by_stats`, `fast_fragile_phase_landing` and
`fast_fragile_escape_percent` ship at their defaults (0, 0, 100). The numbers
(2 turns, 25%, 2 others, +5 speed, 100%) are hypotheses: no measurement chose
them.

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `fast_fragile_policy` | 0 | flag | 0–1 | `borg_fast_fragile.rs:47` |
| `fast_fragile_by_stats` | 0 | flag | 0–1 | `borg_fast_fragile.rs:340` |
| `fast_fragile_no_heal` | 0 | flag | 0–2 | `borg_fast_fragile.rs:540` |
| `fast_fragile_escape_percent` | 100 | percent of HP | 0–1000 | `borg_fast_fragile.rs:542` |
| `fast_fragile_phase_landing` | 0 | flag | 0–1 | `borg_fast_fragile.rs:667` |
| `fast_fragile_speed_margin` | 5 | speed points | 1–40 | `borg_fast_fragile.rs:353` |
| `fast_fragile_kill_turns` | 2 | turns | 1–10 | `borg_fast_fragile.rs:348` |
| `fast_fragile_damage_percent` | 25 | percent of HP | 1–1000 | `borg_fast_fragile.rs:349` |
| `fast_fragile_group_max` | 2 | monsters | 0–100 | `borg_fast_fragile.rs:349` |
| `fast_fragile_heal_floor` | 0 | percent of max HP | 0–100 | `borg_fast_fragile.rs:488` |
| `fast_fragile_escape_quantile` | 0 | percent | 0–100 | `borg_fast_fragile.rs:470` |
| `fast_fragile_count_dot` | 0 | flag | 0–1 | `borg_fast_fragile.rs:432` |

#926 added the last three, each 0 (today's play), none shipped:

- `fast_fragile_heal_floor`: at or below this share of the maximum HP the
  heal ban lifts, and attack on sight steps aside for a carried, *known* cure
  (after Phase Door and the stairs underfoot).
- `fast_fragile_escape_quantile`: "the next turn kills" weighs that quantile
  of the damage distribution before the Borg's next action (each blow's hit
  chance and dice; floor or ceil of the energy ratio for the number of
  actions; 100 = the maximum) instead of the mean, still against
  `fast_fragile_escape_percent` of HP. The wild cat against the Dwarf
  Necromancer 1398933929 at HP 8: mean 7.6, median 8, maximum 12; P(death)
  31.8%.
- `fast_fragile_count_dot`: adds the Borg's own poison and cut ticks
  (game-world.c:513-538) expected before its next action (10 / its energy
  world ticks). When they alone take it below 0 HP, it drinks the carried
  potion that stops them (a cut up to 20: CLW; deeper: CSW or CCW; poison:
  Neutralize Poison or CCW; both: CCW) before the attack, Phase Door and
  the stairs, and the heal ban lifts.
- #1028: "they alone take it below 0 HP" counts the world ticks of the
  coming window from the game turn and the Borg's energy (the player acts
  before the turn's tick, game-world.c:1016-1095), so it is exact, not an
  average: a hasted Borg's windows hold one tick and none in turn.

- `fast_fragile_policy=1`: a monster marked fast-fragile is attacked by the
  focused planner's best attack every turn, without attack-on-sight's
  `target damage < HP` gate (the other foes' danger test stays). When the
  expected damage of the fast-fragile monsters within two grids reaches the
  Borg's HP and the kill needs more than one more turn of its best attack,
  the turn goes to the staircase underfoot, else Phase Door (scroll, or the
  spell at `escape_last_ditch_phase_fail`); with neither, it attacks.
- `fast_fragile_by_stats=1`: besides the scary list's `fast-fragile` entries
  (crow, wild cat), a monster is marked when it is faster than the Borg by
  `fast_fragile_speed_margin` points (`forecast_monster_speed` against
  `player_combat_speed`; the engine spreads a race's speed by about a point,
  so +1 is no advantage: a small kobold was marked without a margin), its HP is at most
  `fast_fragile_kill_turns` turns of the best attack (hit chance, failure and
  the HP cap included), its expected damage per Borg turn is at least
  `fast_fragile_damage_percent` of the current HP, it moves, is not unique, is
  not a breeder (`MULTIPLY`) and has at most `fast_fragile_group_max` others of
  its race in view. A scary-list attack entry of any reason names its monster
  and overrides the stats, so a name can add or remove a monster. Each mark is
  noted with its numbers, e.g. (from a run) `# Fast-fragile (named): crow
  (speed +9 vs +0, 11 HP vs 8.9 per turn, 7.2 damage/turn = 66% of HP 11, 0
  others in view) (#842)`; monsters spread about one speed point and roll
  their HP, so the numbers are not the race's.
- **Dropped veto.** The ungated attack drops both of `category_attack_safe`'s
  tests of the target: `target damage < HP` (the point) and the veto on blows
  the core cannot model (`unknown_damage`: only HURT, ACID, ELEC, FIRE, COLD
  and NONE are modelled). A marked monster with a poison or other unmodelled
  blow (a wood spider, by stats) is attacked on a lower bound of its damage.
  The crow and wild cat are pure HURT. Read the `stats` arm with this in mind.
- The Phase Door goes through the one decision point (`phase_door`, site
  `fast-fragile`, docs/PHASE-DOOR.md): the owner's adjacent-enemy rule (#584)
  and the anti-summon delay apply. The landing test is behind
  `fast_fragile_phase_landing` (0 = skipped): at HP 3–6 against a crow every
  landing grid counts as scary (100 of 100) and the test refuses the Phase
  Door in the fights it is for. On the 8 crow cases: with the test 4 dead of
  8, without 1.
- `fast_fragile_no_heal=1`: `borg_heal` (past its confusion, blindness and
  Morgoth cases) and the outmatched heal return without a quaff while a marked
  monster is awake next to the Borg. `=2` makes the issue's one exception:
  when the next turn kills, the kill needs more than one more turn and
  neither Phase Door nor a staircase is at hand, attack-on-sight steps aside
  and a cure is allowed (a Borg with no cure attacks, as with 1).
- `fast_fragile_escape_percent`: "the next turn kills" is the expected damage
  of the marked monsters within two grids reaching this percent of the HP.
  100 is the mean; the crow's four bites spread more than that. 0 turns the
  Phase Door / stairs alternative off, so the policy only attacks.

The switches act through `attack_on_sight` (shipped 1). The zoo arms are
listed in the handover note.

## Carried fuel and spare torches (#810)

The registry holds **2302** parameters. The table gives the core fallback.
The shipped `harness/borg.txt` sets `town_light_reserve_turns = 20000`.

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `town_light_reserve_turns` | 0 | turns | 0–60000 | `borg_town_capability.rs:2336` |
| `town_lantern_upgrade_power` | 0 | power | 0–100000 | `borg_town_shadow.rs:185` |

The reserve target is the larger of the configured amount and planned
journey length. The Borg counts the equipped light and usable pack fuel.
Each torch in a stack contributes its own timeout. Oil counts toward
light when using a fuel-burning lantern. Home stock counts once carried.
The reserve skips fuel selection for characters who can see without it.

While a torch is lit, the Borg replenishes from Home or the General
Store after immediate needs and within ordinary gold, weight, and pack
limits. Additional usable light has diminishing shopping value above
the reserve and competes with other supplies. `town_light_percent`
scales the shopping value. It does not change the fuel target. Zero
restores the original shopping curve and discard policy, including its
legacy flask valuation.

The lantern bonus adds power points to the normal try-on score before
the diminishing equipment curve. It defaults to zero in the shipped
profile.

## Enchant/decurse policy (#680 / P6)

The contract and receipts below describe the original #680 extraction.
#774 preserves this implementation while reconciling accepted main `4e9af99e`
and its engine `574b618c`. The original 45-case results are historical to
`760fae80`, not proof of the synchronized candidate. The synchronized merge
is checked locally with Rust/vendor/citations, smoke and one named override
case; the broader default comparison goes to Zoo under current RULES20.

Receiving baseline: `760fae80d3daa5c007a26e10d80f0c18eb0000ca` on
`track-p`; engine `42cd156ac`, donor `8c5d000a`. This contract does not
adopt newer main, an engine update or donor v15. The source inventory’s
explicit deferrals still apply. R4 adoption remains a separate audited carry
after owner acceptance and P6 promotion.

Read the Strategy Manual ch. 6 §15 (curses), ch. 7 §9 (enchantment) and the
official command manual; checked against the receiving engine’s
`effect-handler-general.c:enchant_score:270-287`, `enchant:319-348` and
`uncurse_object:179-209` and the receiving `borg_magic.rs` availability/failure checks.
The engine’s enchant chance table, stack-resistance formula, curse strengths,
spell failure calculation and prompts are mechanics, unchanged here. The
Borg’s willingness to spend a resource at a failure rate, stack size, bonus,
launcher quality or elapsed time is policy. Defaults are inherited choices,
not measured optima or safety recommendations.

The registry exposes ten additional settings through the existing
`borg_param_<name> = <integer>` and `BORG_PARAM_<UPPERCASE_NAME>` forms,
including existing per-class forms. Environment overrides file overrides
compiled defaults; invalid bounds/names are refused. `params-core.json`
retains name/default/value/unit/bounds/origin/source and the effective profile
hash is recorded in run configuration. No shipped profile values change.

| Name | Default | Unit | Bounds | Source |
| --- | --- | --- | --- | --- |
| `decurse_spell_fail` | 40 | percent | 0–100 | `borg_item_decurse.rs:65` |
| `enchant_spell_fail` | 65 | percent | 0–100 | `borg_item_enchant.rs:172` |
| `enchant_brand_spell_fail` | 65 | percent | 0–100 | `borg_item_enchant.rs:606` |
| `enchant_plain_target` | 8 | bonus | 0–20 | `borg_item_enchant.rs:96` |
| `enchant_ammo_target` | 10 | bonus | 0–20 | `borg_item_enchant.rs:391` |
| `enchant_min_shooter_power` | 3 | multiplier | 0–10 | `borg_item_enchant.rs:389` |
| `enchant_ammo_min_quantity` | 5 | count | 1–255 | `borg_item_enchant.rs:373` |
| `enchant_brand_min_quantity` | 20 | count | 1–255 | `borg_item_enchant.rs:567` |
| `enchant_dungeon_max_turns` | 5500 | turns | 0–100000 | `borg_item_enchant.rs:639` |
| `enchant_town_max_turns` | 3501 | turns | 0–100000 | `borg_item_enchant.rs:625` |

All comparisons remain i32 except the original u8 quantity read, which is
losslessly widened to i32 before comparing the bounded quantity setting.
No narrowing/truncation is added. The `>` timer cuts retain the original
short-circuit ordering and depth predicates (`>= 1` vs `== 0`); no depth is
reclassified. The shared spell-failure setting controls both enchant
availability and the matching casts; branding and decursing keep distinct
allowances. Original resource precedence and RNG/call order remain unchanged.

Classification of the remaining literals in the two audited files:

| Literal / shape | Classification and retained meaning |
| --- | --- |
| `BORG_ENCHANT_LIMIT` | Existing user configuration; advanced armour/equipment target unchanged. Ammo retains a separate target, as before. |
| `0` / `1` presence checks, depth town/dungeon split, boolean equality | State/availability semantics, not new policy thresholds. |
| Equipment offsets `+1`, `+6`, `+12`; `-1` and slot conversions; quiver digits; selector bytes, Enter; inventory/equipment bit masks | UI/index bookkeeping, unchanged. |
| Candidate sentinels `-1`, `99`, `0`; `<`/`>` best-item tie handling | Search initialization/order, unchanged; not enchant targets. |
| Spell/activation IDs, tvals and ego/artifact identity checks | Game/resource type and identity semantics, unchanged. |
| C duplicate `TV_HELM` entry and ineffective repeated shooter comment | Inherited ordering/comment retained; no cleanup mixed into extraction. |
| Literal values in comments, licenses, tests | Documentation / test oracles, not runtime knobs. |

`borg_enchanting` still refuses blind/confused state, performs elapsed-level
checks, tries swap-armour curse removal, swap-weapon removal and general
removal in order, and only then requires town for branding, weapon-to-hit,
weapon-to-damage and armour enchantment, in that order. `start_decurse`
still tries scroll, staff, spell, star-scroll and activations in its original
order. No direct curse-strength or engine enchant-success knob is introduced.

The existing trace@2 selection `borg_enchanting` and its queued keys remain
the decision witness; adding registry entries needs no trace schema bump.
Parameters/provenance are in params-core.json, not inferred from a missing
trace selection. The registry has boundary/precedence/provenance tests, while the bounded
native override check records an actual changed command and trace; these demonstrate control, not better play. Default
compatibility and all failures/limits are recorded in the PR against exact
receiving builds. Gameplay reports stay in Cemetery, not this document.


Validation receipt for this task: [immutable Cemetery bundle](https://github.com/diegoami/borg-cemetery/tree/0529ff6f7208b197a5ee156be180395e7fbef38e/validation/borg-reborn-rs/enchant-decurse-680)
(Cemetery PR #90, pending owner review). Clean build at receiving 760fae80
versus implementation 710ba18f passes strict full45 key/message/state
comparison and all 45 complete trace@2 comparisons. A single environment
override changes a real queued command/selection; original failures and
paired-attempt accounting remain in the canonical bundle. This verifies the
named receiving baseline only. Required reconciliation with newer accepted
main is tracked separately in #774 before P6 promotion.


### Synchronized receiving baseline (#774)

Accepted main `4e9af99e` and reviewed track-p `e9670cab` merge at
`27700983` (engine `574b618c`, donor still `8c5d000a`). The subject modules
are byte-exact reviewed #680 code, and subtracting those ten registry
entries/test/prefix map recovers main's exact parser/registry. All other
runtime inputs, settings, references and commit pins preserve main.
[Local immutable receipt](https://github.com/diegoami/borg-cemetery/tree/be61aeff63f19ad275de265a1550aba5d7d392b5/validation/borg-reborn-rs/p6-main-reconciliation-774)
(Cemetery #93) covers native smoke 3/3 and one named override case. Both
sides' complete traces are retained; the new witness is at turn80689, not
the historical turn23238. No natural death occurred in these five checks.
The stdout logs remain as captured; quiet success is explained in the README.

Broader new-engine/build parity remains pending [Zoo #520](https://github.com/diegoami/borg-zoo/issues/520)
under RULES20, pilot first and further starts only after owner-gated results.
Neither local smoke nor original 760fae80 full45 is proof of that comparison.
This note does not accept the reconciliation PR or the P6 milestone.


### Final receiving candidate (#814)

Accepted main07aa4b1e plus reviewed track-p221a2504 merge at a3635ad8.
Main's resolved-settings receipt and its test, parser, settings and native
pin46978936 are preserved, alongside the reviewed ten controls. Local smoke
matches3/3; the current native witness is dungeon-limit0 at turn19991,
not the old town-limit witness. The town-limit trials at100k and300k are
retained negative controls. This is local named-case coverage, not a cohort.
Core568/4 ignored, engine93/4 skipped,2293 citations, scripts39/tools96 pass.
The new broader comparison is Zoo571, pending; old Zoo520 full45 cannot be
relabelled as new07aa4b1e proof. This status does not accept P6 or main promotion.


## Departure room, the Recall curve and surplus-first storing (#859)

The registry now holds **2357** parameters (2352 on track-p `29c44cbc` before it; five added).
Owner, 2026-11-21: a Borg with 20,000 gold did not buy a Word of Recall, so
the dive gate (`prepared_recall_depth`, DL5) held it shallow: "it seems that
purchases are stopped because of carry weight". With #711's
`town_store_only_overweight` the planner stored stacks only while the pack was
over its allowance (`BI_CARRY / 2`) and stopped as soon as it was under, so
a pack at the allowance had no room for a 0.5 lb scroll (`object.txt`,
Word of Recall, weight 5).

- **`town_departure_free_weight`** (compiled 0, common profile 50: 5 lb,
  with class overrides in [#1256](#town-arrival-unloading-and-weight-limited-shopping-1256)) and
  **`town_departure_free_slots`** (compiled 0, originally shipped 2,
  **shipped 0** since #1537). The planner
  (`dispositions`, `borg_town_utility.rs`) stores at the Home until this
  room is free under the allowance, plus the room the Recall reserve still
  needs (`recall_room`, `borg_town_capability.rs`: the copies short of
  `town_recall_reserve`, the lightest offered copy, and a slot when none is
  carried). The purchases (`step`, `borg_town_record.rs`) and the Home
  withdrawals leave the departure room free, so the scroll fits on top of
  it. Short of slots, whole stacks go, lowest keep value per weight first.
  Each departure notes "# Town departure room: weight W free (keep T),
  slots S free (keep N)" once a visit.
- **`town_store_keep_min`** (compiled 0, **shipped 3**; owner: "prefer
  objects that they have an abundance of, typically healing potions and
  phase doors, ideally we want to have variety in the backpack"). Short of
  weight, stacks with copies past the minimum come first, priced by one copy
  on their curve, and only those copies count as freed. The live executor
  moves one copy per store action and solves again (`borg_town_shadow.rs`,
  `evaluate`: every live action but a purchase moves one copy, #507), so a
  stack goes down copy by copy while it has a surplus. The minimum is a
  floor for a stack that serves a need (potions, scrolls, torches, food,
  through the kit's `need` or `serves`) and for flasks of oil (by tval:
  oil serves no `need`; owner: "check that flasks are taken"): at the
  minimum it is kept whole, not stored, sold or dropped, so the live walk
  stops there and
  the stack frees no slot (the re-review of #864 found it went on down to
  none). An item that serves no need (a lone armour piece) has no floor,
  and short of slots whole stacks go. A pack whose only storable weight is
  floored stacks leaves with less room than the target. The
  plan's own action (`first_action`) moves exactly the surplus
  (review F1 of #864): twelve copies with three kept give a
  store of nine, and the whole stack when `town_store_keep_min` is 0 or the
  flavour is unknown. The live executor then cuts it to one copy
  (`executed_copies`).
- **`town_recall_curve_scale_percent`** (compiled 0, **shipped 110**;
  owner: "a curve for word of recall starting from 1 and make it be 110 by
  default, so that they buy a few"; "use the trip weight"). Above 0, every
  scroll is valued on a diminishing curve on the trip weight
  (`borg_town_w_trip`), weight and demand scaled by the percent as the
  healing and Phase Door scales do: each scroll is worth less than the last
  and never nothing, so a Borg with gold and room carries spares. The
  `town_recall_reserve` requirement stays on top of it, in a row of its own
  (`RECALL_RESERVE`, as `PHASE_RESERVE` is on top of `PHASE`;
  `recall_curve`). With the curve on, `town_recall_value_percent` (the
  walk a scroll saves) is not read: the trip weight replaces it. 0 = #557:
  the reserve alone, nothing past it, and below the gold floor the walk a
  scroll saves.
- **`town_recall_urgent`** (compiled 0, **shipped 1**; owner: "Word of
  recall should have a high value"). When the next trip reaches
  `prepared_recall_depth` and no scroll is carried (`recall_urgent`,
  `borg_town_utility.rs`), the first Word of Recall is an urgent need: the
  urgent pass (`Budget::of`) buys it before the solver weighs anything, as
  missing light or food, and `buy_recall_from_gold` does not hold that
  first scroll back (`execute_store`). The floor still caps the spares
  (the stock's quantity cap) and the `town_recall_reserve` requirement
  (`recall_reserve_for_budget`) in the same visit, as before. With the curve on, the Recall trip weight is also
  multiplied by the trip's exposure (never below the flat weight), as
  healing's and the escapes' are, so a scroll is worth more deeper.
- The shipped values are hypotheses. The zoo request on the PR measures
  them (RULES 14, 20).

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `town_departure_free_weight` | 0 | tenths of a pound | 0–10000 | `borg_town_utility.rs:330` |
| `town_departure_free_slots` | 0 | slots | 0–23 | `borg_town_utility.rs:331` |
| `town_store_keep_min` | 0 | copies | 0–99 | `borg_town_utility.rs:372` |
| `town_recall_urgent` | 0 | flag | 0–1 | `borg_town_utility.rs:300` |
| `town_recall_curve_scale_percent` | 0 | percent | 0–10000 | `borg_town_capability.rs:1807` |

## Word of Recall on shallow trips (#984)

Blackguard 312081895 (play `4aa99f20ea1ca7e6`) read its last Word of Recall
on DL1 as a flight. It then took the up staircase to town with the Recall
pending, and the Recall fired there 42 game turns later
(`game-world.c:707-731`; the delay is 15 to 34 world ticks,
`effect-handler-general.c:1145`). It was pulled to DL2 with no scroll. In
the plan records of that visit (`BORG_TOWN_PLAN_RECORD`), the urgent pass
held only a torch, and the floor left no Recall copy to buy: gold 241, less
the 6 for the torch, less `buy_recall_from_gold` 200, is below the scroll's
125 (`borg_town_shadow.rs`, the stock's quantity cap). With the floor at 0
the solve still spent the 235 gold on Phase Door, oil and potions. Both
switches below are off by default, which reproduces today's play.

- **`town_recall_urgent_depth`** (compiled 0, shipped 0). With
  `town_recall_urgent` on, this sets the trip depth from which the first
  Word of Recall is urgent when none is carried (`recall_urgent`,
  `urgent_recall_gate`). 0 keeps `prepared_recall_depth` (#859); 1 makes
  any trip into the dungeon qualify. The dive gate does not move.
- **`caution_recall_dl1_hold_up`** (compiled 0, shipped 0). While a Recall
  counts down on DL1, caution's "Take stairs up" is held unless the danger
  is above the avoidance (`recall_holds_up_stair`), the boundary of the
  stairs rule next to it (`pos_danger > avoidance`). The Recall then fires
  on DL1, and the Borg reaches town with nothing pending. The danger
  escapes (`borg_escape_stair`) are not held. 0 = C
  (`borg-caution.c:1171`). This is the up half of the crossing between
  town and DL1. The down half is already held by `recall_restricts` (#603,
  #627), and `recall_pending_escape`'s note names the gap. With both
  halves held, a Borg on DL1 waits out the countdown (15 to 34 ticks) or
  fights. An arena level has no staircase (`arena_gen`), so the hold never
  applies there.
- On this seed, either switch or both reach the 100,000-turn cap alive
  (one seed, no claim; RULES 14). The zoo measures them.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `town_recall_urgent_depth` | 0 | depth | 0–127 | `borg_town_utility.rs:299` |
| `caution_recall_dl1_hold_up` | 0 | flag | 0–1 | `borg_caution.rs:11547` |

## Town Word of Recall destination (#1281)

`town_recall_prepared_depth_percent` sets the share of Angband's resolved
dungeon destination checked for preparedness, rounded down. Both the
compiled and shipped defaults are 100. Use 60 to reproduce the former
probe when the recorded maximum and Recall destination coincide. A value
of 0 checks town preparedness. The separate DL100 restock guard uses the
resolved destination at any percentage. The smoke games reach DL1–2, below
the town Recall gate. The native regression exercises the departure
decision with a constructed kit.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `town_recall_prepared_depth_percent` | 100 | percent | 0–100 | `borg_think_dungeon_util.rs:1333` |

## The Borg's own light radius (#877)

The C Borg marks as lit by the Borg's own light every grid up to `BI_LIGHT`
(`cur_light`) away (`borg_update_light`, borg-core/src/borg_cave_light.rs;
C src/borg/borg-cave-light.c:111–112, "Radius 2 -- lantern radius"). The
engine lights `radius = ABS(cur_light) - 1` (src/cave-view.c:658,
`add_light` :616–646): a Wooden Torch (`LIGHT_2`, lib/gamedata/object.txt:241)
lights distance 1 only. With C's radius a monster two grids away in the dark is
"expected visible" (`borg_follow_kill_aux`), not seen, and deleted
(`borg_follow_kill`, "C bug 24"); the Borg then walks back next to it (Human
Mage 461220874, borg-zoo run 44936494812: 44 of 50 worm forgets).

- **`cave_light_engine_radius`** (compiled 0, shipped 0). 1 = the engine's
  radius, `cur_light - 1` (never below 0), and the radius-2 and radius-3+
  blocks of `borg_update_light` follow it. A necromancer at `cur_light <= 1`
  sees by unlight (src/cave-view.c:777–779) and keeps C's radius. With 1, a
  non-necromancer whose light slot is empty still lights the map from other
  equipped gear (`BI_LIGHT > 0`, src/player-calcs.c:1624–1644; #888, kept by
  the owner on 2026-11-22). 0 = C's
  radius, today's play. The zoo measures it (RULES 14, 20) before it ships.
- With 1 the grids lit also take the engine's shape, `distance() <= radius`
  (#884): radius 2 lights the grids at distance 2, (2,0) and (2,1), each in
  line of sight for light on the Borg's map (`borg_los_light`, as `add_light`
  tests `los()` per grid, src/cave-view.c:625-640, through projectable grids
  only: not through passable rubble, a closed door or unknown terrain), where
  C lights (2,2) north and south (distance 3) and
  misses (2,1); C's floor-gated (3,3) corners (distance 4) go, and the
  radius-3+ box skips grids by distance <= 2, so (2,2) is lit at radius 3.
  The code that looks at the edge of the light reads the same radius
  (`own_light_radius`): `borg_flow_dark_2` (just outside the light,
  `borg_flow_dark.rs`), the dark frontier (#796; each ray's lit steps by
  engine distance, so a lantern's diagonal ray has one lit step) and Light Beam
  (`borg_light.rs`), and Call Light's radius-1 / radius-2+ branches
  (`borg_check_light_only`), so a torch takes the radius-1 corner test and
  a lantern the 5x5 lit-floor count. `BI_LIGHT` 1 (a Ring of Light,
  `object.txt:2132`, without a light source) is radius 0 and keeps C's corner
  test; only no light at all calls light without a test, as in C.
- Evidence, one run (review of #894, not a measurement): CI's death case,
  Mage seed 1016 to 100,000 turns (`.github/workflows/ci.yml`, the
  `core-trace-death` run), dies at turn 23,211 to an apprentice at 0 and
  survives to the cap (CL4, DL2) at 1. That run uses
  `BORG_CORE_OVERRIDES=off`, so it reads `borg-core/borg.txt` and the compiled
  default: shipping 1 in `harness/borg.txt` does not touch it, but changing the
  compiled default to 1 makes its `assert cases` fail. That job then needs
  another seed, or a check that tolerates a survivor.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `cave_light_engine_radius` | 0 | flag | 0–1 | `borg_cave_light.rs:130` |

## A miss is not a wall (#929)

After a ranged attack with no hit message the C Borg takes the first unknown
grid of the path for a wall (`borg_target_unknown_wall`,
borg-core/src/borg_projection.rs; C src/borg/borg-projection.c:739-830,
called from `borg_update`, borg-core/src/borg_update.rs:1907). Its walk starts
at the Borg's own grid (C :753-754), and with no unknown grid it writes the
step back from the target (C :821-826): for an adjacent target that step is
the Borg's grid. A thrown or fired miss prints nothing (`make_ranged_throw`,
src/player-attack.c:1278-1280, `test_hit` failed), and the missile still
reaches the monster's grid: `ranged_helper` stops it only before a grid that
is neither passable nor projectable (src/player-attack.c:1101-1108). So every
miss at an adjacent monster wrote granite under the Borg (Paladin 1194051723:
5 of 5 guesses; Druid 1024822556: 2 of 2; Necromancer 798380952).

- **`update_miss_wall_guess`** (compiled 0, **shipped 1**: owner, 2026-11-22, #1069, before a zoo measurement). 1 = (a) a miss at a
  monster on the targeted grid that is in view (`BORG_VIEW`) and was seen at
  the think that shot (`when` at most one think ago) is a miss: no grid is
  guessed and `successful_target` becomes 2, the value C's guess gives, so the
  next shot is allowed as today; (b) a guess never writes the Borg's grid, nor
  the target's own grid as an unknown one: the walk starts at its first step,
  skips the unknown test on the target (in the dark the first step of an
  adjacent target is the monster's grid, and granite there blocks the next
  shot, `borg_projectable`), and an adjacent target with no unknown grid
  between guesses nothing (`NextToBorg`). Every outcome sets
  `successful_target` to 2, the next shot allowed, as C after every guess;
  leaving -11 after a spell would lock ranged attacks out until the Borg
  moves (`missed_before` clears only -12 or less; review of #1005). 0 = C's
  guess.
- **#1425: (a) holds only for a fired or thrown missile.**
  `successful_target` -2 (`aim_key(st, -2)`: launcher, throw) is the only
  ranged attack with a hit roll; a spell, wand, rod, activation or breath
  (-1) stops only at a wall or a monster (`project_path`,
  src/project.c:205-218) and a ball bursts before the wall
  (src/project.c:693-696, 730-734), so a cast that did no damage stopped
  short. `BORG_VIEW` passes through unknown grids (`sight_grid`) and a monster
  sensed by ESP is seen every think, so (a) took every such cast for a miss
  and allowed the next: Hobbit Druid `Borg261128174030` (P build `4101f6ec`,
  borg-cemetery#168) cast Stinking Cloud at a gallant at (175,23) from
  (159,31) 3,490 times. The engine's path from the save is (160,31),
  (161,30), then granite at (162,30), unknown to the player. A cast now takes
  (b)'s guess, the first unknown grid of the path ((162,30) here), and the
  next ball path stops there.
- **#1430: with ESP, (a) also needs a path the Borg knows to be open.** A
  missile stops silently before a wall too (`ranged_helper`,
  src/player-attack.c:1101-1108), and ESP shows monsters behind walls the
  Borg has never seen. So while `BI_ESP` is set, a silent missile miss is a
  miss only when every grid of the path (`borg_inc_motion`, the goal's own
  grid not asked) is known and not a wall or door; otherwise (b)'s guess.
  Without ESP, (a) is unchanged: requiring a known path there changed smoke
  mage 102 at turn 2501, where an ordinary flask miss at a rock lizard
  across unknown dark floor got granite. Owner's choice (2026-11-28) over
  reading the engine's directly-seen flag (T2.5). Test:
  `with_esp_a_silent_miss_needs_a_known_open_path`.
  The recurrence at turn 3,511,372 (2,772 casts at a soldier at (55,46)
  from (54,27), in a corridor) has engine path (54,28)–(54,34) known floor,
  (54,35)–(54,36) unseen floor, then granite at (55,37); C's hallway rule
  skips the Borg's own column, so the guess is (55,37).
  Review of #1431 (the owner): (1) a melee `HIT` or `MISS` at the goal's
  monster (Leap into Battle, effect `MOVE_ATTACK`,
  src/effect-handler-attack.c:1787-1854, sets -1 and swings) now counts as
  reached (`goal_reached`), only at 1; at 0 a Leap miss keeps C's guess
  (re-review). A fear message needed no rule: "flees in terror!" is one of
  the engine's standard monster messages, which the Borg reads as `PAIN`
  (borg-core/src/borg_messages.rs, `MON_MSG_REPOSITORY`; the owner withdrew
  that finding). (2) With the guard,
  when the hallway rule passes over every unknown grid of the path (a target
  straight down the Borg's corridor), the guess is the first of them, not the
  step back from the target: that step can be remembered floor, which the
  map pass writes back (`screen_overwrites`), leaving the shot eligible.
  Tests: `a_wasted_cast_is_not_a_miss`,
  `a_wasted_cloud_guesses_the_engines_blocker`,
  `the_borg_walks_the_engines_path_to_the_gallant`,
  `the_corridor_cloud_guesses_the_engines_blocker`,
  `a_melee_swing_shows_the_shot_reached_only_under_the_guard`,
  `a_corridor_guess_survives_the_map_pass_and_stops_the_next_aim`
  (borg_update.rs).
- Evidence (replays, not a measurement): both Fang games and the three smoke
  games play the same key stream with 0 and 1 (Paladin `7fb11d46a041a04a`,
  Druid `3687ca84c5cdeb34`). The Borg's grid was remembered in all seven
  guesses, so the map pass of the same `borg_update` put the floor (or the
  open door) back before any decision read it. The granite lasts only where the
  player does not remember its own grid (light 0, the Necromancer): then no
  flow reaches the Borg (`spread_blocked`, borg_flow.rs:428) and every
  projection to the Borg reads as blocked (`borg_projectable`,
  borg_projection.rs:349), which hides ranged danger. Not replayed.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `update_miss_wall_guess` | 0 | flag | 0–1 | `borg_update.rs:1901` |

## Shooting at a monster believed in the dark (#879)

Owner, 2026-11-22: "we can teach the borg to shoot through a corridor, if they
think a monster is there". The C Borg aims only at monsters seen within
`attack_max_target_age` Borg turns (`borg_attack`, `borg_launch_bolt_aux_hack`).
`borg-core/src/borg_unseen_belief.rs` (ours) keeps a recently seen monster as a
ranged target at its last grid. The engine stops a bolt at the first monster on
its path (`PROJECT_STOP`, src/effect-handler-attack.c:130), so a monster that
closed in along the line is hit too. The Borg aims at the location (`borg_target`
in free mode, src/ui-target.c:1479–1494, src/target.c:180–191). Four
parameters, compiled at **0** / their defaults. `harness/borg.txt` ships
`unseen_belief = 1` with `unseen_decay_percent = 5` (owner, 2026-11-23,
together with `cave_light_engine_radius = 1`, #1078). That is the arm
`light+belief-decay5` of borg-zoo#702's belief full tier at track-p `f8725bc0`
(900 starts, 100,000 turns): 13 deaths against 23 for ctl (19 rescued, 9 newly
killed, p 0.087), 17 for `light`, and 15 for `light+belief` at decay 20.
Against `light` the step is 13 vs 17 (p 0.45), and DL3 is reached less often
in every light arm (365 → 326). The numbers remain hypotheses (RULES 14).
The decay grid 10 / 5 / 0 on an independent block (starts 1–900) is requested
on borg-zoo#702.

- **`unseen_belief`** (0): 1 = a monster seen within `unseen_max_age` Borg
  turns but not now, at least two grids away, whose last grid the Borg would not
  expect to see it on (`borg_follow_kill_aux`: dark, beyond its light), stays a
  target of the ranged attacks (bolts, balls, missiles, throws), each attack's
  value multiplied by the belief. Melee never takes it (`thrust_damage_with`).
  Each such shot is noted: `# Unseen target (#879): <race> believed at (y,x),
  seen N turns ago, belief W%`. It pairs with `cave_light_engine_radius = 1`
  (#877): with C's radius, the dark grid two away is expected visible and the
  record is deleted, so this switch alone changes nothing in the #877 case.
- **Belief**: 100% for `NEVER_MOVE` or a sleeper; otherwise `100 -
  unseen_decay_percent` per monster turn since it was seen (Borg turns × its
  energy / the Borg's, `extract_energy`), never below 0. After one unseen shot
  a sleeper counts as awake.
- **The effective window is the decay** (review of #890, F2). The age and the
  decay are one knob: at the shipped 20% and a Borg at speed 110 (energy 10,
  src/game-world.c:68–90), the belief at ages 3/4/5/10 is 40/20/0/0% for a
  speed-110 monster, 80/60/60/0% at speed 100, 100/80/80/40% at speed 90, and
  0 for anything faster than the Borg. `unseen_max_age` (10) is the window only
  for sleepers, `NEVER_MOVE` and slow monsters. A zoo arm with a lower decay
  measures the knob apart (owner, 2026-11-22; borg-zoo#702). The energy ratio
  over-counts the engine's actions a little at high speed
  (src/game-world.c:136–139); the integer division makes slow decay coarse.
- **What is aimed at** (review of #890, F3): `borg_attack` keeps only a record
  whose grid is on the panel (`BORG_OKAY`) and in the Borg's view shape
  (`BORG_VIEW`, lit or not), so an unlit corridor in line works and a monster
  around a corner does not. Infravision (`BI_INFRA`) raises the two-grid floor
  for warm monsters, since `borg_follow_kill_aux` expects them visible within
  it. A believed record never counts as the monster next to the Borg
  (`borg_attack`'s adjacent test, F1), so it cannot turn a scary level's
  flight into a fight.
- **`unseen_max_shots`** (3): at most this many unseen shots per sighting.
  After a launch, count each believed record in the projection, including
  arc and splash targets whose utility was negative. Update the sleeper's
  inferred wake state at the same time. Failed commands leave both alone.
  The cap stops the Borg from crediting a record after repeated shots.
- **Curse** requires a real monster target. Believed records are excluded
  from Curse scoring because they provide only a last-known location.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `unseen_belief` | 0 | flag | 0–1 | `borg_unseen_belief.rs:450` |
| `unseen_max_age` | 10 | Borg turns | 3–2000 | `borg_unseen_belief.rs:456` |
| `unseen_decay_percent` | 20 | percent per monster turn | 0–100 | `borg_unseen_belief.rs:471` |
| `unseen_max_shots` | 3 | shots | 1–100 | `borg_unseen_belief.rs:221` |

## Perception and belief follow-ups (#885, #917, #889)

Five switches, compiled **0**. `update_dark_clears_light` and
`view_rubble_blocks_sight` are **shipped 1** in `harness/borg.txt` (owner,
2026-11-23: "merge with both"), on borg-zoo#736's full tier at `7bfbe121`
(classes-1800 starts 901-1800, 900 per arm, paired against ctl):

| arm | deaths | rescued / newly killed | p | DL3 / DL5 reached | CL |
|---|---:|---|---:|---|---:|
| ctl | 9 | | | 221 / 19 | 5.48 |
| dark | 9 | 2 / 2 | 1.0 | 222 / 21 | 5.51 |
| rubble | 5 | 8 / 4 | 0.39 | 223 / 26 | 5.49 |
| both (shipped) | 5 | 8 / 4 | 0.39 | 216 / 33 | 5.48 |

A lead, not a result (RULES 14): 8 against 4 is not significant, and `dark`
alone changes nothing in deaths. No single forget or mis-aim has been traced
to a recorded game yet. The three #889 switches ship **0** (P9).
Two are perception fixes, where the Borg's map disagrees with the engine, and
both feed the position belief of #879: a grid `borg_follow_kill_aux` expects
to be visible both deletes an unseen record and refuses it a belief
(`believed_weight`).

- **`update_dark_clears_light`** (#885). A floor grid the engine shows neither
  glowing nor lit loses `BORG_LIGHT` when the map is read (`dark_floor_info`,
  `borg_update.rs`). C keeps the mark, and `borg_update_light` clears only the
  grids of the Borg's own light list, so a grid lit once another way (a
  monster's light) stays `BORG_LIGHT` after it goes dark. A cleared mark asks
  for `borg_update_light` in the same think, so the Borg's own light set is
  marked again (at `cave_light_engine_radius` 0 that list holds grids the
  engine leaves dark).
- **`view_rubble_blocks_sight`** (#917). Passable rubble stops the Borg's view
  (`borg_update_view`, through `sight_grid`) and the line of sight the view
  falls back on (`borg_los_sight`). The engine's passable rubble has neither
  `LOS` nor `PROJECT` (`lib/gamedata/terrain.txt:346-354`), so
  `update_view_one` (src/cave-view.c:765-830, `square_allowslos`) and `los()`
  (:85-248, `square_isprojectable`) stop at it. C's view asks the walk test
  (`borg_cave_floor_grid`, `borg_cave_floor_bold`), which counts it as floor,
  so grids behind it got `BORG_VIEW`. The rubble itself is still seen, as a
  wall is, and unknown grids stay see-through, as in C. A grid in view whose
  sight changes when the map is read (an unknown grid found to be passable
  rubble, which the walk test misses) redoes the view (`view_needs_update`;
  review of #1128, F2). The light map already
  had its own projectable test (#894, `borg_los_projectable`); attack
  forecasts through rubble are #1017 (P9).
- **`unseen_death_stops_shots`** (#889, item 2). "It dies." or "It is destroyed."
  among the messages of a ranged attack whose only believed target was one
  record spends that record's remaining unseen shots for this sighting
  (`believed_dead`, `spend_shots`). The record is kept (review of #1128, F1):
  the engine names a monster the player cannot see "It" (`get_subject`,
  src/mon-msg.c:320-330; a missile's note, src/player-attack.c:1122-1123), so
  the message cannot say which monster died, and a bolt can kill an untracked
  monster that stepped into its path, a ball another unseen one. With several
  believed targets, or "2 monsters die.", nothing changes. Without it the
  Borg shoots up to `unseen_max_shots` times.
- **`unseen_light_reveal`** (#889, item 3; mode 0–2). Before the attack choice
  (`borg_think_dungeon`), cast Light Room (fail 40% or less) at a believed
  monster inside its sphere: `SPHERE:LIGHT_WEAK:2` (lib/gamedata/class.txt:221-224),
  at most two grids and in line of sight for a projection, on a grid the Borg
  does not already count as lit, and once per sighting of the record (review
  of #1128, F3: lighting an invisible monster's grid again reveals nothing to
  a Borg without see-invisible). The sphere hurts
  `HURT_LIGHT` monsters and lights the grids it reaches, so the monster is seen
  or its record forgotten. 1 = only at a `HURT_LIGHT` monster, 2 = at any
  believed monster. Call Light's sphere is radius 1 (:727-730) and never reaches
  a believed target (at least two grids away). A separate step rather than an
  attack type: a new `BF_*` kind would renumber the attack kinds before
  `BF_ACT_STARLIGHT`.
- **`unseen_spread`** (#889, item 4). The belief spreads around the last grid
  (`belief_percent_spread`): an erratic mover's random steps do not count as
  leaving (RAND_25 25%, RAND_50 50%, both 75%: src/mon-move.c:1087-1101), and a
  ball still hits a monster that took no more steps than the ball covers in
  every direction from its last grid (`unseen_blast_slack`, `blast_slack`:
  the most steps `n` such that every grid `n` king's moves away is within the
  ball by the engine's `distance()`, radius 1 to 4). It is not the radius less
  the distance: one diagonal step can add 2 (from (1,1), distance 1, to
  (2,2), distance 3), so a radius-2 ball gives a monster last seen at (1,1)
  no slack (re-review of #1128 at `e0278dcf`). Bolts, beams, arcs,
  throws, Starlight's lines (radius 7) and the line-of-sight effects
  (dispels, mass sleep, slow, confuse: radius 10, which reach what the player
  sees, not a radius around the aim) take no slack (re-review of #1128, F1).
  The dragon breaths (`BF_DRAGON_*`, `BF_ACT_DRAGON_*`) are cones, not
  balls, and take none either (`ball_shaped`; Codex re-review of #1128, F2).
  So that such a ball is scored at all, `borg_attack` admits a record a ball
  could still reach (`believed_for_aim`, slack up to 3; review of #1128, F4),
  but only to the ball's own list (`blast_aims`), read by ball-shaped scoring
  alone. No other attack aims at it (Vampire Strike, melee, bolts), and it
  never makes `attack_mobile_threat_first` drop the immobile targets
  (`blast_only`; re-review F2, Codex re-review F1).
- **Beams and arcs** (#889, item 5) were already covered: every projection
  path (`borg_launch_bolt_at_location` for bolts, beams and balls,
  `borg_launch_arc_at_location` for arcs) scores a record through
  `borg_launch_bolt_aux_hack`, which asks `believed_weight`, and stages it with
  `ProjectedAttack::target`. Checked in the code, not on a recorded case.
- **Not done** (#889, item 1; now #1127): beliefs from unseen contact ("It bites you",
  `Unseen bump: occupied`) and from noises. A record needs a race, and an
  unseen attacker's is unknown; the unseen-bump response (#781,
  `caution_unseen_bump_*`) and the unseen mode of `borg_recover` (#831) already
  answer such contact apart from the belief.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `update_dark_clears_light` | 0 (shipped 1) | flag | 0–1 | `borg_update.rs:537` |
| `view_rubble_blocks_sight` | 0 (shipped 1) | flag | 0–1 | `borg_cave_view.rs:258` |
| `unseen_death_stops_shots` | 0 | flag | 0–1 | `borg_unseen_belief.rs:209` |
| `unseen_light_reveal` | 0 | mode | 0–2 | `borg_unseen_belief.rs:318` |
| `unseen_spread` | 0 | flag | 0–1 | `borg_unseen_belief.rs:475` |

## Home stock the town planner deliberately declines (#1049)

The live planner uses the same known-kind exclusions for purchase utility
and Home storage when `town_home_reject_unwanted` is enabled (the
default). A deliberately unwanted kind such as Treasure
Detection uses ordinary sale or drop paths. At Home these kinds go
before stack surplus so a known useless stack can free a slot even when
the character cannot earn gold by selling. The rule follows positive
knowledge of the kind and leaves unknown flavours to the learning
policy. A known unwanted Home stack with no buyer is withdrawn and
dropped. Temporary prices and shortages do not make a kind unwanted.

## Home stock variety (#1048)

`town_home_stack_limit` is a physical stack limit per known consumable
kind. The harness uses two, and zero keeps the previous policy. The live
plan applies it to known potions, scrolls, food, mushrooms and flasks.
It sends extra copies to a shop or the floor once the carried floor is
covered. The floor uses the higher of the configured minimum and the
planner's explicit reserve requirements. The plan retains the largest allowed Home stacks. Normal Home withdrawals can still cover a short
carried kit. Sufficiently stocked kinds yield their optional shopping
budget to other goods. The planner withdraws only the excess copies that
fit and credits a Home slot when the final copies leave. Schema 15
records the native room, and schema 16 enables partial surplus disposal.
Schema 17 lets the Borg finish clearing the surplus after withdrawing its
carried reserve from Home. Schema 18 defers cleanup if a recent shop
purchase would prevent selling the withdrawn surplus. Schema 19 leaves
protected Detect Invisible stock at Home unless every copy would exceed
the carried copy cap and can be sold through overflow.

## #863: variety in the backpack (town, prepared remedies)

Owner, 2026-11-21: "Better 4 cure poison, 4 detect invisible and 3 remove
curse in the pack and 20 light wounds in the pack than 40 light wound
potions"; "the point is being prepared to a variety of situations. You are
never going to use 35 phase doors in a trip, but a remove curse or cure
poison potion will help more." The valuation of every kind that is worth
nothing unless its condition is present now (`observe`,
`borg_town_capability.rs`) needed a redesign, not a per-curve patch (the
owner, on #863). This is its first step, for potions and scrolls; devices
(wands, staves, rods) and keeping a found device follow in a second PR.

Checked in this engine version (`object.txt` at `574b618c`): Cure Light
Wounds does not cure poison (HEAL_HP 20, CURE:BLIND, TIMED_DEC:CUT and
CONFUSED); Neutralize Poison (75 gold) and Cure Critical Wounds do
(`CURE:POISONED`). A pack of 40 Cure Light Wounds has no poison cure.

- **`town_prepared_percent`** (compiled 0, **shipped 8**; per class with
  `@<class>` or `__<class>`). Above 0, `observe` adds one row per
  situation's remedy (`PREP_POISON`, `PREP_CURSE`, `PREP_INVISIBLE`,
  `PREP_CONFUSION`, `PREP_FEAR`), fed one unit per copy by whatever supplies
  the situation's capability (`supplies_of_kind`; a device: one per charge),
  so Neutralize Poison and Cure Critical Wounds fill the poison row,
  Detect Invisible the invisible row, Remove Curse the curse row, and so on.
  Each row is a requirement (`prepared_row`, as Phase Door's reserve): each
  of the first N copies is worth this percent of the trip weight
  (`borg_town_w_trip` x exposure, as Recall's), a copy past them nothing; N is the remedy's own copies (`town_prepared_poison` 3, `_invisible` 4, `_curse` 2, `_confusion` 2, `_fear` 2). The condition-present
  curves (poisoned, cursed, afraid, ...) stay as they are, on top. 0 = the
  model has the shape it had before (no rows).
- **`town_prepared_poison`, `_invisible`, `_curse`, `_confusion`, `_fear`**
  (compiled and shipped 3, 4, 2, 2, 2; owner: "if I have 20 CLW I would
  have say 4 detect invisible and 2 remove curse"): the copies of each
  remedy wanted (nothing past them; a diminishing curve first tried let an
  8 gold Boldness pile up to 8 carried). Neutralize Poison, Resist Poison
  (also `CURE:POISONED`, 30 gold) and Cure Critical Wounds fill the poison
  row; Cure Serious and Critical Wounds the confusion row; Boldness, Heroism
  and Berserk Strength the fear row (`object.txt`). Remove Curse (100 gold)
  is always in the Alchemist's stock and Detect Invisible (15 gold) is a
  normal item there (`store.txt`): the planner buys them by value per gold
  after the urgent needs and the staples, so a richer Borg buys more of the
  dearer ones.
- Unit check (`the_first_remedies_are_worth_more_than_the_21st_cure_light_wounds`):
  with the numbers `observe` makes at CL5, DL3, 100 HP and the shipped 125
  percent healing scale, at 8 percent and 2 copies each target copy of each
  remedy is worth the same and more than twice the 21st Cure Light Wounds, a
  copy past the target nothing. Those numbers are an
  estimate, not a live reading.
- **Shipped 8** (`town_prepared_percent`: a copy is worth 8 percent of the trip weight, about what the first copy of the diminishing curve was at 25 percent), with the copies above: before it,
  the Borg never bought Detect Invisible or Remove Curse (owner: "that is what we want to change"). A hypothesis for the zoo (RULES 14, 20); candidates 25 and 50.
- The group mask (`Model::mask`, `shared_groups`) is 128 bits: capability ids
  reach 75, and an earlier 64-bit mask that folded every id from 63 up onto one
  bit merged unrelated groups (a fear remedy and a poison remedy, every
  healing potion with a Word of Recall), so the solver chose one option for
  all of them (review of #873, finding 1). Each id now has a bit of its own;
  bit 63 stays the packing-room sentinel, shared with the Recall reserve (id
  63) as in #864. Tests: `every_capability_has_its_own_mask_bit`,
  `different_remedies_are_different_groups`.
- **The staples' free copies** (`town_staple_clw`, `_csw`, `_ccw`, `_phase`,
  `_oil`, `_food`, `_light`; compiled 0 = no decay, **shipped common 6, 4, 2,
  6, 6, 4, 4**, the owner's: "Food and Light start decaying from 4, phase
  door, flasks and CLW from 6, CSW from 4, CCW 2, but again it might be class
  dependent") and **`town_staple_decay_percent`** (compiled and shipped 80).
  Owner: "make staple objects start losing value ... compared to the objects
  that are not supposed to be in the starter's shopping list"; "it must be a
  decaying curve"; "extrapolate values from what classes buy now and try to
  make it somewhat similar first, but then leaning on more variety". Past a
  kind's free copies each copy counts for the decay percent of the copy
  before it (7 free, 80: the 8th is worth 80 percent, the 9th 64, the 12th
  33, the 21st 4) and the curve sees that decayed amount (`decayed`), so the
  value keeps growing, ever more slowly, never flat. Carried copies count.
  Phase Door, oil, food and torches have one knee row on their capability
  (`STAPLE_PHASE`, `STAPLE_OIL`, `STAPLE_FOOD`, `STAPLE_LIGHT`); a copy of
  food is a Ration (30 nutrition; a Remove Hunger scroll counts as the food
  it adds), of light `borg_town_light_turns`; torches only without a lantern
  (with one the light row is off). The three healing potions share the HEAL
  curve, so each has a row of its own (`STAPLE_CLW`, `STAPLE_CSW`,
  `STAPLE_CCW`) that counts its copies and whose knee takes
  its healing units off the HEAL curve (`Model::heal_loss`: Cure Light
  Wounds 20 HP, Serious 40, Critical 60, `object.txt`). Rows hold the knee as a
  negative demand, the decay and one copy's units packed in the weight
  (`knee_row`), and carry no value of their own; `Model::gain` and
  `Model::reserve` skip the healing rows. The Home's stored healing is valued
  without the decay (`reserve`). Ammunition keeps its own caps
  (`town_ranger_arrows_max`).
- **Per class** (`harness/pborg.yaml`; every parameter takes `@<class>`),
  Cure Light Wounds, Cure Serious Wounds, Phase Door and oil; food, light and
  Cure Critical Wounds are common. The values start from the owner's and move
  with what each class carries at a town departure now (36 games of 200,000
  game turns, shipped settings before this change, 4 seeds per class, Human,
  borg-zoo not used; median of the stack kept at each departure after the
  first, last count of "You have N ..." lines):

  | class | Cure Light | Cure Serious | Phase Door | Oil | Food | Torches |
  |---|---|---|---|---|---|---|
  | Warrior | 23 | 3 | 7 | 15 | 10 | 3 |
  | Mage | 18 | 2 | 13 | 10 | 8 | 0 |
  | Druid | 15 | 0 | 12 | 9 | 5 | 0 |
  | Priest | 18 | 0 | 3 | 8 | 10 | 2 |
  | Necromancer | 17 | 0 | 10 | 14 | 6 | 0 |
  | Paladin | 16 | 3 | 9 | 11 | 10 | 2 |
  | Rogue | 19 | 2 | 11 | 10 | 9 | 5 |
  | Ranger | 22 | 0 | 11 | 0 | 10 | 2 |
  | Blackguard | 22 | 2 | 5 | 14 | 11 | 3 |

  (A first count matched "Flasks of Oil" with a capital O; the game writes
  "Flasks of oil", so it saw none and this section said nobody carried oil.
  Corrected here: the table above has the real medians, and the first-visit
  purchases are 20-55 flasks for every class but the Ranger, who buys 63-90
  arrows.) Usage matters more than what is carried: per game (200,000
  turns) the Borg reads about 6-29 Phase Doors and throws 60-160 flasks, and
  the stack hit zero 0.2-2.5 times for Phase Door (Blackguard 2.5, Priest
  1.5) and 3-13 times for oil, so the decay must not cut what a trip uses.
  Cure Light and Serious Wounds are used 1-6 a game against 15-23 carried:
  the staples' decay is aimed at them.
  Cure Light Wounds = 6 x median / 19 (Warrior 7, Mage 6,
  Druid 5, Priest 6, Necromancer 5, Paladin 5, Rogue 6, Ranger 7,
  Blackguard 7); Cure Serious Wounds 4 for the classes that fight in
  melee or shoot (Warrior, Paladin, Rogue, Ranger, Blackguard), 3 for the
  casters; Cure Critical Wounds 2, food 4 and torches 4 (the owner's). **Phase
  Door and oil start above the carried medians**, near what a class uses
  (owner, 2026-11-21: "they tend to run out of them, especially rangers"):
  Phase Door Warrior 12, Mage 10, Druid 10, Priest 10, Necromancer 10,
  Paladin 12, Rogue 12, Ranger 15, Blackguard 12; oil = the class's median
  carried (Warrior 15, Mage 10, Druid 9, Priest 8, Necromancer 14, Paladin 11,
  Rogue 10, Ranger 6, Blackguard 14). All of it is a hypothesis for the zoo to
  measure (RULES 14).
- Same 36 games with the shipped values (staples only): the stacks at
  departure stay close to the baseline (Cure Light medians 11-23 against
  15-23, Phase Door 4-17 against 3-13); mean CL 8.6 against 8.8, mean max
  depth 3.58 against 3.64, 2 of 36 stopped early in both. That is a sanity
  check on 36 games, not a measurement.
- Same 36 games with the remedies shipped on (`town_prepared_percent` 8,
  copies 3, 4, 2, 2, 2) as well: bought per game, Detect Invisible 0 ->
  9.6 (the core reads them fast against invisible attackers, #831), Remove
  Curse 1.0 -> 1.0, Neutralize or Resist Poison 0 -> 0.4, a fear remedy 0.6
  -> 2.4; Cure Light Wounds 7.5 -> 6.9. Carried at a departure, the median
  is 2-4 Detect Invisible for seven classes (target 4), 0-3 poison cures,
  0 Remove Curse: it costs 100 gold, so by value per gold it comes after the
  staples and the cheaper remedies, and these games (mean CL 9) seldom have
  the gold. Mean CL 9.2, mean max depth 4.0, 1 of 36 stopped early (the
  baseline 8.6, 3.6, 2 of 36): within the noise of 36 games, no claim. A
  first version (a diminishing curve, 25 percent) let an 8 gold Boldness
  pile up (6.1 bought a game, 8 carried); the requirement shape caps it.
- Unit checks (`staples_decay_after_their_free_copies`): for Phase Door, oil,
  food and light the free copies are as before, the next keeps about 80
  percent, every later copy is worth something and less than the one
  before; each healing potion's first copy and last free copy are as before
  and the one past its knee is worth less; with 20 Cure Light Wounds carried
  the 21st is worth about a fifth of its plain value and the 3rd Remove
  Curse is worth more.
- Engine check: smoke at the shipped settings is re-recorded (the shipped
  values change every town visit); 80,000-turn games run the town plan
  without a panic.

- **Recall and Phase Door, bought more** (first measurement, on the earlier track-p and with the 64-bit mask of the first review finding; superseded by the re-measurement below) (owner, 2026-11-21: "current
  characters do not buy enough world of recall and should buy more, and
  probably more phase doors as well, they tend to run out of them, especially
  rangers"). Shipped: `town_recall_reserve` 1 -> 2, `buy_recall_from_gold`
  400 -> 200 (a scroll is bought only when that much gold remains after it),
  `town_phase_reserve` 0 -> 4 for every class (Ranger 2 -> 8, Blackguard 8,
  Priest 6, class files; raised again below). Neither Word of Recall nor missiles are touched by
  the staples' decay (Recall keeps its own curve, #864; missiles their own
  caps). Before (36 games, 200,000 turns, the share of town departures after
  the first that carry no Word of Recall): Warrior 39 percent, Mage 94,
  Druid 80, Priest 62, Necromancer 100, Paladin 31, Rogue 57, Ranger 68,
  Blackguard 75. After the reserve alone (2): 40, 78, 99, 61, 66, 55, 64, 57,
  81, no better, since the 400 gold floor held it back. With the floor at
  200: 57, 57, 62, 33, 40, 71, 29, 41, 85: better for the casters, Rogue and
  Ranger, worse for Warrior, Paladin and Blackguard (4 starts a class, noise
  or the floor; the zoo arm will say). Departures with 5 or fewer Phase
  Doors before / after: Warrior 24 / 22 percent, Mage 2 / 3, Druid 15 / 0,
  Priest 64 / 18, Necromancer 0 / 3, Paladin 15 / 10, Rogue 15 / 13, Ranger 5 /
  3, Blackguard 50 / 0; Phase Doors bought per game 3.5-12 before, 7.8-14.5
  after (Rogue 3.5 -> 9.0, Blackguard 3.8 -> 14.5); times the stack hit zero
  at most 1.5 a game against up to 2.5. Mean CL 8.8 / 8.75, max depth 3.64 /
  3.50, 2 / 1 of 36 stopped early: no change beyond noise.
- **Re-measured after the review of #873** (finding 1 fixed, `track-p` with
  #864's review fixes and #831's Detect Invisible curve merged in; 36 games,
  200,000 turns, 4 starts a class). The control is the same build with every
  #863 value set back (the zoo's `ctl` lines: staples, remedies and the depth
  gate off, Recall reserve 1 and floor 400, Phase Door reserve 0, Ranger 2), the
  earlier numbers having used an older baseline that lacked #831 and #864's
  fixes. Bought a game, control / shipped: Detect Invisible 6.2 / 8.4 (the
  control already buys them since #831), Remove Curse 0.1 / 0.4, a poison cure
  0.0 / 0.4, a fear remedy 0.3 / 1.7, Phase Door 7.8 / 10.9, Word of Recall 3.7 /
  4.7, Cure Light Wounds 10.4 / 6.8. The share of departures carrying no Word of
  Recall, control / shipped: Warrior 50 / 40 percent, Mage 84 / 74, Druid 66 / 60,
  Priest 56 / 65, Necromancer 88 / 20, Paladin 51 / 39, Rogue 64 / 38, Ranger 79 /
  59, Blackguard 66 / 59 (better in eight classes of nine). Departures with 5 or
  fewer Phase Doors, control / shipped: Warrior 46 / 32, Mage 17 / 25, Druid 1 /
  15, Priest 28 / 34, Necromancer 21 / 8, Paladin 57 / 39, Rogue 14 / 28, Ranger
  20 / 25, Blackguard 50 / 3: better in four classes, worse in five, so the Phase
  Door reserve did not fix running low in every class. Mean CL 9.11 / 9.11, mean
  max depth 3.78 / 3.83; stopped early 0 / 3 of 36 (a Druid at CL2 on DL1, a Druid at
  CL7, a Paladin at CL11; the first visit bought the same kit in both arms: eight
  Cure Light Wounds, 27 flasks, the same Phase Doors): within what 36 games can
  show, and what the zoo pilot is for.
- **Phase Door, raised again** (owner, 2026-11-22: "Ranger seems to run out
  more often of phase doors", "but the other ones too"). The first
  measurement counted every "Town departure room" line as a visit, but the
  Borg also bounces between DL1 and town at CL1 without shopping, so a Ranger
  "left with 3" nineteen visits running without ever shopping; the measure
  that follows counts only visits that bought three or more things, and the
  times the Phase Door stack hit zero in the dungeon. 36 games, 200,000
  turns, 4 starts a class, same build. Control (all #863 values back) /
  Phase Door reserve 4 (Ranger, Blackguard 8, Priest 6; knees 10-15) /
  **shipped now**: stack hit zero a game 0.58 / 0.28 / 0.14; after a shopping
  visit 5 or fewer Phase Doors: Warrior 50 / 33 / 0 percent, Mage 39 / 36 / 7,
  Druid 4 / 6 / 4, Priest 41 / 22 / 0, Necromancer 20 / 15 / 0, Paladin 50 / 37 /
  0, Rogue 19 / 38 / 0, Ranger 39 / 13 / 4, Blackguard 66 / 0 / 0; 8 or fewer:
  Ranger 78 / 50 / 8, Blackguard 91 / 50 / 4; median carried 5-9 / 6-12 / 6-16.
  Mean CL 9.11 / 9.11 / 8.92, mean max depth 3.78 / 3.83 / 3.78, stopped early
  0 / 3 / 2 of 36. Shipped: `town_phase_reserve` 6 (Ranger 10, Blackguard 10,
  Priest 8), `town_phase_reserve_percent` 150 (each reserved scroll worth 150
  percent of the trip's escape weight, to outbid arrows and flasks at a small
  purse), and the Phase Door free copies Warrior 16, Mage 12, Druid 12, Priest
  12, Necromancer 12, Paladin 14, Rogue 16, Ranger 20, Blackguard 16. A hypothesis
  for the zoo's `kit` arm. The reserve's range stops at 10. Since then the
  default is 3 (#1503), and since #1550 (owner, 2026-11-29: "Put them to 3, they
  seem to be always too many") every class ships 3: the Priest, Ranger and
  Blackguard overrides are gone and `town_wealth_escape_copies` ships 0, so a
  rich Borg's reserve stays 3. The free copies and `town_phase_max` are unchanged.
- **`town_variety_min_depth`** (compiled 0, **shipped 2**; owner: "it is
  important that in the first level we have the staples"): the staples'
  decay and the remedies only apply once the deepest level reached
  (`BI_MAXDEPTH`) is this, so the first visits buy as before #863: a first
  count showed one to five Detect Invisible bought on the first visit
  (15 gold each, at starting gold) and the oil decay cutting first-visit
  flasks by a quarter to a third.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `town_prepared_percent` | 0 | percent | 0–10000 | `borg_town_capability.rs:2461` |
| `town_prepared_poison` | 3 | copies | 0–20 | `borg_town_capability.rs:2417` |
| `town_prepared_invisible` | 4 | copies | 0–20 | `borg_town_capability.rs:2419` |
| `town_prepared_curse` | 2 | copies | 1–20 | `borg_town_capability.rs:2418` |
| `town_prepared_confusion` | 2 | copies | 1–20 | `borg_town_capability.rs:2419` |
| `town_prepared_fear` | 2 | copies | 1–20 | `borg_town_capability.rs:2420` |
| `town_staple_decay_percent` | 80 | percent | 0–100 | `borg_town_capability.rs:2366` |
| `town_staple_clw` | 0 | copies | 0–99 | `borg_town_capability.rs:2433` |
| `town_staple_csw` | 0 | copies | 0–99 | `borg_town_capability.rs:2434` |
| `town_staple_ccw` | 0 | copies | 0–99 | `borg_town_capability.rs:2561` |
| `town_staple_phase` | 0 | copies | 0–99 | `borg_town_capability.rs:2576` |
| `town_staple_oil` | 0 | copies | 0–99 | `borg_town_capability.rs:2170` |
| `town_staple_food` | 0 | copies | 0–99 | `borg_town_capability.rs:2578` |
| `town_staple_light` | 0 | copies | 0–99 | `borg_town_capability.rs:2579` |
| `town_variety_min_depth` | 0 | depth | 0–127 | `borg_town_capability.rs:6258` |

## A monster at 0 HP is alive (#975)

Angband kills a monster only below zero HP (`mon_take_hit`,
`engine/angband/src/mon-util.c:1300`). Apply `kill_live_min_power` to
every living monster, including one hit down to exactly zero. A floor of 0
disables the correction. Without a positive estimate the overkill caps can
score every attack at zero, as happened with the grey mold in Ranger
282602274. The separate zero-HP switch was retired in #1491.

## The emergency attack spell beyond the current mana (#980)

With overexertion enabled, `borg_attack_aux_spell_bolt_reserve`
(`borg_fight_attack.rs:3418`, the C Borg's `borg-fight-attack.c:2520`)
can cast Magic Missile with insufficient mana. It uses maximum mana
for the final availability check.
The engine always faints the caster of such a spell (`player-spell.c:540-553`:
`player_over_exert(PY_EXERT_FAINT, 100, 5 * oops + 1)`, a paralysis that free
action does not stop) and adds 5% fail per missing point (`player-spell.c:404-406`),
which the faked mana hides; it also damages CON half the time
(`player_over_exert(PY_EXERT_CON, 50, 0)`, permanent only at chance 50 or more
with a second roll, `player-util.c:825-832`). The kill test uses twice the missile's average
damage plus 4 (`(((CL-1)/5)+3)*(4+1)` against `power`), so a monster that
survives the cast gets free turns. The #842 attack-on-sight path chose it for
crows (592754909 on track-p, 1378676237 on main f57499d0).

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `attack_reserve_spell_overexert` | 1 | flag | 0–1 | `borg_fight_attack.rs:4084` |

Since #1057, the shipped value of 0 blocks the cast
when the spell costs more than the current SP. The setting is present in
`harness/borg.txt`. PR #991 lists the original case replays.
[borg-zoo#675](https://github.com/diegoami/borg-zoo/issues/675) tracks the
comparison.

The registry now holds **2394** parameters (2393 on track-p `e26cb7b0` before
it; one added).

**With #878's guards** (`attack_reserve_faint_percent`,
`attack_reserve_spell_damage_only`, both compiled 0 and read only inside this
function, shipped at 25 and 1 respectively). The #980 gate comes first,
so the shipped setting blocks the over-mana cast before either guard can
affect it. With overexertion enabled, #878's faint guard allows an over-mana
cast when the expected damage during the faint is small. That estimate weights the target by the spell's fail chance alone, so it
assumes a successful cast kills, and the doubled kill test makes a survivor
likely. On 592754909, `attack_reserve_faint_percent = 50` and `= 100` both
refuse the cast ("3.0 damage expected over a 3.5-turn faint, HP 3") and play
the same keys as `= 0` (`f115048321c12344`). At 100% that refusal is at the
margin: from 4 HP up, the same cast is allowed and the crow survives it.
The earlier replays used overexertion arms to exercise these guards.

## #987: first cures before the Phase Door reserve

A 127-gold Elf Ranger (seed 681096527, track-p `4b2c2fcf`) bought 6 Phase
Door and no Cure Light Wounds, then died to a crow at 1 HP with nothing to
drink. In its plan record at game turn 541 each reserved Phase Door
(`town_phase_reserve` 10 for the Ranger, 150 percent of the 120,000 escape
weight: 180,000 a scroll, plus the curve) outbids the first CLW (70,588 on the
healing curve plus 100,000 on the healing reserve at 14 HP). The healing
reserve values a potion at most one full heal (`borg_town_w_bleeding`), so
the order holds at any HP. Low gold only decides whether anything is left
after the reserve. `town_first_cure` adds a row, "first cure": the first N
healing potions are a requirement, each worth `town_first_cure_percent` of
the escape weight, nothing past N. Off (0) the model keeps its shape: the
seed plays the same keys with byte-identical plan records. **Shipped: 2 for
the Ranger** (owner, 2026-11-22: "let us merge like that having the value 2
for clw for rangers"), 0 for every other class. Unmeasured by the zoo
(#1006): on the one seed the result flipped between two `track-p` builds (a
lead only, RULES 14).

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `town_first_cure` | 0 (off) | count | 0–10 | `borg_town_capability.rs:6559` |
| `town_first_cure_percent` | 200 | percent | 0–10000 | `borg_town_capability.rs:2610` |

## Grouped monster messages (#915)

The engine writes the subject of a message about several monsters of one race
as "N <plural>" (`mon-msg.c:333-345`: "3 cave spiders start moving
faster."). `guess_race_name` took every name without "The " for the player
ghost, race `r_max - 1`, which in 4.2 is Morgoth (`mon-init.c:1792-1810`), so
those messages were lost (seed 2008390085, borg-zoo#596). At 1 the count and
the plural (monster.txt's `plural:`, or `plural_aux` undone, `mon-desc.c:27-36`)
name the race, and "N monsters" is an unseen group. A grouped death or blink
("3 cave spiders die.") removes up to N known monsters of the race, not one
(`grouped_count`, `borg_update.rs`; review of #943). With this section the
registry holds **2398** parameters (`track-p` `72651d25` plus
`kill_grouped_names`). Compiled 0; shipped 1
in `harness/borg.txt` (P8): every non-unique race of `monster.txt` (523)
reads back from its grouped subject, with a count of 2 or 15 and with
" (offscreen)" (`grouped_subjects_of_every_engine_race`), and seed 2008390085
plays the same keys, state and core trace (danger at every think) with the
switch off or on, both on the zoo's game (`7f8c6b80`) and on `track-p`.

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `kill_grouped_names` | 0 | flag | 0–1 | `borg_flow_kill.rs:1368` |

## Traps that cut the way back (#1067)

The Half-Elf Warrior 1868115537 (borg-zoo run 45070528012, track-p
`206cf4e7`, the same keys on `7a466d73`; diegoami/borg-cemetery#138, study
`lvl1-deaths-trackp-206cf4e7`): four steps from its up staircase, at 31/31 HP,
it set off a poison pit that filled the only corridor back. Below 60 HP every
known trap is a wall to the flows (`spread_blocked`: C's "Avoid Traps if low
level -- unless brave"), so the staircase became unreachable ("Bored but
unable to flow to up stairs.", 24 times), `borg_flow_cost_stair` went "off
leash" (#1062), and it explored on into a blinding gas trap and died 5 steps
from the stairs. New module `borg_trap_way.rs`, run in the dungeon think
after the attack and wear checks, before the item flows. All switches are
compiled 0. **Shipped** by the owner on 2026-11-23 before a zoo
measurement ("merge but set the values to try"): `trap_recover = 1`,
`trap_way_back = 1`, `trap_leave_level_count = 2` in `harness/borg.txt`
(`trap_leave_near_count` stays 0). Smoke plays the same keys and state as
before (one trap note added in smoke-mage-2). The values are hypotheses
until borg-zoo measures them (RULES 14).

A trap is **set off** when the engine prints one of trap.txt's activation
messages (`msg`, `msg-good`, `msg-bad`, `msg-xtra`; `hit_trap`, trap.c) or
"You set off the %s!" (`do_cmd_disarm_aux`, cmd-cave.c:842-845); a unit test
checks every trap.txt message is read. Messages another source also prints
(the fire blow's "You are enveloped in flames!", "The ground shakes.") count
only when the Borg then stands on a known trap. The kind it names (a pit, a
spiked or poison pit, a blinding or confusion gas trap) is remembered by grid
for the level.

1. **Recover at the stairs** (`trap_recover`). Below `trap_recover_max_hp`
   max HP, a trap that hurts (at the next think: HP below the maximum,
   poisoned, cut, blind, confused or stunned) stops exploration: the Borg
   flows to the nearest staircase it may take (up unless descent is forced;
   down only when not rising and not refused, `more_refused`; refusing traps
   as today), cures or rests there (`borg_recover` first, else `R&`), takes
   it at the first threat (danger above 0 on it), and explores again whole.
   No such staircase in reach: it rests where it stands (danger 0, not
   hungry), curing first. The hook runs after the attack and the wear
   checks, before the item flows, so an item cannot pull a hurt Borg away
   (review of #1086).
2. **Reopen the way back** (`trap_way_back`). When a spread from every known
   staircase that refuses traps does not reach the Borg and one through them
   does, the first trap of that route is cleared before anything else: from
   the adjacent grid `D` (disarm) when the engine's chance (the skill less
   depth/5, at least 2; physical for pits and gas, the lower skill for an
   unknown kind) is at least `trap_disarm_min_percent`; else, only while rule
   1 or 3 wants the stairs now (a walk leaves the trap where it is, and the
   Borg would cross it back and forth to explore), `W` (walk onto it,
   `CMD_JUMP`) when its kind is known and its worst cost (a pit 12 HP, a
   spiked pit 48, a poison pit 84 counting cut and poison turns, gas 0) is
   below the current HP; else, hurt, it rests first and disarms whole. Not
   adjacent, it follows the flow through the traps (`GOAL_MISC`). Blind,
   confused or hallucinating it rests first; without light it leaves the
   light check to act. After `trap_disarm_max_tries` attempts on one trap
   the rule gives up (play is then as today). With the switch on, a flow may
   leave a trap the Borg stands on (after a `W` onto a trap that stays) but
   enters no other (`trap_underfoot_open` in `spread_blocked`). The probe
   counts only the staircases rule 1 may take.
3. **Leave a trap-dense level** (`trap_leave_level_count`,
   `trap_leave_near_count`). Below `trap_recover_max_hp`, the level's n-th
   distinct trap set off, or the m-th within `trap_leave_radius` of the
   Borg's first grid on the level (a separate threshold: every trap near the
   arrival is also one of the level), makes it leave by the nearest staircase
   it may take once it reaches one, whole first when rule 1 is on (the owner:
   "the form of a cursed level"). A trap is placed at its own grid: a `D` or
   `W` at its target (this module's or `borg_play_step`'s disarm); a walk
   where the Borg then stands (a confused step may be turned,
   cmd-cave.c:1299-1312); a teleport rune at the step's grid (`goal.g`, one
   grid from the Borg when the message came) unless it was confused, so a
   rune set off twice is one trap. A trap it cannot place (a disarm message
   with no target, a confused teleport) is not counted. The cut-off probe and
   the walk back seed the free staircases first, an occupied one only as the
   stair flows' #597 fallback.

`trap_recover_max_hp` is 60, the core's own line for a known trap and above
every CL1-6 character; #1061's stair_scum threshold (25) would not cover this
Warrior (31, then 57 HP). Per class with `trap_recover_max_hp__<class>`.

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `trap_recover` | 0 | flag | 0–1 | `borg_trap_way.rs:341` |
| `trap_recover_max_hp` | 60 | max HP | 1–10000 | `borg_trap_way.rs:389` |
| `trap_way_back` | 0 | flag | 0–1 | `borg_trap_way.rs:285` |
| `trap_disarm_min_percent` | 50 | percent | 2–100 | `borg_trap_way.rs:625` |
| `trap_disarm_max_tries` | 10 | attempts | 1–1000 | `borg_trap_way.rs:610` |
| `trap_leave_level_count` | 0 | traps | 0–100 | `borg_trap_way.rs:343` |
| `trap_leave_near_count` | 0 | traps | 0–100 | `borg_trap_way.rs:344` |
| `trap_leave_radius` | 10 | grids | 0–250 | `borg_trap_way.rs:466` |

### Chests: the engine's disarm chance (#1726)

The Priest 514583778 of borg-zoo run 47013395228 (`track-p` `d6a9412c`), a
CL3 Half-Troll at full HP on DL1, tried to disarm a Small wooden chest nine
times in a row (game turns 30,540 to 30,620). Every try set off its
`LOSE_CON` needle (`DAMAGE 1d4`, `DRAIN_STAT:CON`,
`lib/gamedata/chest_trap.txt:51-57`) and the stat drain killed it, with 6
Cure Light Wounds, 3 Cure Serious Wounds and 4 Phase Door unused. The
inherited rule (`step_take`, C's `borg-flow.c:787-789`) read the device skill
(`BI_DEV - pval >= borg_chest_fail_tolerance`, 7), and nothing stopped it
after a trap went off.

The engine (`obj-chest.c:659-724`, `do_cmd_disarm_chest`) uses
`SKILL_DISARM_PHYS` for physical traps, `SKILL_DISARM_MAGIC` for magic ones
(`magic:1` in chest_trap.txt: only the summoning runes), their average for
both; divides it by 10 blind or without light, and again confused or
hallucinating; and takes `diff = skill - pval`, at least 2, as a percent
chance. A try disarms when `randint0(100) < diff`; failing that, a second
roll at the same chance is a harmless "You failed to disarm the chest.", and
otherwise the trap goes off. So a try sets the trap off with probability
(1 - diff/100)². The chest's pval is the set of its trap bits (locked 1, gas
2, the needles 4 and 8, summoning 16, paralysis 32, explosion 64), and also
its difficulty.

- `chest_disarm_engine_chance = 1`: a known trapped chest is judged by that
  chance, never risky when the player is trap-safe
  (`player_is_trapsafe`, `obj-chest.c:718-724`).
  - The chest judged is the one the engine's `D` selects on the grid,
    `chest_check(CHEST_TRAPPED)` with the engine's own `ignore_item_ok`
    (`engine::known_trapped_chest`), not the top of the pile.
  - The skills are the engine's effective ones (`player->state.skills`:
    the current level, stats, gear and hunger; `BI_DISP` and `BI_DISM`
    follow the highest level reached and ignore hunger). Darkness is the
    engine's `no_light`. The kinds of trap come from the engine's
    `chest_traps` list (`engine::chest_trap_kinds`).
  - The Borg disarms only when a try sets the trap off at most
    `chest_trap_fire_max_percent` of the time (25: a chance of 50 or more,
    as `trap_disarm_min_percent` for floor traps).
  - A chest refused even without the blind, dark and confused penalties is
    given up for the level; one refused only for them waits.
  - The engine's `D` takes a known trapped chest of its grid before a floor
    trap (`cmd-cave.c:890-891`), so a floor-trap `D` at such a grid is
    judged the same way and not pressed when refused.
  - Confused next to a known trapped chest it would not disarm now (over
    the risk limit, or given up, with either switch), the Borg sends no
    Alter (`+`) or open: the engine turns three confused commands in four
    (`player_confuse_dir`) and Alter or open would reach the chest
    unjudged. Melee and the flow's attack walk into the monster (`;`), a
    door waits, the twitch and `need_alter` steps drop `+`, and a chest is
    not opened.
  - Confused, with either switch on, the Borg sends no chest `D` at all: the
    engine may turn it onto another chest around the Borg
    (`cmd-cave.c:902-908`), one given up or over the limit. It waits for the
    confusion to pass.
  - Confused next to such a chest and next to a known closed door or floor
    trap (with no monster on it, which a walk attacks first, and a trap only
    when not trap-safe, since a trap-safe walk does not disarm), a walk the think queued is replaced by a hold (`,`): the engine
    may turn the walk onto the door or trap (`cmd-cave.c:1299-1312`), where
    it becomes an Alter (`1066-1083`) whose own confusion roll may turn it
    onto the chest (`958-992`). Every other command (a cure, an escape, a
    missile) is kept (`borg_chest::hold_confused_walk`, after the dungeon
    think in `borg_think`).
  - 0 = C's rule on the device skill and `borg_chest_fail_tolerance`.
- `chest_give_up_after_trap = 1`: "You set off a trap!" (printed only for a
  chest, `obj-chest.c:720`) gives up the chest it came from for the level:
  - the chest the Borg's own `D` was noted at (any rule; the engine's
    choice on that grid), forgotten at the next dungeon think, after the
    command's messages;
  - else (a confused command, an Alter, a walk the engine turned into an
    Alter at a known door or trap, `cmd-cave.c:1079-1083`) every known
    trapped chest on or next to the Borg's grid, the only grids those
    commands reach.
- A chest given up is worth nothing as a take (`borg_new_take` and the take
  already noted, only when that take is the chest: another object on its
  grid keeps its value), a goal to take it ends, and `step_take` neither opens nor
  disarms it (a step onto its grid walks there, as for a refused chest
  before).
- A chest is its grid, kind and pval (its traps). An identical chest
  elsewhere is not given up. A chest a monster carries off is copied by the
  engine (`mon-move.c:1424-1449`), so it is judged afresh where it is
  dropped, within the same risk limit.
- Not covered by the risk check: a confused step the engine turns onto a
  known door or trap and whose Alter it turns again onto a chest (two
  confused rolls); its "You set off a trap!" still gives the chest up.
  Opening a chest with unknown traps (`o`) sets them off without that
  message and is out of scope.

For the Priest: disarm 25 + 12 × 3 / 10 − 5 = 23 before Dexterity, a needle
of pval 8: a chance near 15%, the needle going off about 72% of tries. The
device skill it was judged on was at least 25 − 8 = 17 against 7. Shipped on
(RULES 28); the play before #1726 is `0`, `25` (unread), `0`. Not measured:
the threshold is a hypothesis. A chest whose traps are not yet known, and the
search for them, are unchanged.

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `chest_disarm_engine_chance` | 1 | flag | 0–1 | `borg_chest.rs:167` |
| `chest_trap_fire_max_percent` | 25 | percent | 0–100 | `borg_chest.rs:238` |
| `chest_give_up_after_trap` | 1 | flag | 0–1 | `borg_chest.rs:167` |

## #895: devices as variety (town)

Owner, 2026-11-21 (#863, #895): "we are going to need space for other devices
so it is already a good list"; a found wand is kept, not sold; a Staff of
Teleportation only with spare gold. Checked before changing anything: a wand,
staff or rod was valued only by what it adds to the shared curves
(`supplies_of_kind`: its effects times its charges, times
`town_devices_percent`), so an attack wand competed with arrows and oil, whose
curves a quiver saturates. In 36 games (9 classes, 4 seeds, 200,000 turns)
the Borg sold 42 unidentified devices (by design since #470: an unaware device
is never used, so it is sold to learn the flavour), and of the identified ones
it sold only empty wands (0 charges: Slow Monster, Confuse Monster, Light,
Magic Missile) and wands on the worthless list (Darkness, Wonder).

- **`town_device_percent`** (compiled 0, **shipped 24**; per class with
  `@<class>`), with **`town_device_attack`** 10, **`_escape`** 5, **`_detect`** 5
  and **`_control`** 5 (charges). Above 0, `observe` adds one requirement row
  per situation a learned device answers, counted in charges (`DEV_ATTACK`:
  Magic Missile, Stinking Cloud, damage rods; `DEV_ESCAPE`: a Staff of
  Teleportation; `DEV_DETECT`: Detect Evil, Mapping;
  `DEV_CONTROL`: Slow, Hold, Confuse Monster, and Teleport Other, which keeps a
  monster away and is counted with them). A Staff of Detect Invisible feeds the
  prepared Detect Invisible row (#863), one copy a charge up to
  `town_prepared_invisible`, and no device row: a second row would count it
  twice (review of #898, F2). A Wand of Light's damage is `LIGHT_WEAK`, which
  hurts light-sensitive monsters only, so it does not fill the attack row (F6);
  the shared ATTACK curve counts it as before. The first N
  charges together are worth `town_device_percent` of the trip weight (24
  percent of 50,000 is 12,000, each of ten attack charges 1,200), nothing past
  them. Charges are scaled by `town_devices_percent` (the device skill by class,
  Warrior 75, Mage 150, ...), the same scale the shared curves use. A learned,
  charged device is therefore kept and bought as variety; an empty one supplies
  no charges and no value, a recharge being the next slice. Like the remedies
  it starts with `town_variety_min_depth` (the first level buys the staples).
- **`town_device_escape_min_gold`** (compiled 0, **shipped 3000**): below this
  purse after the urgent needs, a **Staff of Teleportation on offer supplies
  nothing**: neither its device row nor the shared `TELEPORT` escape curve (the
  review of #898, F10, measured that closing the device row alone removed only
  23 to 30 percent of a staff's value, and the staff was still bought if nothing
  better fit). A staff already carried is never touched (its supplies come from
  the kit), so it is never sold because the purse fell during a visit
  (`escape_gated`, `without_escape`, `carried_escape_charges`). Other things that
  fill the escape curve, a Scroll of Teleportation among them, are unchanged. The
  threshold is on the purse, not on the price (a staff costs 2000 base): 3000
  means "keeps about 300 after buying one", and a Borg with 2999 buys none though
  it could afford it. What the Borg pays is the base cost plus `cost x charges /
  20` (`obj-power.c`), so a Staff of Teleportation (5+d4 charges) is about 2700
  gold and a Wand of Magic Missile (6+d10 charges) about 310. By value per gold
  paid a staff (12,000 over 2700, about 4 a gold) comes far behind the cheapest
  device that fills a row, a Wand of Magic Missile (about 39 a gold; a Wand of
  Stinking Cloud is dearer, 400 base), so even above the floor it comes last.
- **One device per row.** A row's demand caps its value, so a second device that
  answers the same situation adds nothing on that row: a Staff of Detect Evil
  already fills the five detection charges, and a Staff of Mapping then adds
  next to nothing there. The variety is at most one device per situation, four
  devices, not a long list.
- **`town_phase_max`, `town_recall_max`, `town_invisible_max`, `town_teleport_max`** (#1503; compiled
  0 = off, **shipped 15 (Ranger 20), 5, 5, 8** (Teleportation and Teleport Level each); per class with `@<class>`). The Phase
  Door, Word of Recall and Detect Invisible curves are diminishing and never reach
  nothing, and gold left unspent is worth nothing (`borg_town_w_gold` 0), so a Borg
  with an unlimited purse kept buying: at the shipped knee (6, 80 percent a copy) the
  marginal Phase Door is still worth about 4,700 of a first copy's 4.5 million at
  the 30th and rounds to nothing only near the 40th. The planner now offers no more
  than this many of the kind in all, the pack's stack counted (`purchase_cap`,
  `capped_qty`: it clamps the shop's stock in the model's own `available` column, so
  a plan replays as it was scored), and never fewer than the kind's own reserve
  (`town_phase_reserve`, `town_recall_reserve`, `town_prepared_invisible`,
  `caution_reserve_escape_count`) with the wealth copies added. Two shops selling one kind each leave the same room, so a plan
  may overshoot by a stack. The urgent first Recall is not capped. Cure Critical
  Wounds and the poison cures have no such cap.
- **`town_wealth_<category>_from` and `_percent`** (#1503; compiled 0 = off; per
  class with `@<class>`), categories in the order of need: healing (restore life
  levels included), cures (poison, confusion, blindness, fear, cuts, stun, Remove
  Curse, the prepared confusion and fear rows; not the prepared poison rows), escape (Recall and the teleports included),
  protection (the resists, the combat buff), speed, stats (the stat potions), upkeep
  (enchantment, identification, recharging, gain experience, the restore-stat reserve,
  books, banishment, destruction) and all (every other row); **`_copies`** for healing,
  cures and escape; and **`town_wealth_gear_from`/`_percent`**. What a large purse
  wants, not linearly, on one ramp: nothing up to `_from` (the purse after the urgent
  needs), then the maximum times x*x/(1+x*x), x the gold past `_from` over `_from`
  (half at twice `_from`, nine tenths at four times). A rich Borg's budget never binds,
  so a ware is kept out by the pack slot and the weight it costs, and a met requirement
  stays met; so (1) the weight of every row of the category rises by `_percent` at most
  (`wealth_category`, `scale_for_wealth`; the staples' knee rows and the policy rows
  not; the Black Market's wares are valued by their effect, so they are in whichever
  category their effect is), and (2) `_copies` more Cure Critical Wounds (prepared
  row), remedies (the confusion and fear rows, not the poison rows) and Phase Door (reserve, and
  `town_phase_max` with it) are wanted, valued and not a carry floor (`wealth_copies`).
  Gear (`Need::Power`: armor, weapons, rings) rises by `town_wealth_gear_percent` at
  most, from the model's `WEALTH_POLICY` row. Shipped (placeholders, not derived from
  any purse): healing 3000/+100 percent/+4 copies, cures 4000/+100/+2, escape
  6000/+75/+3, protection 12000/+50, upkeep 16000/+50, speed 20000/+50, stats
  30000/+50, all 40000/+25, gear 5000/+100. The order of the thresholds is the order
  of need (`the_shipped_wealth_ramps_keep_the_order_of_need`). The Black Market's
  budget share (60 percent) and the 500 gold kept back are unchanged.
- **`town_wealth_curve_power`** (#1503; compiled and shipped 2, range 1 to 4). The
  steepness k of every `town_wealth_*` ramp (the owner: the curve is more important
  than the thresholds, which are calibrated later): the share of the maximum is
  x^k/(1+x^k), x the gold past `_from` over `_from`. Nothing at the threshold and half
  of the maximum at twice it whatever k; k sets how sharply it turns. The share, for a
  threshold of 3000:

| x = gold past threshold / threshold | purse (threshold 3000) | k=1 | k=2 (shipped) | k=3 | k=4 |
|---|---|---|---|---|---|
| 0.1 | 3300 | 9% | 1% | 0% | 0% |
| 0.25 | 3750 | 20% | 6% | 1% | 0% |
| 0.5 | 4500 | 33% | 20% | 11% | 6% |
| 0.75 | 5250 | 43% | 36% | 30% | 24% |
| 1 | 6000 | 50% | 50% | 50% | 50% |
| 1.5 | 7500 | 60% | 69% | 77% | 84% |
| 2 | 9000 | 67% | 80% | 89% | 94% |
| 3 | 12000 | 75% | 90% | 96% | 99% |
| 5 | 18000 | 83% | 96% | 99% | 100% |
| 10 | 33000 | 91% | 99% | 100% | 100% |

  k = 1 rises at once and saturates slowly; k = 2 starts gently and is nine tenths
  of the way at four times the threshold; k = 4 is flat until about 1.5 times, then
  steep, then flat. One value for every category, the copies and the gear.
- **`town_ccw_only_gold`** and **`town_no_clw_gold`** (#1574; gold; compiled 0,
  **shipped 2500 and 1000** (owner, 2026-11-30: "ship it on ..., and it stays on",
  then "merge with settings 1000 / 2500"); per class with `@<class>`). The healing tiers. Cure Critical
  Wounds (object.txt: cost 200, heal 60, cures blindness, cuts, poison, stun,
  amnesia, confusion) covers Cure Serious Wounds (70: heal 40, blindness, cuts,
  confusion), Cure Light Wounds (20: heal 20, blindness, cuts and confusion
  reduced) and Neutralize Poison (75).
  - **Gold left:** `Budget::gold` (the purse after the urgent needs and the gold
    reserve) less what the basics still lack after the urgent purchases, at the
    cheapest shop: the Phase Door and Recall reserves, the trip's food
    (`borg_town_food_trip` rations against `BI_FOOD`), and the light's fuel to
    `fuel_goal` (torches for a lit torch, Flasks of Oil for a lantern).
  - **Reserve:** the prepared Cure Critical Wounds row's target in copies
    (`town_prepared_ccw` plus the purse's extra copies), at least one.
  - **Covered copies:** carried, plus what the visit can acquire cheapest first
    under the solver's limits: the gold left, the Black Market's own budget, the
    weight and pack slots past the departure room (a new stack opens a slot), and,
    for the Home's copies, a Home move left (`acquirable`). `exploration_restock`
    counts without the weight allowance, which it buys past.
  - **Covered:** from `town_ccw_only_gold`, CCW alone; from `town_no_clw_gold`, CCW
    and CSW. When covered, the lesser kinds (CSW, CLW and Neutralize Poison; from
    `town_no_clw_gold` only CLW) are not bought, at a shop or from the Home.
  - **Carried copies** (owner: "only if there are spare slots, otherwise discard"):
    the fewest carried lesser stacks go whose slots and weight let the replacement
    fit past the departure room, any of them (not only the first in order), the least
    worth first among as many (CLW, Neutralize Poison, CSW); with room to spare, none. They are marked `home_unwanted` and are the first
    pack disposal, sold or dropped. When no number of them makes the replacement fit,
    the reserve counts as not covered.
  - **Not covered:** nothing carried goes, and the lesser kinds keep the copies of
    the first plan that fills the most of the reserve on today's room (CCW, then CSW,
    then CLW; CSW then CLW; CLW alone), on the offers that plan acquires. When the
    chosen plan has no CCW, no CCW is taken either, so a Home withdrawal cannot fill
    the room first. Each Home stack withdrawn counts one of the visit's Home moves
    (`town_home_max_moves`).
  - The allowances are on the candidates, and on a Home stack's `home_room` carry,
    which a withdrawal does not exceed; both are in the plan record, so a replay sees
    the tier. An urgent purchase keeps its copies. `exploration_restock` drops the
    offers it would refuse before the tier, and counts without the weight allowance.
    A hypothesis, not measured.

- **`town_multicure_percent`** (#1504; compiled 0, **shipped 24**; per class
  with `@<class>`). Above 0 a Rod or Staff of Curing or of Healing, or a Mushroom of Fast Recovery or Clear Mind (the
  wares the core uses; not a Staff of Cure Light Wounds or Second Sight, which it never uses), that answers several
  afflictions (poison, confusion, blindness, fear, cuts, stun: `reduction_cap`)
  supplies one unit of a row of its own (`MULTI_CURE`, after the policy row so
  an older record keeps its rows) for each affliction after the first, at most
  four. The row is a requirement of four units worth the percent of the trip
  weight each, so it has a ceiling and a second device adds nothing past it, and
  it is worth nothing until the dear rows are paid
  (`town_prepared_dear_after_recall`), so Recall, the staples and Cure Critical
  Wounds come first, except for what is already carried (the pack or the Home),
  which keeps its full bonus below the gate so a purchase that spends the purse
  under it is not sold or dropped. The gate reads the base targets, not the copies
  the purse adds: the Cure Critical Wounds row's and the Phase Door reserve's
  (#1550: with `town_wealth_escape_copies` 3 a rich Borg's reserve of three was
  raised to six, and three carried open the gate; the Cure Serious Wounds
  reserve's gate reads the same base. The setting ships 0 since #1550). A purchase is scored against
  the pack plus the Home whether it is carried or bound for the Home (#1550), so a
  Rod of Curing earns no bonus while a Staff of Curing is owned, wherever the staff
  is. A potion is not counted. At the object.txt costs (base,
  before the shop's markup): Staff of Curing 500 gold (blindness, cuts, poison,
  stun, confusion: four extra), Rod of Curing 1000 (the same), Mushroom of Fast
  Recovery 200 (stun, cuts, poison, blindness: three), Clear Mind 200 (confusion,
  fear: one), Staff of Cure Light Wounds 350 (blindness, cuts, confusion: two).
  Before it, a Rod of Curing earned its charges on the poison and confusion rows
  (two copies each at 8 percent, 32 percent in all) and the condition curves:
  about 0.03 percent of the trip weight a gold piece at 1000 gold, against 0.5 for
  a Detect Invisible (8 percent for 15 gold), a seventeenth. With the bonus (four
  extras at 24 percent, 96 more) it is 0.13, about a quarter: still behind the
  cheap staples, so bought with spare gold. The Black Market rules are unchanged
  (`borg_black_market_max_percentage` 60, 500 gold kept back). A hypothesis,
  not measured.
- **Two settings one character apart:** `town_device_percent` is the device
  rows' weight (shipped 24, this section); `town_devices_percent` (#666) scales
  every device's charges by the class's device skill (100, Warrior 75, Mage
  150). Setting the second to 24 by mistake is accepted and means "every
  device's charges count for a quarter", with the rows still off.
- Unit check (`a_charged_device_is_kept_as_variety`): a ten-charge attack wand
  is worth the target (12,000) against next to nothing on an ATTACK curve
  saturated by shots and flasks; each charge up to ten is worth the same and an
  eleventh nothing; the gate switches off below the floor, not at it, and not
  with one carried.
- Engine check, 36 games with the device rows on against off on the same
  build: mean CL 8.33 and 8.33, max depth 3.44 and 3.44, 3 of 36 stopped early
  in both; devices bought differ by one wand (a Wand of Stinking Cloud); the
  devices sold are the same 42 unidentified flavours, the empty wands and the
  worthless kinds. In games this short the Borg finds and affords few learned
  devices, so the check shows the rows run without a panic and change little,
  not what they are worth: the zoo pilot at 300,000 turns is the measurement.
- **Not done:** an unidentified device is still sold to learn its flavour
  (#470); keeping it would need the Borg to use it (aiming an unknown wand was
  removed in #470), or to learn it from the Magic shop's stock. An empty device
  is sold, not recharged (a Scroll of Recharging is 200 gold).

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `town_wealth_curve_power` | 2 | power | 1–4 | `borg_town_capability.rs:3053` |
| `town_wealth_healing_from` | 0 | gold | 0–10000000 | `borg_town_capability.rs:2326` |
| `town_wealth_healing_percent` | 0 | percent | 0–10000 | `borg_town_capability.rs:2671` |
| `town_wealth_healing_copies` | 0 | copies | 0–20 | `borg_town_capability.rs:2326` |
| `town_wealth_cures_from` | 0 | gold | 0–10000000 | `borg_town_capability.rs:2500` |
| `town_wealth_cures_percent` | 0 | percent | 0–10000 | `borg_town_capability.rs:2672` |
| `town_wealth_cures_copies` | 0 | copies | 0–20 | `borg_town_capability.rs:2500` |
| `town_wealth_escape_from` | 0 | gold | 0–10000000 | `borg_town_capability.rs:2420` |
| `town_wealth_escape_percent` | 0 | percent | 0–10000 | `borg_town_capability.rs:2673` |
| `town_wealth_escape_copies` | 0 | copies | 0–20 | `borg_town_capability.rs:2420` |
| `town_wealth_protection_from` | 0 | gold | 0–10000000 | `borg_town_capability.rs:2674` |
| `town_wealth_protection_percent` | 0 | percent | 0–10000 | `borg_town_capability.rs:2674` |
| `town_wealth_speed_from` | 0 | gold | 0–10000000 | `borg_town_capability.rs:2675` |
| `town_wealth_speed_percent` | 0 | percent | 0–10000 | `borg_town_capability.rs:2675` |
| `town_wealth_stats_from` | 0 | gold | 0–10000000 | `borg_town_capability.rs:2676` |
| `town_wealth_stats_percent` | 0 | percent | 0–10000 | `borg_town_capability.rs:2676` |
| `town_wealth_upkeep_from` | 0 | gold | 0–10000000 | `borg_town_capability.rs:2677` |
| `town_wealth_upkeep_percent` | 0 | percent | 0–10000 | `borg_town_capability.rs:2677` |
| `town_wealth_all_from` | 0 | gold | 0–10000000 | `borg_town_capability.rs:2678` |
| `town_wealth_all_percent` | 0 | percent | 0–10000 | `borg_town_capability.rs:2678` |
| `town_wealth_gear_from` | 0 | gold | 0–10000000 | `borg_town_capability.rs:2741` |
| `town_wealth_gear_percent` | 0 | percent | 0–10000 | `borg_town_capability.rs:2741` |
| `town_phase_max` | 0 | copies | 0–99 | `borg_town_capability.rs:3171` |
| `town_recall_max` | 0 | copies | 0–99 | `borg_town_capability.rs:3176` |
| `town_teleport_max` | 0 | copies | 0–99 | `borg_town_capability.rs:3170` |
| `town_invisible_max` | 0 | copies | 0–99 | `borg_town_capability.rs:3178` |
| `town_multicure_percent` | 0 | percent | 0–10000 | `borg_town_capability.rs:2627` |
| `town_ccw_only_gold` | 0 | gold | 0–10000000 | `borg_town_capability.rs:3298` |
| `town_no_clw_gold` | 0 | gold | 0–10000000 | `borg_town_capability.rs:3299` |
| `town_device_percent` | 0 | percent | 0–10000 | `borg_town_capability.rs:2500` |
| `town_device_attack` | 10 | charges | 1–99 | `borg_town_capability.rs:2501` |
| `town_device_escape` | 5 | charges | 1–99 | `borg_town_capability.rs:2501` |
| `town_device_detect` | 5 | charges | 1–99 | `borg_town_capability.rs:2502` |
| `town_device_control` | 5 | charges | 1–99 | `borg_town_capability.rs:2502` |
| `town_device_escape_min_gold` | 0 | gold | 0–10000000 | `borg_town_capability.rs:2481` |

## Black Market access and town reserves (#1103)

These are P9 candidates. The shipped settings are neutral during P8.

- **Ordinary Black Market purchases.** A candidate threshold of 6,000 gold
  minus 100 per character level opens the existing spending share at 3,000
  gold for CL30. The solver and plan record use the thresholded share.
  Urgent purchases and native checkout use the configured share under the
  existing spending cap. The live plan is recomputed on entering a shop.
- **Restore Life Levels.** The candidate reserve is one copy after reaching
  DL12 (grape jelly and nether worm mass), without repeatable restoration.
  The proposed 1,000-gold floor applies to preventive purchases. A potion
  already owned counts at any purse. The existing experience-drain value can
  still buy treatment below the floor.
- **Restoring mushrooms.** The candidate scores one Vigor or Purging at
  50 percent of one stat's restoration value from DL6, while no stat is
  drained and the mushroom could restore a stat below 18/100. Radiation
  eyes can drain Strength from DL3 (monster.txt). DL6 is a calibration choice.
  Unseen flavour does not reduce the reserve's unit count. This rule is for
  the town planner. Dungeon disposal is tracked with dungeon junking work in #846.
- **Mixed gain/loss stat potions.** The candidate flag excludes paid offers
  of potions the class will skip under its existing consumption policy.
  Ordinary permanent stat gains are priced as before.
- **One rule for the gain-one/lose-one potions** (#1371,
  `town_stat_trade_policy`, shipped 1). Brawn, Intellect, Contemplation,
  Nimbleness and Toughness restore and gain one stat and permanently lower
  another at random (`object.txt`; `effect_handler_LOSE_RANDOM_STAT`, which
  ignores sustains). A character wants one when its class drinks it
  (`borg_junk`'s table) and the expected gain reaches
  `town_stat_trade_margin_percent` of the expected loss. Both are measured in
  tenths of an engine table step (`player_stat_inc`, `player_stat_dec`): a
  point below 18 is a step, ten points of 18/xx are one. Each of the four other
  stats is lost with chance 1/4 and weighted by `town_stat_trade_weight_*`.
  The same answer prices shop offers, learned or not, decides whether a known
  pack or Home copy is sold or dropped in town, drinks a wanted copy on a quiet
  turn (`borg_use_things`) and limits junk cleanup to what is wanted. The stats
  are the permanent ones, `stat_max` (review of #1372): the potion restores
  the stat it gains before `GAIN_STAT` and the loss lowers another stat's
  maximum, so a temporary drain changes neither. The floor is a separate
  switch, `town_stat_trade_floor` (shipped 1): a known
  refused potion is not walked to, and, because the engine's `pickup_always`
  picks up whatever the Borg steps on, one in the pack is dropped (this stack
  only) on a quiet dungeon turn. The rest of the never-used list (#443) is
  not filtered on the floor: Treasure Detection and the junk potions still have
  dungeon uses. With neutral
  weights and the other stats above 18/10 (a loss of 10 tenths), the trade
  is even below 18 (a point for a point, accepted) and pays from 18 to
  18/66 (26.5 tenths expected at 18/00, 14.5 at 18/50, 10.5 at 18/66). From
  18/67 the expected gain falls under one step, except at exactly 18/90,
  which goes to 18/100. The weights and the margin are hypotheses.

- **Drink a Potion of Experience on purpose** (#1373,
  `item_use_drink_experience`, shipped 1). `object.txt` gives it `GAIN_EXP`
  200000 and no downside; the engine grants half, 100,000 experience, and
  nothing at `PY_MAX_EXP` whatever the level (`effect_handler_GAIN_EXP`). The
  town planner already values it (`GAIN_EXPERIENCE`), but only `borg_junk`'s
  quaff-to-destroy list drank it. With the flag, `borg_use_things` drinks a
  known copy next to the pure stat gains, on a quiet turn (danger here at most
  a tenth of current HP: the function also runs in the hungry path, before the
  caution checks), while the engine would grant experience. At the cap the
  planner values the potion at nothing too.
- **Drink a Potion of \*Enlightenment\*** (#1374,
  `item_use_star_enlightenment`, shipped 1). It restores and gains Intelligence
  and Wisdom permanently, maps and detects the level, and has no harmful
  effect; it was on `WORTHLESS`. With the flag, `borg_use_things` drinks a
  known copy on a quiet turn, at any depth while Intelligence or Wisdom is below
  18/100 or drained. With both capped and undrained it keeps only its mapping
  and detection, so it is saved for a dungeon level (it is drunk there on the
  first quiet turn) and the kind stays `WORTHLESS`: the planner does not buy it
  for the map and town would waste it. While a stat can gain, the kind leaves
  `WORTHLESS`: the planner values its `GAIN_STAT` rows and a carried copy is no
  longer sold or dropped as unwanted. The Rod of Restoration stays on
  `WORTHLESS`: no zap code.
- **One predicate for refused kinds** (#1375, `town_refused_kind_policy`,
  shipped 1). `refused_kind(st, tval, sval)` in `borg_town_capability.rs`
  answers for the never-used kinds (#443), the refused gain-one/lose-one
  potions (#1371) and, for the Necromancer (the only `PF_UNLIGHT` class), the
  Wooden Torch and the Scroll of Light (#1273). The shop's offers
  (`supplies_of_kind`), the pack and Home (`unwanted_home_item`,
  `borg_town_home::classify`) and the floor (`refused_take_kind`) ask it, so a
  Light scroll in Home or the planner's kit is sold or dropped in town like the
  other refused kinds. (A Necromancer already drops a carried Light scroll in
  the dungeon, `borg_discard_light_scrolls`, #1273; the gap was the planner,
  which valued it although it never bought one, and the Home classifier, which
  said `Renewable`.) The floor skips a kind a dungeon policy still uses:
  Treasure Detection with `item_use_idle`, the junk potions thrown with
  `attack_throw_junk_potions`. The effect-based harmful consumables (#1253,
  `borg_junk::harmful_item`) stay a separate rule: they read the kind's
  effects, not its tval and sval.
- **No cure for a covered affliction** (#1557, `town_covered_cures`, shipped
  1). `covered_afflictions` reads the durable protections: `PROT_BLIND`,
  `PROT_CONF` and `PROT_FEAR` from the race and class flags
  (`player.c:player_flags`, a level-30 Warrior's `BRAVERY_30` included) or the
  worn gear, and a verified permanent poison resistance: the race's, or a
  fully known worn item's, not `BI_RPOIS` (an unidentified item can carry the
  engine's exposure marker, #1145; review of #1565). Every engine
  source of these four afflictions checks that protection
  (`player-timed.c:player_inc_check`; no `TIMED_INC_NO_RES` names them).
  Stun is left out: a trap stuns through `PROT_STUN`. In `supplies_of_kind` a
  cure role of a covered affliction, and the Second Sight mushroom's
  telepathy (the core eats it only as a blindness cure), supply nothing,
  so the prepared rows and the multi-cure bonus lose them too; the item's
  other roles stay. A potion or mushroom left with no role (`covered_only`:
  Second Sight with `PROT_BLIND`, Boldness with `PROT_FEAR`, Neutralize Poison
  with poison resistance) is a `refused_kind`: not bought, sold or dropped in
  town, cleared from Home, not walked to on the floor. Nothing is cached, so
  taking off the gear brings the cure back. Hypothesis, not measured.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `town_black_market_min_gold` | 0 | gold | 0–10000000 | `borg_town_budget.rs:332` |
| `town_black_market_level_delta` | 0 | gold per level | 0–100000 | `borg_town_budget.rs:333` |
| `town_restore_life_min_depth` | 12 | level | 1–127 | `borg_town_capability.rs:6809` |
| `town_restore_life_min_gold` | 0 | gold | 0–10000000 | `borg_town_capability.rs:1811` |
| `town_restore_stat_min_depth` | 0 | level | 0–127 | `borg_town_capability.rs:6266` |
| `town_restore_stat_percent` | 0 | percent | 0–10000 | `borg_town_capability.rs:2527` |
| `town_second_stat_potions_by_class` | 0 | flag | 0–1 | `borg_town_capability.rs:1765` |
| `town_stat_trade_policy` | 0 | flag | 0–1 | `borg_town_capability.rs:270` |
| `town_stat_trade_margin_percent` | 100 | percent | 0–10000 | `borg_town_capability.rs:346` |
| `town_stat_trade_weight_str` | 100 | percent | 0–10000 | `borg_town_capability.rs:343` |
| `town_stat_trade_weight_int` | 100 | percent | 0–10000 | `borg_town_capability.rs:343` |
| `town_stat_trade_weight_wis` | 100 | percent | 0–10000 | `borg_town_capability.rs:340` |
| `town_stat_trade_weight_dex` | 100 | percent | 0–10000 | `borg_town_capability.rs:340` |
| `town_stat_trade_weight_con` | 100 | percent | 0–10000 | `borg_town_capability.rs:341` |
| `town_stat_trade_floor` | 0 | flag | 0–1 | `borg_town_capability.rs:617` |
| `town_refused_kind_policy` | 0 | flag | 0–1 | `borg_town_capability.rs:378` |
| `town_covered_cures` | 0 | flag | 0–1 | `borg_town_capability.rs:416` |

## Breadth-first exploration from the staircases (#1080, #1085)

The owner (2026-11-23): "it seems to me that the borg explores depth-first,
but a safer way would be breadth-first." C's `borg_flow_dark` takes the first
of five methods that finds a target, and every one measures from the Borg:
in a corridor the nearest unknown grid is the next one ahead, so the Borg
follows the corridor to its end. At `explore_breadth_first = 1`, while the
Borg's maximum HP is below `explore_bfs_max_hp`, both exploration calls (near
and far) use one method instead (`borg_flow_dark_breadth_first`, the first
piece of #1080, split out as #1085):

1. one spread from every known staircase, up and down, over known grids
   gives each grid its **ring**, its flow steps from the nearest staircase;
   a grid the spread does not enter (an unknown grid, rubble, a vein, a
   known trap below 60 HP) is one more than its nearest entered neighbour;
2. the candidates are the interesting grids of the whole known map (methods
   3–5's, reachable, and method 1's torch-lit ones) within the leash
   (`borg_get_leash`, where C's distance test applies, measured from that
   nearest staircase, not from the farthest up one);
3. the nearest ring *d* is explored first (`plan`): all the candidates from
   *d* to *d* + `explore_bfs_slack` are goals of one spread, so the flow leads
   to the one nearest the Borg (the tie-break). A path may not cross a grid
   of a ring farther out than *d* + slack, or than the Borg's own when it
   stands farther out (its way back passes there): no target is reached
   around behind the Borg's back. With no path, the next ring (at most 16
   per think);
4. a staircase newly seen (`borg_update`), or a monster newly tracked, in
   view or not (`borg_flow_kill`), drops a committed exploration flow, so the
   next think plans again (reviews of #1088);
5. only the candidates the Borg can reach (one spread from the Borg, through
   no grid past the return leash, as the route) enter the plan, so rings it
   cannot walk to do not use up the 16 tries.

While the "wandered too far" return leash of `borg_think_dungeon` applies
(`return_leash_with`: 3 x CL + 14 from the nearest up staircase, by `distance`; with `flow_leash_any_stair`, #1062, the walking steps to the nearest staircase of either kind),
no target and no path grid lies past it. Without that, a target near a down
staircase but past the return leash sent the Borg out and back: 622 returns
in 20 games against 65 for the control, and one Necromancer at CL3 on DL1
after 100,000 turns.

Under boosted bravery (avoidance above HP: the flow then crosses unknown
grids and known traps), and when the Borg itself has no route to a known
staircase (none known, a
teleport into an unexplored region, a known trap across the only way back,
#1067), C's methods run as before (review of #1088: the stair side's
candidates no longer stop them). When no candidate is left within the
leashes, neither call explores, and the think is marked exhausted (#1098;
owner, 2026-11-23: "once there is nothing to explore, take the stairs"):
`borg_leave_level` takes the stairs then, as when the level timer is up,
before the secret-door search, with the same exit as the mixed walk (below). Behind
`explore_bfs_leave_when_done` (compiled 0, shipped 1); at 0 the Borg stays
until the level timer or another reason to leave, as before.

**C's own exploration** (#1098, owner 2026-11-23, option 2 of the
secret-door searches). In the 20 replays of the PR, after the breadth-first
exit, 578 of the 587 secret-door searches were C's: characters above the
breadth-first threshold, whose far exploration had found nothing while no
reason to leave applied yet. At `explore_c_leave_when_done = 1` (compiled 0,
shipped 1: owner, 2026-11-23, "merge it but with all settings on"), when the far methods (4 and 5; method 5 scans the whole known
map within the leash) find nothing, the think is marked exhausted.
`borg_think_dungeon` then calls `borg_leave_level` right after the far
exploration, before the door-finding spell and the secret-door search. The
exit is the same as above: the other direction if a random one is out of
reach. If no staircase can be taken, the level is released and the search
runs as before (a secret door can be the only way to an up staircase). The
mark waits while the Borg is impaired: confused, blind or hallucinating,
under boosted bravery, or in an invisible-attacker episode. Then exploration
and the stairs fail for its state, not the map. In the replays, a confusion
trap and an invisible attacker each released a whole level that way, and C
then stayed stuck for thousands of turns. The note is
`# Flowing toward dark-bfs (ring d) at cost n`.

**The threshold by level and class** (owner, 2026-11-23): breadth-first
applies while max HP < `explore_bfs_max_hp` + `explore_bfs_hp_per_level` x CL,
both values per class (`__<class>`). The engine gives a character its hit die
(race + class, `player-birth.c:999`) at CL1 and `randint1(hitdie)` more per
level (`:295`), so the delta sets how many levels the switch lasts. A delta
near a quarter of the class's mean gain keeps a level or two more for the
frail races (Hobbit, Kobold) than for the sturdy ones (Half-Troll). A delta
of half the gain makes the threshold grow almost as fast as the HP of a small
hit die: a Hobbit Mage would stay breadth-first to CL12.

**The shipped list** (owner, 2026-11-23: "ship it like that ... turn it on by
default": `explore_breadth_first = 1` in `harness/borg.txt`, these values in
the class files; compiled 0, so a profile without them plays C's order). It is
not measured yet (RULES 14): borg-zoo compares it with the control. For each class, the
target is the last CL with at least one DL1 death per 100 games that reached
it, in #1080's pooled table. That table pools every build, and recent runs are
5–10 times lower, so the cut at 1 per 100 is itself a hypothesis. The delta is
a quarter of the Human mean gain, and the base puts the threshold halfway
between the mean max HP at the target and the next CL (CON ignored). The owner
then raised every `explore_bfs_max_hp` by 10 (2026-11-23: "increase those
explore_bfs_max_hp by 10") and lowered them by 3 ("reduce those numbers ...
by 3", #1110's PR); the table gives the shipped values and the levels they
reach:

| class | hit die (Human) | target CL | `explore_bfs_max_hp` | `explore_bfs_hp_per_level` | Human through | all races through |
|---|---:|---:|---:|---:|---:|---:|
| warrior | 19 | 1 | 28 | 2 | CL2 | CL1–3 |
| mage | 10 | 4 | 32 | 1 | CL6 | CL4–9 |
| druid | 12 | 4 | 33 | 2 | CL6 | CL4–9 |
| priest | 12 | 3 | 28 | 2 | CL4 | CL3–7 |
| necromancer | 12 | 3 | 28 | 2 | CL4 | CL3–7 |
| paladin | 16 | 2 | 31 | 2 | CL3 | CL2–4 |
| rogue | 14 | 3 | 33 | 2 | CL4 | CL3–6 |
| ranger | 15 | 4 | 41 | 2 | CL5 | CL4–7 |
| blackguard | 18 | 1 | 27 | 2 | CL2 | CL2–3 |

The race delta of #1061's threshold (`__<race>`) is not part of this change:
the suffix is #1061's, and this threshold takes it when that lands.
borg-zoo measures the shipped list against `explore_breadth_first = 0`, and
the arms of #1085 (`explore_bfs_max_hp` 20, 25 and 30). With this
section the registry holds **2448** parameters (`track-p` `57d47863` plus the four
below).

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `explore_breadth_first` | 0 | flag | 0–1 | `borg_flow_dark.rs:902` |
| `explore_bfs_max_hp` | 25 | hp | 0–10000 | `borg_flow_dark.rs:905` |
| `explore_bfs_slack` | 0 | steps | 0–250 | `borg_flow_dark.rs:1269` |
| `explore_bfs_hp_per_level` | 0 | hp per level | -100–100 | `borg_flow_dark.rs:906` |

## Only goals the exploration flow can enter (#1189, #1227)

A treasure vein is "interesting" to `borg_flow_dark_interesting` (dig the
gold) and `borg_flow_dark_reachable` accepts it once known floor lies next
to it, but the step onto it is never taken: `borg_play_step` tunnels into
walls and seams only when the goal is not `GOAL_DARK` ("Don't dig walls and
seams when exploring"), and the stair-anchored orders explore under
`GOAL_DARK`. The flow therefore commits beside the vein and gives no step,
silently; the next ring aims at the other candidates, and when the Borg
walks back the plan starts at the vein again. Borg261124143216, a Half-Troll
Warrior at CL1, walked the six moves `444666` between (113,44) and (110,44)
on DL1 for 4,000 turns (23 times in a row from turn 4,472; zero danger,
nothing learned): ring 10 was the vein at (109,44), west of the corridor,
ring 11 the vein at (114,45), south-east of it. The loop breaker (#1153)
saw nothing: the cycle needs four grids, and its window counts three.

At `explore_stepable_goals = 1` (compiled 0, **shipped 1**), the shared
candidate check admits only unknown grids, rubble and closed doors. Both
the stair-anchored and legacy `GOAL_DARK` flows use that check. When the
legacy scans find no reachable goal, `explore_c_leave_when_done` can hand
off to the stair policy (#1098). Intentional vein digging uses its own flow.
At 0, eligible veins and vault walls remain exploration goals.

In #1227, a CL22 Half-Elf Paladin on DL4 had outgrown mixed exploration.
With the original stair-anchored filter enabled, legacy exploration still
routed back to the vein at (189,34) after each five-step spastic search.
The regression follows the legacy flow from (186,30) to a reachable
unknown grid on the recorded map with the filter enabled. At 0 it follows
the five steps back to the vein approach (189,33) and observes the refusal.
With the frontier sealed and a usable up stair placed in the crop, the
enabled filter lets the legacy scans report exhaustion. The stair policy
then routes to the up stair and queues `<`.

The refusal itself is no longer silent, in either setting: a flow whose step
would have to dig notes `# Exploring: the goal at (y,x) needs a dig; no
step` (`borg_play_step`, C's methods included), so the next vein deadlock
shows its cause in the log. The four-grid net is #1190 (not decided). The
registry now holds **2524** parameters, 2523 on track-p `0e43d00f`.

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `explore_stepable_goals` | 0 | flag | 0–1 | `borg_flow_dark.rs:120` |

## Out of the stair-anchored exploration and the leashes when stranded

The owner's issue: "Get out of breadth first search or mixed search if
teleported or the stairs to go up is unreachable", and, added to it, "also
get out of any leash". Breadth-first and mixed exploration (#1085, #1098)
and C's leashes all measure from the known up staircases, so a Borg that a
trap or a Teleportation threw across the level, or that has no walk over
known terrain to any up staircase it knows, is held to a point it cannot
use. (Without a route to any staircase the stair-anchored orders already
fell back to C's methods; this adds the up staircases alone, and the
leashes.)

At `explore_stair_exit_stranded = 1` (compiled 0, **shipped 1**), the Borg
is *stranded* (`borg_leash::stranded`), in the dungeon, when
- a teleport has happened on this level, for the rest of it: its own
  Teleportation, Teleport Self, Portal or Shadow Shift, a teleport trap, or
  a jump of `flow_leash_recall_min_jump` grids or more with no cause the
  Borg knows. Phase Door and Dimension Door never count; or
- up staircases are known and the Borg has no walking route over known
  grids to any of them (checked at each update, shared with the leash's step
  map), for as long as that holds; or
- no up staircase is known on the level, for as long as that holds (#1711,
  below).

While stranded, breadth-first and mixed exploration plan nothing (C's
methods explore), and no leash applies: the exploration leash
(`borg_get_leash` reads 250, `borg_flow_far_from_stairs_dist` and
`borg_leash::beyond` are never beyond), the pick-up and kill "far while
near" filters, C's door-search leash, and the return leash ("Return to
Stair"; a walk back this leash started ends at once). At 0 nothing changes.
It does not read Recall: that is `flow_leash_teleported_recall`.

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `explore_stair_exit_stranded` | 0 | flag | 0–1 | `borg_leash.rs:206` |
| `explore_stranded_down_anchor` | 1 | flag | 0–1 | `borg_leash.rs:230` (owner, 2026-12-07: see below) |

### No up staircase known (#1711)

The owner (2026-12-02), after two Track P DL1 deaths of borg-zoo run
46960055294, both far from any staircase on a level where no up staircase
was known: "When no upstair ladder is known on the level, remove all kind
of leash and switch to standard movement (no breadth first or mixed)", and
"explore_stair_exit_stranded should also cover the situation when the borg
does not know where the up ladder is".

So `explore_stair_exit_stranded = 1` also strands the Borg, in the dungeon,
while no up staircase is known on the level (`st.stairs.less` is empty),
with the consequences above; C's leashes are off too. A known down
staircase is no anchor (the #1705 stair bounce still uses it to leave); on
DL1 the town's up staircase counts like any other. Once an up staircase is
known and reachable, the leashes and the stair-anchored exploration apply
again (unless a teleport stranded the level). With connected stairs a
descent creates an up staircase underfoot (`cmd-cave.c:137`,
`gen-util.c:433`), so a level reached going down starts leashed; this
acts on levels reached going up (the arrival is a down staircase, as after
a #1705 bounce), by a trap door, by Recall or without connected stairs,
until an up staircase is seen. Not measured. The play before #1711 is the
specimen before it (`ea2e855d`): no setting restores it alone.

### A down staircase as the anchor (`explore_stranded_down_anchor`)

Owner, 2026-12-07, after Gnome Ranger 1517990203 and Elf Rogue 842608791
(main `76da49c5`, T1 of borg-zoo#1010): both arrived on a level by an up
staircase, so on a down staircase with no up one known, were stranded at
once, and explored with C's methods until a monster killed them far from the
arrival (far from the arrival: a reading of the logged positions). With `explore_stranded_down_anchor = 1` (compiled and
shipped 1) a known down staircase anchors the no-up clause: a Borg that
knows a down staircase and no up one is not stranded for that reason, and
the stair-anchored exploration and the leashes stay on. The rings of the
mixed and breadth-first exploration already spread from the staircases of
both kinds; the leashes follow `flow_leash_any_stair` (shipped 1). A
teleport on the level and known up staircases with no route to them strand
it as before. The flight is then the Borg's own: with no up staircase known
it may take the down staircase (`caution_flee_up_first` holds
only with a free up staircase known). Not measured.

## The up staircase first in a flight (`caution_flee_up_first`)

Owner, 2026-12-07: first "when in mixed search, give max priority to up
ladder, if available", then "in general always try to see if the up stairs
can be reached, when fleeing, independently of stage. Only when the up stairs
is deemed unreachable, give up". `choose_stairs` sets `stair_more` for any
fleeing Borg and for any scary level ("Its ok to go one level deep if evading
scary guy"), and the standing-on-stairs take presses `>` on a down staircase
underfoot whatever the flee flow was walking toward. In both deaths above the
flight was walking to the arrival up staircase (cost 6 and 12) and took a down
staircase on or beside the way, bounced DL2 and was stranded on the new level.
With `caution_flee_up_first = 1` (compiled and shipped 1)
`rising_holds_flee_descent` (#557) also holds in any flight (`goal.fleeing`)
or with a scary monster in view, at any stage, while at least one known up
staircase has no monster on it and the Borg can walk to one over known grids
(`borg_leash::reaches_any`: one step map from the free up staircases, whether
or not `explore_stair_exit_stranded` is on; review of
#1781, P2: the earlier gate took "free" from one set of staircases and
"reachable" from another) and the descent is not forced
(`birth_force_descend`): `choose_stairs` sets no `stair_more`, the flee flows
(`borg_flow_stairs`, the both-stairs and down-stairs flows,
`flee_known_down_flow`) skip the down staircases, and `stairs_allowed` (#1153)
does not take one underfoot. The exceptions are #557's: a flight at or above
the HP in danger here, and, with `caution_rising_hold_min_hp_percent`, a hurt
one. "Unreachable" is exactly: no free up staircase can be walked to over known
grids (none known, all occupied, or the free ones cut off), or a forced
descent; a monster standing in the way does not count, the Borg
meets it as in any flight. The gate does not depend on the exploration mode, so
stair scum, mixed exploration, a walk home and any other stage are covered. Not
measured. It is
independent of `explore_stranded_down_anchor`: a Borg with a free up staircase
known holds to it whether or not it is stranded, and one with none known (a
Borg that arrived going up) may still take a down staircase in a flight.

## Stair scum for every class until level 5 (owner, 2026-12-07)

Shipped `stair_scum_max_hp` 1000 (the parameter's ceiling; the Druid's 30 is
1000 too) and `stair_scum_max_level` 4, 3 for a Warrior (`__warrior`): the
mode ends when the character reaches level 5, a Warrior's at 4, and the old
24 HP cutoff no longer ends it. Ranger 1517990203 (25 max HP at CL3) and
Rogue 842608791 (26 at CL4) had left the mode, at their last "Stair scum"
notes in turns 16,440 and 14,314, long before the deaths. Not measured: the
zoo arm with `borg_param_stair_scum_max_hp` 24 (Druid 30) and no warrior
override is the control.

## Small kobold scary to level 4 at most (owner, 2026-12-07)

`scary_monsters.txt`: `small kobold | 2-4` (it was `5-8`, the C list). The
class limits are the range's tough end 2 for Warrior, Paladin and Blackguard,
3 for Ranger, Rogue, Priest and Druid, 4 for Mage and Necromancer: a CL4
Rogue no longer flees an 8 HP monster whose one blow is 1d5. (Both
characters of the borg-zoo#1010 deaths were CL3 when they fled one, so at 2-4
they would still flee: Ranger and Rogue are scared to level 3.)

Owner, 2026-12-07 (after trying the removal): "make it run away from it while
stair scumming, 2-4". The range is the stair scum's levels (the scum runs to
level 5, a Warrior to 4), so the scare applies in the scum and ends with it;
with `caution_flee_up_first` the flight goes to the up staircase, not down.
There is no separate "while scumming" condition in the list.

## A smaller breeder trail (owner, 2026-12-07)

`caution_breeder_trail_turns`, `_radius` and `_steps` ship 20, 4 and 15
(compiled and `harness/pborg.yaml`), down from 60, 8 and 40: "reduce that
too". The trail-size pilot of borg-zoo#1010 (run 47895478632, classes-18, the
normal world and breeders-x8) played 20/4/15 and 8/3/6 against 60/8/40: no
death in the normal world in any arm, one death in breeders-x8 in each arm, one
rescued and one newly killed pair against the world's control for each smaller
setting, CL5 by 100,000 turns 17 (60/8/40), 15 (20/4/15) and 16 (8/3/6) in the
normal world. Descriptive at 18 starts; not measured as better or worse. The
`20/4/15` middle setting was picked, not `8/3/6`.

## More food and light while breadth-first exploration applies (#1110)

The owner (2026-11-23), after #1085 shipped breadth-first exploration on: "I
guess we should plan a little more food and light if we do that". The order
walks back toward the stairs between targets, so a trip of the same depth
takes more game turns. The live town planner (`borg_town_capability::observe`)
sizes food from the trip (`journey.turns / borg_town_food_turns` rations,
never below the five-ration floor) and light from the larger of the trip and
`town_light_reserve_turns` (20,000 shipped); both floors usually dominate, so
lengthening the trip alone would buy nothing more.

While breadth-first exploration would apply to the character
(`breadth_first_applies`: `explore_breadth_first` on and max HP below
`explore_bfs_max_hp` + `explore_bfs_hp_per_level` x CL, asked in town too),
the food target, floor included (`food_curve`), and the light goal, reserve
included, are `explore_bfs_food_percent` and `explore_bfs_light_percent` of
today's. Compiled 100; shipped 150 (owner: "a little more"): 7.5 rations
instead of 5, and 30,000 light turns instead of 20,000 (two more torches).
Not measured (RULES 14). The smoke Priest buys 3 torches and 7 rations.

One goal for every reader (review of #1113): `borg_light::fuel_goal` gives
the scaled light goal to the planner's curve, to the torch replenishment that
runs before other shopping (`borg_town_shadow`), and to the dungeon guards
that keep fuel from being thrown (`borg_fight_attack`) or junked
(`borg_light::keep_fuel_stack`). Without that, the replenishment stopped at
20,000 turns and combat could throw the oil bought for the extra 10,000.
Both percents are at least 100, so the five rations `borg_prepared` asks for
stay planned.

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `explore_bfs_food_percent` | 100 | percent | 100–10000 | `borg_flow_dark.rs:920` |
| `explore_bfs_light_percent` | 100 | percent | 100–10000 | `borg_flow_dark.rs:920` |

## stair_scum (#1061)

The owner's proposal from the level-1 death review of `track-p` `206cf4e7`
(borg-zoo run 45070528012; borg-cemetery study
`studies/lvl1-deaths-trackp-206cf4e7`): an exploration **mode** for a
character with few hit points, "they can go back to the stairs faster than
any character can come at them". With this section the registry holds
**2461** parameters (9 added to `track-p` `40c1c963`). `stair_scum` is compiled 0 and **shipped 1** in
`harness/borg.txt` (owner, 2026-11-23: "ok let us merge with those settings"),
with the owner's `byclass` arm of borg-zoo#721: `stair_scum_max_hp = 20`, slack
per class in `harness/pborg.yaml` (Druid and Necromancer 1, Mage and Priest
2, Ranger and Rogue 3, Paladin and Blackguard 4; the Warrior with the mode off),
the level rate at its default 50. It ships before the zoo's pilot reports; the
pilot (all arms explicit) is pinned to `0d09e318`, which ships it 0. Every number is a hypothesis (RULES 14): borg-zoo
measures arms at a threshold of 20, 25 and 30, then per class. The design
follows Codex's review on #1061 (the attacks on the way counted, the
engine's light, every step checked, the unplaced door sound).

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `stair_scum` | 0 | flag | 0–1 | `borg_stair_scum.rs:161` |
| `stair_scum_max_hp` | 25 | HP | 1–1000 | `borg_stair_scum.rs:168` |
| `stair_scum_max_hp_race_delta` | 0 | HP | -100–100 | `borg_stair_scum.rs:168` |
| `stair_scum_max_level` | 4 | character level | 0–50 | `borg_stair_scum.rs:222` |
| `stair_scum_restock_light_turns` | 250 | fuel turns | 0–100000 | `borg_stair_scum.rs:218` |
| `stair_scum_speed_ratio` | 2 | actions per player action | 1–10 | `borg_stair_scum.rs:619` |
| `stair_scum_contact_damage` | 4 | HP per attack | 1–1000 | `borg_stair_scum.rs:621` |
| `stair_scum_slack_steps` | 0 | steps | 0–50 | `borg_stair_scum.rs:642` |
| `stair_scum_slack_per_hp_tenths` | 0 | tenths of a step per max HP | 0–100 | `borg_stair_scum.rs:643` |
| `stair_scum_slack_per_level_percent` | 50 | percent of a step per level | 0–1000 | `borg_stair_scum.rs:645` |
| `stair_scum_alarm_turns` | 100 | game turns | 0–10000 | `borg_stair_scum.rs:1090` |

**When.** In the dungeon, max HP below `stair_scum_max_hp` (the class's value)
plus `stair_scum_max_hp_race_delta` (the race's: the race suffix `__<race>`
is new with this task, docs/ZOO-INTERFACE.md), and no monster detection the
exploration uses (review of #1090): a Rod of Detection in the pack or the
Detection spell (`borg_light.rs` zaps and casts them with no level gate), or
Detect Monsters from `light_detect_evil_spell_min_level` on (the Mage's 10 in
the shipped `borg.txt`; or with `light_detect_dark_entry`). Reveal Monsters
(cast only against an invisible attacker), Detect Invisible and Detect Life do
not count.

The current profile and compiled defaults set `borg_param_stair_scum_max_hp`
to 24 and `borg_param_stair_scum_max_level` to 4. The level setting is
inclusive and uses the highest character level reached. Low-HP
stair-scumming stops when the Borg reaches level 5 at the shipped setting.
Changing either setting in `pborg.yaml` changes the corresponding limit.
The level cap is an owner-selected hypothesis pending Zoo measurement. For
replays, 0 removes the cap. The early light return uses 250 fuel turns as a
starting hypothesis, matching the existing torch maintenance threshold.
`borg_param_stair_scum_restock_light_turns: 0` disables the early return.
The ordinary low-light return uses `borg_param_restock_light_turns`.
Both light thresholds ship at 250 and can be tuned independently.

**Safe grids** (`borg_stair_scum.rs`, `Map`). *s(g)* is the walk from *g* to
the nearest known staircase the Borg will take (up unless descent is forced;
down when prepared for the next depth and not rising: one rule for the area,
the walk back, the level change and the departure on a threat) over known
floor, no closed door (an open costs a turn and may fail) and no known trap
(below 60 HP the flows treat a known trap as a wall), 8-connected, through no
grid a monster stands on (so a monster in a shortcut leaves the open detour as
the walk); a staircase a monster stands on does not count;
an unknown grid or rubble counts one step past its nearest walkable
neighbour. *g* is safe when a monster first seen *D(g)* grids off survives
being outrun: `attacks_on_retreat` lets it act `stair_scum_speed_ratio` times
per player action, and `ratio - 1` times before the Borg's first action
(`game-world.c:1033-1067`: monsters with more energy act before the player);
each action closes a grid or attacks, each step opens one, and nothing acts
after the stair command. The walk is safe while those attacks times
`stair_scum_contact_damage` (per round of blows) stay below the current HP.
*D(g)* follows the engine's light whatever `cave_light_engine_radius` says:
`cur_light - 1` (`cave-view.c:658`), a Necromancer's unlight `1 + level / 6 -
cur_light` (`cave-view.c:777-779`); on a known lit (`BORG_GLOW`) floor grid,
one less than the Chebyshev distance to the nearest grid a monster can come
from unseen (unknown, dark or a door, next to the lit floor), when longer;
behind a closed door 1, and the open costs one action more. A Wooden Torch
(`LIGHT_2`) in a dark corridor at 12 HP against a +10 monster at 4 per attack:
1 step; a lit room grid 8 from its nearest dark entry: 7.

**The dial** (owner, 2026-11-23: "a tunable parameter to make it less
strict"): `stair_scum_slack_steps` lets a grid lie that many steps beyond the
strict safe walk (the survival test counts the walk that many steps shorter).
At 0 the count above; the torch at 12 HP: 1 step at 0, 2 at 1, 3 at 2 (the
owner's "two or three steps"). The zoo picks it (arms at 0 to 3). A rate
makes it grow with the character (owner, 2026-11-23: "a rate to make the scum
dependent on hp/class"): `stair_scum_slack_per_hp_tenths` adds a tenth of a
step per point of max HP (1: 12 HP one step, 24 HP two), per class and per
race like every parameter. And by level (owner: "slack grows by decile by level, say 50
means that druids at level 3 get to slack 2"):
`stair_scum_slack_per_level_percent` adds that percent of a step per character
level above 1, rounded down (50 with a Druid's slack 1: 1 at CL1, 2 at CL3, 3
at CL5). The three add up: steps + max HP × tenths / 10 + (CL − 1) × percent /
100. Its default is 50 (owner, 2026-11-23: "stair_scum_slack_per_level_percent:
50 as default"): with `stair_scum` 0 it does nothing, so play is unchanged;
with the mode on, the strict count of the review holds at CL1 and loosens by
a step every two levels.

**The stair side** (re-review of #1090): a grid is also unsafe when a monster
from the frontier nearest its staircase (an unknown grid or a closed door next
to the walk), acting `ratio - 1` times before the Borg and `ratio` times after
each of its steps but the last, reaches the staircase before the Borg does
(`cut_off`, timed on the real walk: the slack shortens only the damage
budget). The walk back steps over the same grids (`step_home`), never
through a closed door, and a committed departure walk resumes before the
return.

**The safe area** is every safe walkable grid joined to a staircase through
safe grids. The dark flows (`borg_flow_dark_1..5`) keep only the candidates in
it (unknown grids and doors next to it, safe themselves), nearest the
staircase first, and when the nearest lies farther out than the Borg it walks
back onto the staircase before taking it (no chaining outward along one
corridor); the item and monster flows (`take_select`, `scum_select`,
`borg_flow_kill`) skip targets outside it; `borg_flow_old` refuses any
voluntary step (flights excepted, resumed flows included) that leaves it
without coming nearer the staircase. After caution, a Borg outside it walks
back all the way onto a staircase.

**Doors.** A door it opens: one step back toward the staircase (or a turn's
wait, on it), then a turn's wait, then it goes on. A known closed door seen
open next to the area, which the Borg did not open: it walks onto a staircase
and stands there for `stair_scum_alarm_turns` game turns. "You hear a door
burst open!" names no grid (`mon-move.c:1269`): if no changed door is seen by
the next think, the same.

**Leaving.** Nothing left in the area (after the exploration flows): it takes
a staircase, on DL1 down first when prepared for DL2, deeper up first, down
only when prepared for the next depth. On a staircase it rests there (no walk
to a recovery grid), and a threat of `caution_stairs_leave_danger_percent` of
its HP that the fight race (`fight_before_flight`, before caution) did not
take is left by the staircase under it (`leave_stairs_on_monster`).

**No route.** No staircase known, or none the Borg can walk to over known
trap-free grids: the dark flows keep the candidates nearest a known staircase
as the crow flies (all of them when none is known), nothing is chased, no
step is refused, until a route exists (#1062, #1067).

**With breadth-first exploration** (#1080/#1085, `explore_breadth_first`,
shipped 1 on `track-p`): below its own threshold it replaces dark-1..5 with
`borg_flow_dark_breadth_first`, ring by ring from the staircases. With
`stair_scum` on too, that method gets the same map: its candidates must be in
the safe area (`Map::admits_target`), the return to the staircase between
targets applies (`return_before`), and `step_allowed` bounds its steps. The
two thresholds are separate (`explore_bfs_max_hp` and `stair_scum_max_hp`).

**Not done here:** the fight race on the damage quantile (#1077; the existing
race, on the mean, decides).

| `explore_bfs_food_percent` | 100 | percent | 100–10000 | `borg_flow_dark.rs:920` |
| `explore_bfs_light_percent` | 100 | percent | 100–10000 | `borg_flow_dark.rs:920` |

| `explore_bfs_hp_per_level` | 0 | hp per level | -100–100 | `borg_flow_dark.rs:906` |

## The holes in C's stair leash (#1062)

From the level-1 death review of track-p `206cf4e7` (borg-zoo run
45070528012; borg-cemetery#138). C's two stair leashes have three holes:
they count only up staircases, so a Borg that arrives on a down staircase
has no leash; with no staircase known or reachable there is no leash
(`borg_flow_cost_stair` returns 0, "go off leash"); and the exploration leash
measures the farthest up staircase (`borg_flow_dark`, C bug 31). A teleport
can also throw a CL1 Borg far from every staircase it knows. Six parameters
(the registry now holds **2475**, 2469 on track-p `91dd0d0a`), read in
`leash_holes` (`borg_flow.rs`) and used by `borg_leash.rs`. Every switch is
compiled 0, which is C's play. **Shipped on** in `harness/borg.txt` with the
values of the zoo arms (owner, 2026-11-23: "merge with the values to try"):
`flow_leash_any_stair = 1`, `flow_leash_unknown_stair_steps = 20`,
`flow_leash_teleported_recall = 1` (5, 30, 12). That is borg-zoo#719's
`leash3` arm, unmeasured (RULES 14), and smoke-borg-rs is re-recorded.
None acts in town, where C's leashes never act (town has no up staircase).

With a switch on, distances are **walking steps over known terrain**
(`terrain_steps`, a breadth-first search over the Borg's map, once a think
for each set of sources): no wall, rubble or unknown grid, and no monster,
trap or danger, which are what the Borg meets on the way, not the way. An
unknown target grid (the dark flow's) is one step past its nearest reached
neighbour. So a monster near a staircase, at the arrival grid or in the
corridor back does not hide it, and an unexplored gap is not a shortcut
(review and re-review of #1087).

- **`flow_leash_any_stair`**: the exploration leash (the far-from-stairs
  check of the dark, kill and take flows, take_select's own stair check and
  the vein flow's) takes the steps from the nearest known staircase of
  either kind, as do the early "far while near" filters of take_select and
  the kill flow. The return leash ("Return to Stair", 3 x CL + 14) starts on
  the steps to the nearest of them (a staircase across a wall is not near),
  ends ("Close enough", under 3) on them only for a return it started (the
  depth correction's climb ends on C's distance to an up staircase), starts
  only on a walk the stair flows can plan (at most 249 steps; one that
  becomes unwalkable is dropped), bounds breadth-first exploration (#1085)
  the same way, and its
  walk back flows to the nearest staircase of either kind
  (`borg_flow_stair_both`) before the up staircases.
- **`flow_leash_unknown_stair_steps`** = N: with no staircase the exploration
  leash counts, or none reachable, it is N steps from an anchor: the grid
  where the Borg arrived on the level while its area is connected to it, else
  the landing of a jump with no known route back that the area is connected
  to (at most 16, the newest always kept). The early "far while near"
  filters measure walking steps too. The return leash has no walk to that grid and is
  unchanged.
- **`flow_leash_teleported_recall`**: up to `flow_leash_recall_max_level`, a
  teleport, by its cause: a teleport trap (the message) or the Borg's own
  Teleportation scroll, staff or activation, Teleport Self, Portal or Shadow
  Shift, always; its own Phase Door or Dimension Door, never; a jump of
  unknown cause (a monster's teleport-to) from `flow_leash_recall_min_jump`
  grids (12: Phase Door asks for 9 to 11, `TELEPORT:10` randomised by a
  quarter in `effect_handler_TELEPORT`; the trap and the scroll are
  `TELEPORT:M80` and `:M60`), that leaves every known staircase more than
  `flow_leash_recall_steps` steps away (or none known) reads Word of Recall
  at the first dungeon think at danger 0, after the fights that own the
  action.

The four named seeds, replayed from birth on track-p `bc215cf8` (which ships
`explore_breadth_first = 1`, #1088) with this change (100,000 game turns,
local, a lead only, RULES 14; keys.log sha256 prefixes):

| seed | character | shipped | `any_stair` 1 | `unknown_stair_steps` 20 | `teleported_recall` 1 | all three |
|---|---|---|---|---|---|---|
| 592754909 | Kobold Mage | alive CL5 `5d2d6844` | alive CL5 `fbeaff39` | = shipped | = shipped | alive CL5 `fbeaff39` |
| 645909552 | Dwarf Mage | alive CL5 `0bc0bf21` | alive CL4 `e634cb27` | alive CL4 `6e3f27ac` | alive CL4 `ff452067` | alive CL5 `4acd96d2` |
| 526144893 | Human Ranger | alive CL4 `c1d0ce93` | alive CL5 `4ec45594` | alive CL5 `e3622e2f` | = shipped | alive CL5 `4ec45594` |
| 1024822556 | Dunadan Druid | alive CL6 `f3d29211` | alive CL6 `90c0127a` | alive CL6 `224787c1` | alive CL4 `c5311c09` | alive CL4 `16838cba` |

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `flow_leash_any_stair` | 0 | flag | 0–1 | `borg_flow.rs:2815` |
| `flow_leash_unknown_stair_steps` | 0 | steps | 0–250 | `borg_flow.rs:2816` |
| `flow_leash_teleported_recall` | 0 | flag | 0–1 | `borg_flow.rs:2817` |
| `flow_leash_recall_max_level` | 5 | level | 0–51 | `borg_flow.rs:2818` |
| `flow_leash_recall_steps` | 30 | steps | 0–250 | `borg_flow.rs:2819` |
| `flow_leash_recall_min_jump` | 12 | grids | 2–250 | `borg_flow.rs:2820` |

## Deal with poison (#1140)

Poison costs 1 HP each world tick and stops regeneration (`process_world`,
game-world.c:513-519; `player_regen_hp`, player-util.c:468), while
`decrease_timeouts` lowers the counter by `adj_con_fix[stat_ind[CON]] + 1`
(game-world.c:282, 317-320; the table `player-calcs.c:686-725`, pinned by a
unit test). A poisoned Borg with no monster near still loses
`ceil(counter / (adj_con_fix + 1))` HP. The core held poison as a flag
(`BI_ISPOISONED`) and never compared that with its HP and the healing it
carries (zoo run 45121432449, track-p `1c071812`, borg-cemetery#146: the
Rogue 626789725, the Ranger 956247604, the Druid 799968561; #1134: the
Paladin 1200156945 died holding 2 Neutralize Poison). New module
`borg_poison.rs`, behind **one switch**, `deal_with_poison` (owner,
2026-11-23: "just one switch"), compiled 0. **Shipped on** by the owner on
2026-11-23 ("merge with deal_with_poison 1") in `harness/borg.txt`, before a
zoo measurement (borg-zoo#745); `smoke-borg-rs` re-recorded. At 0 play is
unchanged (smoke 4/4 identical to the old reference). Two values tune it.
All of it is a hypothesis until borg-zoo measures it (RULES 14).

**The C Borg** (574b618c, `src/borg/`) cures poison in `borg_heal` only at
HP below half and danger at most a fifth of the avoidance
(borg-caution.c:503-541: the spells, Neutralize Poison, activations, a staff
of Curing, mushrooms, then `borg_quaff_crit`), in an emergency at HP below 2
or a twentieth with the spells only (:544-560), and in `borg_recover` at a
75 % roll (cheap cures) or a 25 % roll (Neutralize Poison, CCW, ...;
borg-recover.c:146-262). It leaves the level at HP below half on a 25 % roll
(borg-caution.c:1920-1930). Its town goes to store index 3 when poisoned and
buys only there (borg-think-store.c:105-106, borg-store-buy.c:254), which in
4.2 is the Bookseller (store.txt: the Alchemist is index 4; the "temple" of
3.x); borg-rs already sends it to index 4. It never compares the poison
still to come with the HP.

The counter is read from the engine (`player_timed(TMD_POISONED)`), the
owner's choice for #1136, as `borg_town_capability` and `borg_fast_fragile`
already do. The healing carried counts each Cure Light Wounds (20 HP) and
Cure Serious Wounds (40 HP; `HEAL_HP` `dice:20` and `dice:40`, object.txt,
pinned by a unit test) at most `max HP - line`, what it restores drunk at B's
line (the next turn's poison plus `poison_late_drink_margin`; review of #1146:
`max HP - 1` credited 18 HP at max HP 19 where the drink at 3 HP gives 16).
A cure counts only when it is usable now: Cure Poison or Herbal Curing
castable (mana and fail rate, `borg_spell_okay_fail`), a charged rod or staff
of Curing that `borg_zap_rod` / `borg_use_staff_fail` would fire (their
`*_use_max_failure` limits, `device_would_fire`), a charged activation that
cures poison or is Cure Critical Wounds, a food or mushroom with
`CURE:POISONED` unless shapechanged (`borg_eat` refuses then), Neutralize
Poison or Cure Critical Wounds (reviews of #1146: a known spell without mana
counted, a rod or staff of Curing did not, the device probe read the equip
limits). Next to an awake poisoner a carried cure does not make E and C
stand aside: F declines there. Healing, *Healing* and Life are counted apart (F's last
resort); spells of healing are not counted at all (their mana is finite).
With `deal_with_poison` on:

- **A, the note.** While poisoned: the counter, its decay, the HP still to
  come, the HP, the healing carried and the verdict ("covered", "more than
  HP + healing by n", "a cure carried"), once per change.
- **F, a cure it carries.** Once the poison still to come is
  `poison_cure_pending_percent` of the current HP, a poison cure the Borg
  has is used at once, at any danger and with no roll: Cure Poison or Herbal
  Curing, a rod of Curing, an activation that cures poison, a food or
  mushroom with `CURE:POISONED`, Neutralize Poison, a staff of Curing, Cure
  Critical Wounds (the raw quaff: `borg_quaff_crit` keeps the last two) or
  its activation; Healing, *Healing* or Life only when the poison outlasts
  the HP and the CLW/CSW carried. Never next to an awake poisoner: it
  poisons again at once (the Paladin 1200156945 replay drank Neutralize
  Poison at HP 10/49 beside a blubbering icky thing, was poisoned again the
  next blow and died 20 turns sooner). It runs in `borg_caution` after E's step and
  before `borg_heal`. With a cure carried, B, C and E stand aside.
- **B, the late drink.** Poisoned, not cut, no cure, danger 0:
  `borg_heal`'s Cure Light and Cure Serious tiers hold the potion unless the
  whole heal fits under the maximum HP or the HP is at most the next turn's
  poison (ticks per turn from the Borg's speed) plus
  `poison_late_drink_margin`; at that line a CLW (else a CSW) is drunk
  directly (`late_drink`), since the tiers refuse a CLW at a large loss past
  `caution_clw_max_level`. Danger above 0 keeps today's tiers.
- **C, leave while it can be fixed.** In the dungeon, when the poison still
  to come is at least the HP plus the healing carried, the Borg starts
  leaving and fleeing and sets `rising` (each level climbs on); it reads
  Recall below DL1, or on DL1 with no known up staircase, only when the HP
  and the healing outlast Recall's delay: its longest, 34 world ticks
  (`15 + randint0(20)`, effect-handler-general.c:1145, counted down a tick
  at a time, game-world.c:709-711), or with no up staircase known its
  shortest, 15, and the flight Recall's monster exposure over that delay
  stays below the same budget, the HP plus the healing carried
  (`poison_recall_survivable`, #758/#880's model; the running poison is
  charged what it takes within the delay, plus new poison, at most a HP a
  tick). Otherwise it walks (reviews of #1146: Recall at 8 HP with 12
  poison to come; a 35 HP budget with a lethal monster near; the flight
  forecast charging the whole 34-tick delay against the HP alone refused a
  Borg at 25/25 HP with a CLW and no monster near).
- **The early fights wait.** `fight_before_flight` (attack on sight, the
  lone slow monster, the winning fight) runs before `borg_caution`; while
  poisoned it defers when an awake poisoner is next to the Borg, when F
  would use a cure, or when the poison is past the HP and the healing
  (`defers_early_fight`; review of #1146: the lone-slow attack kept hitting
  an adjacent poisoner).
- **D, the town triage.** In town, while the poison still to come is at
  least the HP: the town plan's first action (`borg_town_live::choose`,
  before the excess-copies trip) is a purchase at the Alchemist, from the
  Borg's record of its stock: a Neutralize Poison, else a Cure Critical
  Wounds, if affordable; else the Cure Light Wounds that make HP + healing
  exceed the poison (the executor caps the copies at the gold). At most 4
  triage purchases a visit. A bought cure is drunk outside the store
  (`town_cure`); a store is left when a drink is due. While it holds and
  `birth_no_selling` is on (list-options.h:90), nothing is sold (`kit_of`'s
  sale shop is none) and no excess trip is taken.
- **E, the poison fight race.** Poisoned, no cure, next to awake visible
  poisoners (a `POISON` blow): the turns to kill them (observed HP over the
  focused attack, #759), their damage a turn (`fight_incoming`) and the
  poison they add a turn (each hit `5 + 1d(rlev)`, mon-blows.c:683-684, at
  the blow's hit chance, times their actions per Borg turn, unless the
  temporary resistance is on; `BI_RPOIS` is not trusted, #1145) count with
  the poison already pending; when that reaches the HP plus the healing
  carried the fight is lost: leaving and fleeing, and a step out of reach of
  a poisoner that never moves (`best_step_away_from`, as #1125's) before
  any cure is drunk. A health or attack that cannot be estimated leaves the
  fight to the other rules.

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `deal_with_poison` | 0 | flag | 0–1 | `borg_poison.rs:213` |
| `poison_late_drink_margin` | 2 | HP | 0–100 | `borg_poison.rs:277` |
| `poison_cure_pending_percent` | 50 | percent of current HP | 0–1000 | `borg_poison.rs:403` |

## Mixed exploration from the staircases (#1080, #1098)

The owner (2026-11-23): "breadth-first, then mixed (fall back when they get
too far and explore another branch), then when they are on a level for which
they are fully prepared they can go depth-first"; "they do not get too far
from the stairs until they have covered everything that branches from them."
Breadth-first (#1085, above) is the first mode. At `explore_mixed = 1` the
second one, `borg_flow_dark_mixed`, applies to a Borg that breadth-first no
longer covers (its maximum HP at or above the class's threshold, or
`explore_breadth_first = 0`) and that is not yet prepared for its depth.
Both exploration calls (near and far) use it.

**Leash requirement.** The mixed walk requires C's exploring leash
(`c_leash_on`). It applies when the depth is at least the character level
less `flow_leash_depth_margin` and the character is below
`flow_leash_stairs_max_level`, or when the short-kit leash applies (#840).

**A cap by class** (owner, 2026-11-23: "explore_mix_max_clevel by class").
The mixed exploration level must be at or below `explore_mix_max_clevel`.
The table shows the original #1098 caps, based on #1080's pooled rates of
DL1 deaths per 100 games that reached each CL. Each cap is the level before
the first CL whose rate, and every later one, is at most 0.25. Priest and
Necromancer originally took 7 because their rates stayed above that threshold
through CL7. #1208 raised the shipped class caps by two levels. The compiled
value of 50 allows the full character-level range.

| class | DL1 deaths per 100 at CL3 / 4 / 5 / 6 / 7 | depth-first from | `explore_mix_max_clevel` |
|---|---|---:|---:|
| Warrior | 0.28 / 0.16 / 0.10 / 0.05 / 0.09 | CL4 | 3 |
| Mage | 2.18 / 1.51 / 0.45 / 0.26 / 0.16 | CL7 | 6 |
| Druid | 1.06 / 1.02 / 0.45 / 0.22 / 0.22 | CL6 | 5 |
| Priest | 1.61 / 0.70 / 0.31 / 0.29 / 0.46 | after CL7 | 7 |
| Necromancer | 2.17 / 0.45 / 0.95 / 0.37 / 0.59 | after CL7 | 7 |
| Paladin | 0.83 / 0.80 / 0.39 / 0.26 / 0.07 | CL7 | 6 |
| Rogue | 1.09 / 0.58 / 0.19 / 0.08 / 0.15 | CL5 | 4 |
| Ranger | 1.31 / 1.02 / 0.35 / 0.14 / 0.07 | CL6 | 5 |
| Blackguard | 0.67 / 0.63 / 0.11 / 0.14 / 0.23 | CL5 | 4 |

The table pools every build, and recent runs are 5–10 times lower, so the cut
at 0.25 is itself a hypothesis.

**Growth by level** (#1160; owner, 2026-11-23: "the mixed search is a little
spastic"; "all of them should grow in decpercentile by level (and class)";
"I would like the radius to start small and increase by level"; "make CL1
start from 10 maximum radius").
- **The formula.** `explore_mix_radius`, `explore_mix_step` and
  `explore_mix_max_radius` each grow by their `_dp` per mille per mixed
  exploration level above 1, linearly and rounded. `grow_by_level` computes
  value × (1000 + dp × (level − 1)) / 1000. With depth adjustment off,
  the level is CL.
- **Per class.** Each `_dp` takes `__<class>`; compiled 0 means no growth.
- **The level caps stay as #1098 shipped them.** Raising them by one, tried
  first, added back-and-forth on the 20 starts (straight-back steps 7.7% →
  9.2%) for no gain.

**Depth-adjusted level** (#1220, compiled 0, shipped 1). With
`explore_mix_depth_adjusted_level = 1`, the class cap and all three growth
values use `max(1, CL - DL + 1)` in place of CL. At DL1 the level is CL.
On deeper floors, a cap of 9 allows a character up to eight levels above
the current depth if the other gates pass. The existing leash still gates
mixed exploration, and the escape model still prices contact damage using
actual dungeon depth.

#1217 ships a separate DL2 readiness threshold, `prepared_dl2_min_clevel`,
at one level above each class's mixed cap and measures it in actual CL.
At DL2 with depth adjustment enabled, the two level checks overlap at
`CL = cap + 1`. At that level a character can pass both checks if the other
conditions hold. For a Priest, the mixed cap is 9 and that overlap is CL10.

**Settings shipped by #1160**

| | CL1 | CL3 | CL5 | CL7 |
|---|---:|---:|---:|---:|
| `explore_mix_radius` 3, `_dp` 300 (the radius it starts at) | 3 | 5 | 7 | 8 |
| `explore_mix_step` 3, `_dp` 100 | 3 | 4 | 4 | 5 |
| `explore_mix_max_radius` 10, `_dp` 500 (the cap) | 10 | 20 | 30 | 40 | borg-zoo#718's turns per (CL, DL) would turn
these into rates per turn.

**The walk.** It uses breadth-first's frame (`stair_frame`): each grid's ring
(flow steps from the nearest known staircase of either kind), the
interesting grids the Borg can reach, and the grids past the return leash.
1. **The radius.** *R* starts at `explore_mix_radius` and grows by
   `explore_mix_step`, up to a limit from the escape model of #1061:
   ⌊*D* / (*r* − 1)⌋ + ⌊max HP / *c*⌋ (`mix_limit`).
   - *D* = max(`explore_mix_sight`, the Borg's own light radius) is how far
     a monster is first seen.
   - *r* = `explore_mix_speed_ratio` is how many times as fast the depth's
     fast monsters are. It is 2 at DL1–5: Grip, Fang and cave spiders have
     `speed:120` (`monster.txt:1064,1083,1119`), 20 energy a game turn
     against 10 at normal speed (`game-world.c:68`). Such a monster first
     seen *D* grids away catches the Borg after it has walked
     *D* / (*r* − 1) grids toward the stairs.
   - *c* = `explore_mix_contact_damage` x the depth band (1 at DL1–5, 2 at
     DL6–10, ...) is the damage of one player turn in contact. The shipped 5
     is a 1d4 biter at speed 120, biting twice a turn (`monster.txt:1083,1119`).
     ⌊max HP / *c*⌋ is the turns of contact the Borg survives on the rest of
     the way.

   The limit is never below the start, never above `explore_mix_max_radius`,
   and never above C's leash (`borg_get_leash`) where that applies, so the
   walk never goes farther than today's. The shipped numbers give 8 steps at
   17 HP, 10 at 26 HP and 17 at 60 HP, against C's leash of 21 at CL4 and 27
   at CL6.
2. **Depth-first inside the radius** (`mixed_plan`). Every candidate within
   *R* is a goal of one spread, so the flow leads to the one nearest the Borg
   (C's choice). A path may not cross a ring beyond *R* or the Borg's own
   (`path_limit`), nor pass the return leash. A corridor is followed to its
   end while it stays inside *R*.
3. **Fall back and take another branch.** A branch whose frontier lies
   beyond *R* is parked: its grids are not goals, so the Borg walks back
   toward the stairs, to the nearest frontier still inside *R*.
4. **Grow only when the area is covered.** *R* is the smallest radius of the
   sequence that holds a candidate. It is not stored: each think takes it
   afresh, so a branch newly found near the stairs is covered before the
   walk goes deeper again. Larger radii follow as further tries, for goals
   the path limit cuts off (at most 16 tries a think; a radius whose goals
   and path limit repeat the last try's is skipped, review of #1117).
5. **When there is nothing more.** With no candidate within the limit, the
   walk is exhausted (`MixOutcome::Exhausted`, review of #1117), and so it
   is when there are tries but none gives a path (re-review). It marks the
   think, and `borg_leave_level` takes that as a reason to leave, like the
   level timer. The first leave call of the dungeon loop comes before the
   secret-door search and the direct monster flow. When the policy picked
   the direction at random (either allowed), a direction it cannot reach
   tries the other (re-review of #1117). If no staircase can be taken in
   any allowed direction (rising with no up staircase known, say), the walk
   stands down for that level and C explores for one
   (`release_after_failed_exit`).
6. **Edges.** With no route from the Borg to a known staircase (none known,
   a teleport, a known trap across the way back, #1067), or under boosted
   bravery, C's methods run, with C's leash (#1062). A staircase newly seen
   or a monster newly tracked drops a committed exploration flow, as with
   breadth-first (note `# New monster: planning the mixed exploration again
   (#1098)`).

The note is `# Flowing toward dark-mix (radius R of L) at cost n`. Not in
this change: #1098's point 6 (fight near the stairs or leave, and a Phase
Door that would land outside *R* or in never-seen grids is not an escape). It
is left to the fight race (#926), #1061 and the Phase Door switches of #1066.

The switch ships 1 (owner, 2026-11-23: "merge it but with all settings on"); its numbers are hypotheses (RULES 14). borg-zoo
measures `explore_mixed = 1` alone, with `explore_breadth_first = 1` (the
full ladder), and with two values of `explore_mix_contact_damage`. With this
section the registry holds **2489** parameters (`track-p` `a5cac1cd` plus
the ten below).

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `explore_bfs_leave_when_done` | 0 | flag | 0–1 | `borg_flow_dark.rs:1279` |
| `explore_c_leave_when_done` | 0 | flag | 0–1 | `borg_flow_dark.rs:1602` |
| `explore_mixed` | 0 | flag | 0–1 | `borg_flow_dark.rs:1375` |
| `explore_mixed_not_in_stair_scum` | 0 | flag | 0–1 | `borg_flow_dark.rs:1340` |
| `explore_mix_radius` | 5 | steps | 1–250 | `borg_flow_dark.rs:1453` |
| `explore_mix_step` | 2 | steps | 1–250 | `borg_flow_dark.rs:1454` |
| `explore_mix_sight` | 5 | grids | 0–250 | `borg_flow_dark.rs:1540` |
| `explore_mix_speed_ratio` | 2 | ratio | 2–10 | `borg_flow_dark.rs:1542` |
| `explore_mix_contact_damage` | 5 | hp per turn | 1–1000 | `borg_flow_dark.rs:1535` |
| `explore_mix_max_radius` | 30 | steps | 1–250 | `borg_flow_dark.rs:1455` |
| `explore_mix_max_clevel` | 50 | level | 1–50 | `borg_flow_dark.rs:1379` |
| `explore_mix_depth_adjusted_level` | 0 | flag | 0–1 | `borg_flow_dark.rs:1386` |
| `explore_mix_radius_dp` | 0 | per mille per level | 0–10000 | `borg_flow_dark.rs:1453` |
| `explore_mix_step_dp` | 0 | per mille per level | 0–10000 | `borg_flow_dark.rs:1454` |
| `explore_mix_max_radius_dp` | 0 | per mille per level | 0–10000 | `borg_flow_dark.rs:1455` |

## An overweight Mage's torches, cursed spares and stat curse (#1151)

A CL17 Gnome Mage stayed at **Slow (−12)** with 89,159 gold: 34 spare Wooden
Torches (74.8 lb), a cursed Lochaber Axe (25 lb) and a worn Hard Leather Cap
with sickliness and dullness (borg-cemetery scenario
`mage-overweight-cursed-kit-9221204`). Four things kept it there.

**The curse's stats were not the Borg's** (`trait_curse_stats`, compiled 0,
shipped 1). `borg_notice` took 5 off `BI_CSTR`.. for a worn sickliness, then
set `BI_CSTR`.. from the game's `stat_cur`, so the curse never reached
`BI_STR` and the weight allowance or the power model. On, the curse's
modifiers (`curse.txt`: dullness `INT[-5] | WIS[-5]`, sickliness
`STR[-5] | DEX[-5] | CON[-5]`, weakness `STR[-10]`, clumsiness `DEX[-10]`) go
into the additive stats where the stat rune is known, as
`player-calcs.c:calc_bonuses` adds a curse object's modifiers. Slowness and
annoyance already took their speed. The C Borg has the same defect (the
`BI_C*` changes in `borg-trait.c` are overwritten the same way).

**Plan schema 20** (no setting; a record keeps its schema, so older visits
replay as they were):

- *A stack keeps its reserves, and a fuel stack splits at the light
  reserve.* `Model::reserve_keep` counts the copies of a stack that every
  weighted reserve row it serves still needs once the other carried supply is
  counted (the light, Phase Door, ranged and Restore Life reserves, a first
  cure, a book). They are the stack's floor before any move is priced:
  stored, sold or dropped, the copies past it can go, never those. For light
  this is the light row (`fuel_keep` in the tests). It counts a copy's physical
  fuel (`KitItem::fuel`, a new kit column): the model spreads a flask stack's
  refuelling bottles over the whole stack, so six 7,500-turn flasks of which
  two refuel the lantern count 2,500 turns each. Before, the whole stack was
  skipped when all of it would undercut the reserve (`protects_fuel`), so 34
  torches stayed for a reserve four cover. The live executor drops a split
  fuel stack's planned copies only (`execute_outside`), as it does for
  Restore Life Levels; other drops stay whole.
- *Excess goes when the pack is over its allowance and the Home cannot take
  it.* The copies past a stack's floor (the light reserve,
  `town_store_keep_min`, the Restore Life reserve) are sold, or dropped
  without a buyer, the least valuable per weight first, until the pack is
  under its weight allowance. Only the copies that cover the deficit go
  this way (one 2.2 lb torch for a 1 lb deficit). A drop applies only to a
  fuel stack, the one split the executor carries out. Whenever a reserve sets
  the floor, a planned drop of any kind of stack the executor drops whole
  (anything but fuel, Restore Life Levels or a kind at its Home limit) is
  kept instead. Short only of the
  departure room, nothing is sold or dropped for weight.
- *A known-cursed spare is not protected as unknown over the allowance.* A
  pack item with a known curse (`KitItem::cursed_spare`, kit flag 128) that
  adds no power goes like any worthless item while the pack is over its
  allowance, with its other runes still unknown. An unknown item with no
  known curse stays protected so it can still be identified.
- *A Remove Curse scroll bought for a curse is not charged against the
  weight.* While the CURSE row has weight (`BI_FIRST_CURSED`),
  `borg_enchanting` reads it in town (`borg_decurse_any`). Overweight, the
  solver's weight repair took away even this 0.5 lb scroll. The exemption
  applies only while town enchanting would read it now
  (`reads_scroll_in_town`: `borg_enchanting`'s gates, not blind or confused
  and its town timer `enchant_town_max_turns` not run out, and
  `borg_read_scroll`'s, light and not amnesiac; recorded as the plan's
  `spells` bit 1), and only to the copies the row still lacks
  (`Model::decurse_copies`). Spares are bought by a later solve, at their
  carried weight.

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `trait_curse_stats` | 0 | flag | 0–1 | `borg_trait.rs:1346` |

## Home stock and town plan schemas 21–26 (#1241, #1269)

The shipped profile sets `borg_param_town_home_reserve = 1`. Set it to
`0` for a run using the earlier Home stock policy.

Plan replay uses the schema recorded in `v`.

- **Schema 21** from the Home reserve branch encodes `home_role` in bits 9–11 of the kit row's `flags`
  field. The values are 0 ordinary, 1 common, 2 renewable, 3 reject, 4 gear,
  and 5 device. The tenth field of each `wares` row is `home_value`. A
  positive value prices the offer as a reserve. Zero means no reserve value,
  and −1 suppresses optional purchases of a kind cleared as surplus during
  the visit. The schema 21 from #1239 instead has nine fields per ware
  and uses soft purchase weight.
- **Schema 22** uses the schema 21 layout and also applies the capability
  model's explicit reserve floor to renewable Home stacks. A weighted
  capability with negative demand supplies a floor. Renewable convenience
  stock can be cleared once its requirements are covered. Schema 21 replays
  use the original cleanup rule, which applies this floor to common stock.
  Schemas 4–20 keep their original layouts and planner rules.
- **Schema 23** uses the same layout. Role 1 represents useful intermittent
  normal-shop stock. Role 6 represents scarce consumables, and role 7 marks
  lighter gear when carrying capacity is tight. A positive `home_value`
  sorts first by priority, encoded in multiples of 2^40, then by the offer's
  capped marginal utility. Older records retain their original decisions.
- **Schema 24** uses the schema 23 layout when the Home priority rule and
  shopping while overloaded are both enabled.
- **Schema 25** adds a fourth bit to `home_role`. Roles 8, 9 and 10 mark
  optional melee weapons, priority potions and artifacts. About one third
  of Home slots is a preference for scarce supplies and useful devices.
  Full Home can replace the weakest optional gear, and the first stack of
  a priority potion can still claim space once that share is reached.
- **Schema 26** uses the schema 25 rules with shopping while overloaded.

## Committing to a brave stair walk (#1130)

The owner (2026-11-23), on a two-grid loop of the #1117 replays: "it must
definitely be fixed". Blackguard 312081895 (46 HP) stayed 60,000 turns
between two grids on a level whose staircases its ordinary flows could not
reach.
- **The stuck think.** It boosted bravery (`boost_bravery`: avoidance 92 for
  one think) and started a stair walk ("Goal_less, brave"), one step south.
- **The next think.** The avoidance was back at the HP. Continuing the walk
  failed: the shared flow buffer had been replaced by the think's other
  spreads, and the goal was cancelled. Exploration then took the step back
  north, to a target it could not step onto.

At `flow_brave_walk_commit = 1` (compiled 0, **shipped 1**), a stair walk
the brave think starts is committed (`Borg::brave_walk`):
- **Continuation.** `borg_flow_old` continues it with the avoidance it was
  spread with. When the old step does not go, it spreads the route again in
  the brave think's own order: any staircase while the return leash allows
  it (#1062), else an up one.
- **While:**
  - its last step is at most 3 thinks old;
  - it has steps left: the route's cost at the start, plus 10;
  - it is on its own level;
  - the danger here is at most half the HP. A monster that shows up is
    caution's.

Checked on the build where the loop reproduces (`433457a4`, with
`explore_c_leave_when_done = 1`):
- switch off: the loop, CL3 at 100,000 turns;
- switch on: the walk continued 159 times, "Spent too long" fell from 3,177
  to 11, levels visited rose from 76 to 180, and the game reached CL7 and
  DL3.

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `flow_brave_walk_commit` | 0 | flag | 0–1 | `borg_flow.rs:2151` |

## A general movement-loop detector (#1153)

The owner (2026-11-23): "yes file it", then "why would you ship it off by
default, no loopbreaker". Every loop found so far got a guard for its own
pair of decisions (#1108, #1133, #1152, #932). `loop_breaker` (compiled 0,
**shipped 1**, `borg_loop.rs`) is the net under them.

- **Detect** (`observe`, at the start of every dungeon think).
  - The Borg's grid is recorded when it moved (a rest is no move), with the
    grids of the map it knows, per level. The arrival on a level only seeds
    the position.
  - Any think on which the map learned something, or the danger here passes
    a quarter of the HP, clears the window, moved or not.
  - A loop is the last 16 moves (`LOOP_MOVES`) among at most 3 grids
    (`LOOP_GRIDS`).
- **Break** (`break_loop`, right after `borg_caution`, before any other
  flow), the first that applies:
  0. the staircase underfoot, if the Borg may take it;
  1. a walk to a staircase it may take, at the normal avoidance: up first,
     unless descent is forced; down only when fleeing or prepared for the
     next depth, as `borg_caution` decides;
  2. the same with the avoidance boosted to twice the HP;
  3. the loop's grids, staircases and the Borg's own excepted, closed to
     every spread (`spread_blocked`) and twitch for 20 thinks, so the flows
     route around them. If that would box the Borg in, the twitchy think's
     Phase Door instead (`twitch_phase`, at most 3 a level), else the stuck
     think.

  The walks of 1 and 2 are committed (`commit_loop_walk`). The breaker
  continues them itself every think while they are live and own their flow,
  and takes the staircase on arrival. A walk that is no longer live ends
  there: no ordinary step falls through. Without the commitment, the walk
  took one step and the loop came back. Without the continuation,
  `borg_flow_kill_aim` took the think back each time.
- **Note.** `# Loop detected: n moves among k grids since think t, the map
  unchanged; choices a / b / a / b; breaking it by ...`. The choices are the
  last decisions chosen (`core_trace::recent_choices`), so each new pair can
  still get a fix of its own.

Checked on #1130's loop (Blackguard 312081895, `433457a4`,
`explore_c_leave_when_done = 1`) with `flow_brave_walk_commit = 0`, so that
only the breaker acts (an earlier version of the breaker):
- off: the loop, 76 levels, "Spent too long" 3,177, CL3;
- on: 6 loops detected (choices `borg_flow_dark / boost_bravery_1`), 210
  levels, "Spent too long" 873, CL4.

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `loop_breaker` | 0 | flag | 0–1 | `borg_loop.rs:119` |
| `loop_moves` | 16 | moves | 1–250 | `borg_loop.rs:136` |
| `loop_grids` | 3 | grids | 1–250 | `borg_loop.rs:75` |

**The window, named (#1190).** The 16 moves and 3 grids were #1153's
guesses; they are now `loop_moves` and `loop_grids`, shipped at those values
(`harness/borg.txt`), so the zoo can measure a wider net without a code
change. The question (#1190): a four-grid aim-fail-return cycle — #1189's
`444666` walk, ring 10 the vein at (109,44), ring 11 the vein at (114,45) —
passes the shipped window untouched (four grids > 3) and had to be fixed at
the source (`explore_stepable_goals`, above). At `loop_grids = 4` the same
window sees it after 16 moves. The guards that keep the net quiet (the map
learning anything, danger above a quarter of the HP, a rest) clear the
window regardless of its width, so the wider net mostly admits the
aim-fail-return paces it exists for; the replays must still rule out the
legitimate walks that learn nothing en route (the mixed walk's branch
returns, committed stair walks). Measured through the zoo
(borg-zoo's request issue of #1190) before `loop_grids` moves: stuck games
(borg-zoo#732's flag), loops detected per game, and the decision pairs the
notes name.

The window's two knobs have a **supported region**: `loop_grids <
loop_moves` (the shipped 16/3, the arm 16/4). Distinct grids can never
exceed the window's moves, so at `loop_grids >= loop_moves` the grid test is
vacuous and the detector degenerates to "`loop_moves` quiet moves with the
map unchanged is a loop" — a 1-move profile would flag the first quiet move.
The registry checks each parameter's own range, so nothing rejects such a
profile at load; `borg_loop.rs`'s `is_loop_with` and its unit test pin the
degeneracy as a documented choice (review of #1205, finding P3).

## Emergency Speed (#913)

No speed rule could fire while the Borg fled. `borg_defend_aux_speed` is never
asked when fleeing, #469's `borg_fight_speed` only inside `borg_attack`, and
#504's cornered boost only without Phase Door. Seed 2008390085 (borg-zoo#596)
died to three hasted cave spiders carrying three Potions of Speed. Replays of
that game saved it with Speed drunk at any turn up to the fork with the
control (borg-cemetery study `fastfrag-cave-spiders-2008390085`). Above 0,
`borg_caution` drinks Speed (or casts Haste Self, at most
`caution_cornered_spell_fail` failure) underground and unhasted when the summed
one-action danger at the Borg's tile of the awake known monsters within the
radius that are faster by the margin reaches that percent of the HP
(`100 * danger >= max(HP, 1) * percent`).

- **Where in `borg_caution`.** The hook comes before the equipment swap, the
  strategic stair walks, the retreat and the escapes. It is not first: both
  healing paths (fleeing or not) can act before it, and earlier in the same
  function the #1140 poison-race branch can step away (and #1140's carried
  poison cure be used), and `immobile_step_away` (#646, #713) can take the
  turn; when not fleeing,
  `borg_defend` also stays earlier where enabled.
- **The speed test is a haste forecast.** A monster counts as faster when its
  `mspeed` plus 10 for an observed FAST (`forecast_monster_speed`) less the
  Borg's speed reaches the margin (at least 1). The engine's net speed also
  subtracts `2 * slow_level` for a slowed monster (`mon-move.c:1928-1938`); the
  rule does not, so a slowed monster can count as faster than it is.
- **Repeats.** A successful drink or cast sets the FAST timer and the Borg's
  fast flag, which suppresses the next attempt while it lasts. A failed Haste
  Self cast sets nothing and leaves the Borg eligible again on the next turn.
- **What depends on #941.** The rule reads the Borg's fast flag
  (`st.borg.temp.fast`), never `trait_timed_sync`. With #941 off it can fire
  before the game's first Potion of Speed; after that Speed (from any rule) the
  stale flag stays set and the rule returns at its guard. So only a drink
  after a game's first Speed needs #941's `trait_timed_sync = 1`.

- **`caution_emergency_speed_danger_percent`** (compiled 0, **shipped 0**:
  owner, 2026-11-23, of the cave-spider switches only #941's speed flag ships
  on). 50, the share #747's stair test ships
  (`caution_desperate_fast_danger_percent`), with radius 2 and margin 5, are
  the candidate settings to try; no measurement chose them. borg-zoo#652's
  `sync-speed` (#941 + 50/2/5) against `sync` (#941 alone): 0 of 18 games
  changed in the pilot, 1 of 90 in small, 21 of 270 in medium. All 22 changed
  games reach the cap in both arms and the death sets match. Max depth can move
  by more than one level (Elf Blackguard 2101309053: max DL2 to DL4). The zoo
  ran 50/2/5 together only: no other threshold was compared and no mortality
  change was measured. On the zoo's game with #941 on it
  fires once (76,970: a metallic green centipede, speed 120,
  `monster.txt:827-830`, adjacent; danger 24 at HP 39) and drinks Speed before
  the Phase Door the control reads there; both live to the cap. Potion of Speed:
  `TIMED_INC:FAST`, 20+2d10 turns (`object.txt:3429-3439`), +10 speed
  (`player-calcs.c:2176-2177`). The radius 2 and margin 5 stay as compiled. All
  three are hypotheses until borg-zoo measures them (RULES 14).

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `caution_emergency_speed_danger_percent` | 0 | percent of HP | 0–10000 | `borg_caution.rs:8344` |
| `caution_emergency_speed_radius` | 2 | grids | 1–20 | `borg_caution.rs:8348` |
| `caution_emergency_speed_margin` | 5 | speed points | 0–40 | `borg_caution.rs:8349` |

## Retired experiment: no retreat from a faster monster in contact (#916, #1490)

The account below describes the historical experiment. Reproduce it on its original specimen.

The strategic retreat steps toward a happier grid in view. From a monster
faster than the Borg the step buys less than it seems: the monster follows
within the Borg's own action. C's own test for a grid next to a faster monster
has no effect (its `break` leaves only the inner scan), and it reads the base
speed. Seed 2008390085 (borg-zoo#596) retreated one grid from hasted cave
spiders (+20 against +0) at HP 23 and HP 7, before Phase Door and the
outmatched cure. At 1 two vetoes apply:

- **Contact veto.** The retreat is refused while an awake monster record next
  to the Borg has a *haste forecast* at least the margin above
  `player->state.speed` (`player-calcs.c:2176-2187`, timed haste included).
  The forecast (`forecast_monster_speed`) is the observed `mspeed` plus 10 for
  an observed `MON_TMD_FAST`. It omits the engine's SLOW adjustment, which
  subtracts twice the SLOW level from the net speed (`mon-move.c:1928-1938`),
  so it is not a comparison with the engine's net speed: with margin 5, a
  monster of base speed 116 with SLOW level 2 against a speed-110 Borg vetoes
  at +6, though the engine's net difference is +2. The contact scan accepts
  any awake adjacent record, with no freshness (`kill.when`) or mobility
  (`RF_NEVER_MOVE`) check.
- **Danger veto.** The selected destination's danger at or above HP vetoes
  the whole retreat. It runs after the happy-grid destination is chosen, on
  that destination's predicted danger `b_p`, and returns from `retreat`: it
  filters no candidate (another destination below HP is not tried) and does
  not check the danger of the actual first step.

Compiled and shipped 0; the margin 5 and the HP cutoff are hypotheses.

**Why shipped 0 (P8, 2026-11-22).** On the zoo game (`7f8c6b80` + the fix)
the switch alone lives to the cap: at 64,444 the refused retreat leaves the
turn to the emergency Phase Door. borg-zoo#652's small and medium runs on
`67a0c69d` (360 paired starts, 100,000 turns) give the `retreat` arm 0 rescued
and 3 newly killed (Hobbit Ranger 1248006956 by Fang at 5,395; Elf Paladin
262549225 at 56,728; Half-Elf Priest 584077430 at 24,156), mean CL and depth
level with the control. Replayed key for key, only the Ranger's death is direct
evidence: refusals from Fang (+10) where the Phase rule says "the fight is not
lost", so the Borg attacks instead of stepping, and Fang kills it at
5,395. The Paladin and the Priest died later, to other monsters: the Paladin
was refused from Fang (+10) at 56,352-56,359 and died to an apprentice at
56,728; the Priest's only changed decision (a fruit bat, +11) was at 8,941 and
it died to a wild cat at 24,156, 15,000 turns later (divergence). A monster at
+10 gains 20 energy a game turn against the Borg's 10 (`game-world.c:68-89`,
`:136-139`) and acts at 100 (`constants.txt:125`, `mon-move.c:1919`,
`:1945`): "two actions per Borg action" is the rate at 120 against 110; the
actual gain from a step depends on pursuit and energy. The premise holds
better for the hasted spiders (+20 to +22). At margin 15 the three replay the
control key for key, and the zoo game keeps its rescue (the same keys as at
5): four replays chosen after the result, a lead for a zoo arm, not a
measurement (RULES 14). Margin 5, the HP cutoff and margin 15 are hypotheses.

## Fast-fragile groups in contact (#914)

The registry now holds **2506** parameters (`check-param-citations.py` on
this branch merged with track-p `182ca8b2`; one added by #914).

`fast_fragile_group_max` counts others of the race in view, so three cave
spiders in contact passed as fast-fragile. The fast-fragile attack, before
`borg_caution`, then took the turn the control spent on its emergency Phase
Door (seed 2008390085, turn 64,454, borg-zoo#596). Above 0, more than this
many marked attackers awake next to the Borg (`crowded`,
`borg_fast_fragile.rs:674`) change two things:

- the `continue` in `attack_on_sight`'s fast-fragile branch
  (`borg_fight_attack.rs:6197`) skips the fast-fragile attack on every
  marked target in that think, one outside contact included;
- the early return in `heal_banned` (`borg_fast_fragile.rs:629-632`) allows
  healing against the group whether or not an escape is available: a group
  exception to #842's owner rule.

No hand-off to caution is guaranteed. The other attack-on-sight entries still
run, and `fight_before_flight` (`borg_caution.rs:4139-4156`) can then take a
lone-target or winning-fight action before `borg_caution`. Once caution is
reached, it tries `borg_heal` (`borg_caution.rs:4380-4401`) before
`borg_escape` (`:4711`), so its Phase Door is conditional. No test covers the
combined policy; the unit test checks only `crowded_by`'s strict "more than".
At 0, `crowded` returns before counting, so both legacy paths are unchanged.

Compiled 0, shipped 0 (owner, 2026-11-23: of the cave-spider switches only
#941's speed flag ships on); 1 is the value to try, a hypothesis. On the
zoo's own game (`7f8c6b80` plus the fix, stats-ban settings) 1 alone takes
the control's Phase Door at 64,454 and lives to the cap (CL6, DL2): the switch
can change that game; it does not establish a survival effect for crows or
wild cats. With the shipped `fast_fragile_by_stats = 0` only the named
entries are marked: the crow and the wild cat
(`harness/scary_monsters.txt:130-131`), neither with `friends`
(`lib/gamedata/monster.txt:1133-1164`), so the switch acts only when two of
them are awake next to the Borg at once; independent spawns, a mixed crow and
wild cat pair included, can still be adjacent. No named game replayed on the
merged head met that (2008390085 shipped and stats-ban, seed 224, smoke: keys
unchanged). In borg-zoo#652's pilot `stats-contact`, `stats` and `ctl` played
identically in 18 of 18 games, and the small and medium series have no
isolated contact arm (RULES 14).

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `fast_fragile_contact_max` | 0 | monsters | 0–100 | `borg_fast_fragile.rs:755` |

## Stairs before the attack, within stair scum's leash (#1745)

At CL1 a Ranger has 13 to 15 HP; a wild cat (`monster.txt`: speed 120, two
claws 1d3) can do about 12 in one player turn. #842's policy attacks a
fast-fragile monster on sight and its only alternatives are Phase Door or a
staircase *underfoot*; a staircase two steps away was no alternative, though
stair scum had walked the Borg out assuming it would walk back (Gnome Ranger
1756050355, turn 1,728; Half-Orc Ranger 413321922, turn 7,695; borg-zoo#756).

The owner's rule: run for the stairs, tied to **stair scum's leash** (the leeway
of its safe area), not to max HP. First version (2026-12-04): "if stair scum is
on, we run to the stairs", gated by stair scum's max-HP threshold
(`stair_scum_max_hp`); the zoo's first read (borg-zoo#973, head `75de2ad6`)
found a Half-Troll Blackguard (1484503304, 21/21 HP) that ran 7 steps from a
wild cat and died one step short.

`borg_fast_fragile::stairs_instead` runs at the head of attack on sight, before
the attack planner. A marked monster awake in view, underground, the Borg not
stranded (teleported), a route to the nearest staircase it would take
(`Map::for_run`: stair scum's walk map, known trap-free floor, no closed door,
no monster's grid) and the Borg standing inside the safe area (`borg_in_leash`:
the walk back survives a monster first seen here): a cut or poison that kills
before the next action is cured first (#926), then the stair command underfoot,
else one step of the walk, measured over the safe area's own grids (so a shorter
route through a grid outside the leash is not taken) and tested by stair scum's
own safety test for that walk's length and the staircase it reaches. No route, or outside the
safe area: today's play. The
map is stair scum's, without its switch, its max-HP threshold and its detection
rule, so the leash is the leeway stair scum measures (it grows with HP, class
and level). A race the character's list names counts without a focused attack
(a melee-only Borg runs too); a stats-marked monster needs the attack's numbers.
It estimates no danger of the walk. `fast_fragile_stairs` (compiled 0,
**shipped 1**) is the switch. Not counted: unseen monsters (the half-orc's two
unseen cats). Each decision writes a note. Not measured (RULES 14).

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `fast_fragile_stairs` | 1 | flag | 0–1 | `borg_fast_fragile.rs:586` |

## The speed flag and the end of haste (#941)

The engine's end of haste, "You feel yourself slow down." (`player_timed.txt:194-198`),
matched the monster pain suffix "slow[s] down." in `parse_monster_message` before
the temporary-effect table was tried, and the timer fallback in `borg_trait.rs`
only ever sets `temp.fast`. After its first Potion of Speed the Borg believed it
was hasted for the rest of the game. Every speed rule skipped itself as "already
fast", and the danger counted the Borg at +10 (seed 2008390085, borg-zoo#596: from
56,229 to the death at 64,483). At 1 the flag follows `TMD_FAST`/`TMD_SPRINT`/`TMD_TERROR`
both ways, and "You feel ..." messages skip the pain table. Compiled 0 (C).

**Shipped 1** (P8, owner 2026-11-22: the stuck flag is a candidate ship-blocker,
and a fix shipped 0 leaves it in shipped play). The case is correctness, not a
measured improvement (RULES 14): on seed 2008390085, at 0 the flag stays set
with the engine timer at 0 from the end of the first haste to the end of the
game; at 1 it equals the timer at every Borg update, and later Potions of Speed
are drunk again. The engine messages the pain skip changes are exactly two,
"You feel yourself slow down." and "You feel yourself speed up."
(`player_timed.txt:197`, `:203`); no other "You feel ..." message of
`lib/gamedata` or `src` ends in a pain suffix. borg-zoo#652 (specimen
`67a0c69d`, 378 starts: pilot 18, small 90, medium 270), the sync arm
against the control: small and medium (360 starts) 8 deaths against 7, 0 rescued, 1
newly killed (Half-Orc Warrior 1824713728, killed by a gallant at turn
70,353, about 1,100 turns after the games split at the end of a haste);
weighted means CL 6.206 against 6.219 and max DL 2.464 against 2.453. The
pilot, a separate 18-start tier: the same one death in both arms, means CL/max
DL 6.39/2.39 against 6.56/2.56. The replay of 1824713728 describes how the two
games split; it does not establish that the sync plays as well, and these
numbers are no verdict either way. It ships 1 for the source-level reason
above: the Borg's flag is then synchronized with the engine timer (owner,
2026-11-23: "all inactive but the stale-speed flag"). Seed 224's local death
with the sync on (62,200) is not recorded in borg-cemetery, a RULES 12
evidence gap (handover of #941).

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `trait_timed_sync` | 0 | flag | 0–1 | `borg_trait.rs:2896` |

## The player's own messages and the speed of timed effects (#1032, #1033)

Two more places where the Borg's reading of its own state differed from the
engine, found while checking #941 and fixed in the same PR (owner, 2026-11-22).

**`messages_player_not_pain`** (#1032). Three of the player's end-of-effect
messages, "You are no longer confused.", "You are no longer stunned." and "You
can move again." (`player_timed.txt:227`, `:283`, `:219`), matched the pain
suffixes "[is|are] no longer confused." (etc.) of `MON_MSG_REPOSITORY`. The Borg
reacted to pain of a monster named "You": a player-ghost guess, a kill search
and `target_worked` (`borg_update.rs`). At 1 a message whose subject is "You"
skips the pain table, except the "You feel ..." messages, which stay
`trait_timed_sync`'s so that the two switches remain separate. Every "You ..."
message of `lib/gamedata` and `src` was checked against the pain list: only these
three (and #941's two) match, and no monster message has "You" as its subject. The
states themselves (confusion, stun, paralysis) were read from the timers either way.

**`trait_speed_timed`** (#1033). `BI_SPEED` added +10 for FAST or SPRINT, else
+5 for TERROR, and ignored SLOW (`borg_trait.rs:858-872`, C's). The engine adds
+10 for FAST or SPRINT, -10 for SLOW and +10 for TERROR, independently
(`player-calcs.c:2176-2187`). At 1 the Borg adds the same. A synthetic check
(labelled as such: Human Warrior, seed 11, `start-depth=4`,
`start-monsters=tamer:2`, the tamer casts SLOW) was slowed from turn 320 to 387:
at 0 `BI_SPEED` stayed 110 while the engine's speed was 100; at 1 they were equal
throughout. C's other double count, +10 in `borg_danger` while `temp.fast` is
set on top of `BI_SPEED`'s own +10, is unchanged.

**Residual, before #1033 is turned on.** `borg_danger` adds +10 to the
player's speed whenever `temp.fast` is set (`borg_danger.rs:2169-2171`), and
`temp.fast` is also set by TERROR (`trait_timed_sync`'s OR of FAST, SPRINT and
TERROR, `borg_trait.rs:2814`; C's fallback sets it for TERROR too). With TERROR
alone and a base speed of 110, the engine's speed is 120
(`player-calcs.c:2176-2187`), but the danger models 125 at
`trait_speed_timed = 0` (115 + 10) and 130 at 1 (120 + 10). The +10 line is
unchanged; turning #1033 on makes the TERROR overcount larger. A fix of that
line must keep the defense probe's deliberate hypothetical haste
(`borg_fight_defend.rs:437-439`: it sets `temp.fast` for one danger call, after
rejecting a Borg already fast, to price a speed potion or spell), so it cannot
simply drop the +10 for every `temp.fast`. Not done here.

Both are compiled 0 (C) and **shipped 0** (owner, 2026-11-23: of this PR only
the speed flag, `trait_timed_sync`, ships on). No replayed game changes its keys
with either (smoke, seed 2008390085, seed 224, the tamer check); at 1 smoke's
messages lose the false "PAIN:You" notes. Neither is measured (RULES 14).

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `messages_player_not_pain` | 0 | flag | 0–1 | `borg_messages.rs:1411` |
| `trait_speed_timed` | 0 | flag | 0–1 | `borg_trait.rs:885` |

## #1004: keeping a first spellbook before its first spell

The shared shipped look-ahead is 1 level, with a compiled fallback of 0.
The shipped `town_keep_last_class_book = 1` protects one owned copy of
each book the current class can browse, including dungeon books and books
whose spells are beyond the character's current level or mana. The town
planner can store the reserved copy at Home and sell spare carried copies.
The population look-ahead pilot used 4 levels (borg-zoo#693).

The town planner (`borg_town_capability.rs`) supplies a class book only
while one of its spells is castable now: `slevel` at most the level and
`smana` at most the max SP. A Ranger's first spell, Remove Hunger, is level 3
(`class.txt`, `magic:3`); a Rogue's, Detect Monsters, is level 5 (`magic:5`).
At CL1 both books are worth nothing, and the first visit sells them for no
gold (`birth_no_selling`). Seed 1895660873 sold Lesser Charms at turn 221.

Local direction numbers (RULES 20), from short starts recorded in
borg-cemetery#132:
- Rogues and Rangers sold the first book 6 of 6 times (seeds 11, 22, 33).
- In that sample each class played one race only, and the other seven
  classes sold it 0 of 21 times.
- Max SP at CL1 for every class and race (seed 11):
  - Mage, Druid, Priest and Necromancer: 2.
  - Blackguard: 1–2, and its first spell costs 1.
  - Rogue and Ranger: 0.
  - Paladin: 1 as a Half-Elf, Elf or Half-Troll. Bless costs 2, so those
    Paladins value the book at nothing too.
- 4 Half-Troll Paladins headed for the Bookseller 1–4 times in 3,000 turns
  at 0 and never with 4. A scary monster in town cut every trip short, so
  the sale was not seen.

- **`town_book_lookahead_levels`**: a book the Borg carries or keeps at home
  also counts when a spell of it is learnt within this many levels, on the
  level alone. The mana is not compared, so a window wider than the class's
  SP covers keeps books whose spells it cannot pay for when they are learnt.
  A shop's book is valued as before (`book_lookahead`, unit-tested). With 4 (the Rogue's gap), none of the 7 starts sells its first book.
  The sales left are duplicate copies and other classes' books. One start
  each, not a measurement: the study is borg-cemetery#132.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `town_book_lookahead_levels` | 0 | levels | 0–50 | `borg_town_capability.rs:1727` |
| `town_keep_last_class_book` | 0 | flag | 0–1 | `borg_town_shadow.rs:1543` |

## Quiver surplus in town (#1168, #1272)

The common default is zero. The shipped class profiles specify their own
reserves. The plain stack trim keeps its configured floor and has priority.
With `junk_exploration_first`, the planner can then trim a whole stack of
known, compatible enchanted ammunition when town weight or pack slots are
short. It checks the physical slot gain in native quiver units and preserves
the usable ammunition reserve. Ego, artifact, cursed and annotated stacks
cannot be selected. Zero disables this trim.

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `town_quiver_trim_reserve` | 0 | usable quivered ammunition | 0–999 | `borg_town_live.rs:1726` |

## Extra quiver allocations by shooting skill (#1652)

Angband charges the quiver one pack slot per 40 units of all its entries
together (`constants.txt:138` `carry-cap:quiver-slot-size`,
`obj-gear.c:pack_slots_used:257-295`): 124 shots in eight stacks take four slots, and
dropping a stack frees one only when the units left fall below a multiple of
40. The CL25 Mage of #1652 carried 124 sling shots (51.8 lb) and fired four in
the last 100,000 game ticks; its 30-shot trim reserve is a floor and leaves
room for any stock above it.

`town_quiver_extra_slot_percent` is the share of its value that ammunition
keeps once it lies past the quiver's first allocation and the class reserve
(the largest of `town_quiver_trim_reserve`, `town_ranger_arrows_max` and
`town_ranged_reserve`: they mean different things, a floor of shots, the
Ranger's soft value cap and a shots-or-flasks trip requirement, but the
existing trims already floor the shots at their largest, and the allocation
trim keeps that floor so it never drops what another rule counts on; as
shipped only the trim reserve is set below the Ranger, which runs this off). Below 100 it is read twice
(`borg_town_quiver.rs`):

- **Giving way.** When the town planner leaves a slot-opening purchase out for
  want of a pack slot (the solve's slot penalty above 0), the live visit takes
  the most that purchase adds over its group's choice, net of the slot's
  opportunity cost (`borg_town_shadow::blocked_slot_value`; an ammunition
  purchase does not count). The cheapest set of whole quiver stacks whose
  removal frees at least one allocation, keeping one, is then dropped if its
  loss on the supply model at the class's percent is below that value. The
  set is held until all of it is dropped, weakest stack first, one a think
  (it is let go only if a stack of it changes). Only known ordinary
  ammunition (no ego, artifact, curse or inscription) is eligible; a set never
  cuts into the reserve or the trip's exploration targets; of sets with the
  same loss the weaker shots go. A stack whose removal leaves as many
  allocations earns nothing, and a quiver of one stack never gives way (whole
  stacks only: the drop inscribes the stack `borg ignore`). Its drop is
  marked, so only it runs at a `town_quiver_trim_reserve` of 0, and the kind
  is not bought back on the same visit (`pending_quiver_trim`, set for it in
  every mode). With the #1239 Recall-first loadout (`town_shop_overloaded` 0
  and 1) the exchange goes first (owner, review of #1653: it frees the weight
  as well as the slot), and the quiver gives way only when it offers
  nothing; the #1239 cases run at the shipped value and keep their quiver.
  The native case `full-pack-quiver` runs without that loadout.
- **Buying.** The copies of a purchase that land past the first allocation
  and the reserve are worth the class's percent of what they add
  (`Packing::extra_copies`), so a cheap top-up into an extra allocation loses
  to a better ware when the slots bind. A plan record carries the percent and
  the reserve as two more `packing` fields, only when on.

Shipped per class by shooting skill at CL25 (`skill-shoot` base + increment ×
25 / 10, against the Ranger's 184 = 72 + 45 × 25 / 10; a unit test checks the values against
`class.txt`): Warrior 90, Mage 30, Druid 62, Priest 46, Necromancer 30,
Paladin 67, Rogue 76, Ranger 100 (off), Blackguard 39. A hypothesis, not
measured (RULES 14, 28). Not covered: the dungeon's full-pack drop
(`borg_drop_hole`) and the Home withdrawals of the make-way rule (#1556), which
do not consider quiver allocations; partial stacks are not dropped.

| parameter | default | shipped | unit | range | source |
|---|---:|---|---|---|---|
| `town_quiver_extra_slot_percent` | 100 | 100; per class above | percent | 0–100 | `borg_town_quiver.rs:35` |

## Town-arrival unloading and weight-limited shopping (#1256)

Track P ships `town_shop_overloaded = 2`. On arrival the Borg ignores the
known harmful potions, discards expendable weapons and armour based on
observed properties, and compares the surplus above the targets
for fuel, food, healing, escapes, oil and ammunition. It rechecks the
inventory after each useful copy and aims for the configured free carry
weight. If surplus runs out, it can exchange equipment for a lighter
piece and deposit the displaced gear at Home. Ordinary purchases and Home
withdrawals fit within the current carry allowance.

The departure weight buffer comes from each class's `borg_<class>.txt`.
In tenths of a pound, it is 60 for Mage, 70 for Necromancer, 80 for
Druid, 90 for Priest, 100 for Rogue, 110 for Ranger, 120 for Paladin, 135
for Blackguard, and 150 for Warrior. These values are provisional.

`town_shop_overloaded = 1` keeps the shopping-first control (#1239,
plan schema 21 with the Home reserve policy off).
The town planner uses value, gold, and pack slots for ordinary and urgent
purchases and Home withdrawals. Weight remains a soft cost and a departure
objective. The Recall reserve keeps its pack-slot allowance and no longer
adds weight to the headroom needed before purchase.

The departure pass trims surplus quiver stacks, evaluates lighter gear with
the displaced equipment stored at Home, and sheds surplus above the trip
reserves. A confirmed trim prevents reacquiring the same ammunition until
the next town visit. Urgent resupply remains available during the pass. If the Borg
cannot remove the remaining overload safely, it logs the reason and leaves.

With the Home reserve policy off, setting `town_shop_overloaded` to 0 records and uses schema 20 with the
previous acquisition weight limits. Exact incident fixtures and the Zoo
control use this setting. Replays use the schema recorded in each visit.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `town_shop_overloaded` | 1 | mode | 0–2 | `borg_town_live.rs:927` |

### Drops from clear floor (#1397)

The first decision after a shop visit is made on the shop's entrance. Only
open floor holds objects (`terrain.txt`), so a drop from an entrance or
stairs scatters to a neighbouring grid (`obj-pile.c:drop_find_grid`), where
`borg_destroy_floor` cannot ignore it and `pickup_always` takes it back.
With `town_drop_clear_floor` the planner's plain drop first steps to clear
floor, as the arrival-unload drop already did (#1256). The exact-turn stair
replays pin it to 0, since it changes their recorded routes.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `town_drop_clear_floor` | 1 | flag | 0–1 | `borg_town_live.rs:2119` |

### Spare lanterns (#1413)

Refuelling from a lantern stack splits one copy off and empties it
(`cmd-obj.c:1008`, `refill_lamp`), and no cleanup released that shell while a
fuelled lantern was worn: `surplus_light` returns early unless the worn light
is permanent, the gear plan ranks permanent lights alone, and the junk path
keeps a 35-gold lantern at shallow depth and sees no power gain from its
removal. Pickup had no fuel test either: `borg_new_take` values a floor
lantern at its cost, so every one was chased.

With `light_spare_lanterns` a plain empty lantern shell (known, clean, no
artifact or ego, no brighter than the worn lantern) goes through the
spare-light cleanup (`surplus_light`) while a clean lantern with fuel is worn.
The shell goes whatever `junk_gear_alternatives`, `junk_exploration_first` and
`town_gear_home_backups` are, under the usual safe-drop check. A floor lantern
is not walked to while the worn lantern's fuel, what the carried lanterns and
the Flasks of Oil add when poured in (each pour is capped at the lamp's 15,000
turns less the 999 left when the Borg refuels, `cmd-obj.c:1008`) reach the
light goal
(`borg_light::fuel_goal`: the trip's turns or `town_light_reserve_turns`,
scaled by `explore_bfs_light_percent`). Below the goal the walk stays. A
lantern stepped on is still picked up (`pickup_always`). The floor object's
runes are not read, so an ego or Everburning lantern is skipped like a plain
one at that point. Not measured by the zoo.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `light_spare_lanterns` | 0 (shipped 1) | flag | 0–1 | `borg_light.rs:1185` |

### Partial torches burn first (#1546)

The wear routines value a Wooden Torch of Brightness (`LIGHT_2` and a `LIGHT`
modifier of 1) above the plain torch that burns, so `borg_wear_stuff` swapped
it in and left the displaced torch, with 4,028 turns, in the pack (Cemetery PR
#180). A copy split off a stack keeps its own timeout and stacks only with an
equal one (`obj-pile.c:object_stackable`), so each partly burnt torch takes a
slot of its own; the replacement then lit the brightest torch (#1235: the
shortest at that brightness), and the partial torches waited.

With `light_burn_partial_torches` (owner, #1546: "use the shorter torches"),
no torch, brighter or not, replaces a clean torch still burning in the light
slot, in `borg_wear_stuff` and in the best-equipment plan alike
(`borg_light::torch_waits`). When a torch is the light to wear, the shortest
partly burnt clean torch (below `fuel_torch`, `obj-make.c:860`) is lit before
a full torch of any brightness (`best_light`); a Wooden Torch of Brightness
waits until the partial torches are burnt, at radius 2 meanwhile. A torch
with unknown runes (`{??}`, `needs_ident`) is still tried on, over a burning
torch or ahead of the partial ones (owner: "try the unknown torch"): wielding
it teaches its runes, and the torch it displaced is then a partial one. A cursed
worn torch, or one with a curse rune, can still be replaced, and a brighter
lantern or a permanent light is worn as before. No torch is dropped. Not
measured by the zoo.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `light_burn_partial_torches` | 0 (shipped 1) | flag | 0–1 | `borg_light.rs:1496` |

With `light_drop_partial_torches` (owner, #1546: "dump half consumed, plain
torches ... if they are wielding better light sources"), a plain partly used
torch (clean, known, no artifact, ego or inscription, below `fuel_torch`) is
dropped, the shortest first, while the worn light is better: clean, lit, not
running out, and brighter (a Torch or Lantern of Brightness), or a lantern or a
permanent light at least as bright. It goes only while the light left meets the
light goal (`fuel_goal`): a permanent light always does; a lantern counts its
fuel, the spare lanterns and the oil it can pour in (`lantern_fuel_on_hand`)
and the other torches; a brighter torch its own fuel and the other torches. A
lantern without oil keeps its backup torches (#1263). The dungeon drops it
under the usual safe-drop check (`borg_drop_inferior_spare`, beside the empty
lantern shell); the town releases it through `surplus_light`, sold first.
Both switches ship on: `light_burn_partial_torches` keeps a burning torch in
place, so the drop applies once a lantern, a permanent light or a brighter torch
is worn. Not measured by the zoo.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `light_drop_partial_torches` | 0 (shipped 1) | flag | 0–1 | `borg_light.rs:1199` |

### Lights by the class's vision (#1589)

A light is judged by what the character sees with (`light_class_vision`, code
default 0, shipped 1, RULES 28). A Lantern of Shadows is `TAKES_FUEL |
LIGHT_3` with `LIGHT[-4]` (`ego_item.txt:136-143`), so `calc_light` counts -1
for it (`player-calcs.c:1615-1644`). A Ranger had one in the pack for a
million game turns beside its Everburning Lantern: the spare-light coverage
helper (`covers_spare_light`) only asks whether the worn light covers its
secondary properties, and `best_light` only asks that the other gear's light
plus the spare's stay above 0.

- A class that needs light (every class but the Necromancer) takes a light as
  a replacement or an illumination backup (`best_light`: the wear, restore,
  cursed-light and departure paths) only if it gives positive light
  (`LightSuit::Lit`). A known, clean spare that does not is a useless light
  (`useless_light`): `surplus_light` releases it in town (the pack-gear
  disposal, an identified one to Home first under #1573, else dropped) and in
  the dungeon (the safe drop), and the junk cleanup treats it like #1540's
  light-only light. The town's provisioning does not count it as a light
  source: the carried-light count, the urgent Light need, the ware that meets
  it and the light reserve all skip it (`counts_as_light`); a worn drained one
  is not refuelled.
- The Necromancer sees by unlight while the kit's light is at most 1, as far
  as `2 + level / 6 - cur_light` squares (`cave-view.c:771-779`), and its spells
  fail 25 points more on a lit square (`player-spell.c:416-419`). `borg_notice`
  floors its light trait at 1, so `borg_power_equipment` could not tell the
  Shadows lantern (-1) from an empty slot (0). `necromancer_light` reads the
  worn kit's `cur_light` while the trait is at most 1, so the wear trial, the
  shop try-on, the Home ranking and the town loadout all see the larger sight:
  a Lantern of Shadows with fuel is worn over an empty slot, and a plain
  lantern (3), which would end Unlight vision, still is not (#1540). The Borg's
  own light map keeps the floored radius.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `light_class_vision` | 0 (shipped 1) | flag | 0–1 | `borg_light.rs:1108` |

### Recall-first trial

Set `town_shop_overloaded = 0` and a positive
`town_loadout_power_loss` to try making room for urgent supplies before
purchasing them. The planner trims excess quiver ammo first and evaluates
the kit after depositing the displaced gear. The positive value caps the
equipment power loss and defaults to zero. Shop-first remains the shipped
policy and takes precedence when enabled.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `town_loadout_power_loss` | 0 | equipment power | 0–100000 | `borg_town_recall_loadout.rs:59` |

## Ranged readiness for the next trip (#1184)

The owner enabled both behaviors and the trace in `harness/borg.txt` for
Track P. The target is six uses and the minimum average damage is one point
per two dungeon levels, with a floor of one. The table gives the compiled
defaults. The Zoo comparison will measure the behavior across classes and
depths.

The shopping arm changes ranged valuation within the existing town budget.
It keeps `town_ranged_reserve` as a lower bound and leaves the existing
urgent cure and Phase Door rules in control of urgent purchases. Dungeon
recovery favors floor supplies and protects a small reserve. It can route
to town when observed ordinary-store stock and the purse support a restock.
The trace can run with either behavior off.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `town_ranged_readiness` | 0 | flag | 0–1 | `borg_town_capability.rs:1217` |
| `trip_ranged_readiness` | 0 | flag | 0–1 | `borg_trip.rs:52` |
| `ranged_readiness_target` | 6 | uses | 1–100 | `borg_ranged.rs:57` |
| `ranged_readiness_damage_depth` | 2 | levels | 1–100 | `borg_ranged.rs:58` |
| `ranged_readiness_trace` | 0 | flag | 0–1 | `borg_ranged.rs:417` |

## Healing potion restock (#1214)

The Track P profile enables the policy with a minimum of two known healing
potions. A short reserve can justify a return when the last observed offers
and current gold cover the deficit. A short departure needs a new funding
opportunity for a paid refill. Free Home stock can justify one trip, and a
failed visit defers it. Depleting a previously observed reserve can start
a return before town stock is confirmed. The ordinary cure checks through
DL35 honor that deferral. The DL65+ Heal and DL100 star-healing checks
remain independent.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `restock_healing` | 0 | flag | 0–1 | `borg_healing_restock.rs:201` |
| `restock_healing_min_potions` | 2 | potions | 1–10 | `borg_healing_restock.rs:205` |
| `junk_keep_restock_potions` | 0 | flag | 0–1 | `borg_junk.rs:198` |
| `restock_healing_repeat_turns` | 0 | game turns | 0–1000000 | `borg_healing_restock.rs:216` |

#1593: the dungeon pack cleanups (`borg_drop_hole`, `borg_drop_slow`) used to
count a Cure Light Wounds stack as junk beside the Staves of Cure Light Wounds
(the town's reserve is in HP, the staves' charges included; the restock rule
counts potions), and `borg_consume` drank one potion of a stack that stayed in
its slot. `junk_keep_restock_potions` makes both leave the potions the
restock minimum counts on; the first pass of the full-pack cleanup then finds
nothing and the second ranks every other stack, the ones `keep_in_dungeon`
holds for town included. `restock_healing_repeat_turns` holds a return that
comes too soon after the last visit that restocked (the phase turned from
shopping to stocked), with no new maximum depth, and notes `# Restock loop`.
The hold is its own phase, not a failed visit's: it does not wait for gold, and
it ends when the last potion is spent (a depletion returns), when the window
has passed, or at a new maximum depth. A return cancelled in the dungeon or a
visit that could not buy opens no window. Not measured (RULES 14).

The additive `healing_potions` field in `trace-core.jsonl` counts the
known healing potions observed before the Borg's decision. It is available
with the restock switch on or off.

## The descent gates without a seen up staircase (#1177)

From the #1173 investigation. `more_refused`'s four descent refusals — not
prepared for the next depth unless `brave`, hungry or weak or low on food, a
held sale, no light — sit behind C's wrapper *"if there are no down stairs,
don't filter use of up stairs"* (`borg-flow-stairs.c:193`): when the Borg
has seen **no up staircase**, all four are skipped and only the recall
restriction remains. A character that has seen none dives past gates that
would have stopped it; one that has seen any up staircase is gated by all
four. The gates guard the descent, not the up-stair knowledge. The defect is
C's and the Rust mirrors it; it is tracked upstream (better-borg-c #540,
neo-angband-tracker #629), so here it is a decision, not a repair.

The fixture (`more-refused-gates`, `MoreRefusedGatesTest`) drives the
dungeon decision on a fabricated DL3 with a reachable down stair, no up
staircase seen, and a pack without food: at the shipped 0 the dive takes
the down stair exactly as C plays; at 1 the hunger gate refuses the descent
and no stair is taken. The zoo measures the switch; its value is a
hypothesis.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `stairs_descent_gates_without_upstair` | 0 | flag | 0–1 | `borg_flow_stairs.rs:1316` |
## Caution's standing descent and the stale stair flag (#1178)

From the #1173 investigation. `stair_more` is set **before** the descent
flows it belongs to — the leaving block (`borg-think-dungeon.c:1866`), the
power dive (`:1901`), `borg_leave_level`'s dive — and survives their failure
until a new level clears it (`borg-update.c:2172`). A later think standing
on a down staircase then takes it in caution's "Take stairs down" on a
stale flag, past the descent gates the dive itself would have applied
(`more_refused`): a hungry or unprepared character descends standing where
the dive would have been refused. C carries the same staleness.

Clearing the flag on a failed flow was rejected: it would also break the
same-think handoff that lets caution complete a **fresh** standing descent
(`borg_leave_level` sets the flag, caution consumes it later in the same
think). The switch instead gates caution's standing take with the descent
gates: a stale flag completes a descent only when the gates agree, and a
flag the same think's own dive set passes them again. The hungry standing
descent C allows is refused at 1.

The fixture (`stale-stair-more`, `StaleStairMoreTest`) runs two thinks in
one fabricated DL3 with an up staircase known (so the gates apply), no down
staircase in the track, and a food-less pack on a dive-prone birth
Warrior: think 1's dive fails and leaves the flag stale; the Borg is then
placed on a `FEAT_MORE` grid. At the shipped 0, think 2's caution takes the
stair on the stale flag (C's defect, `>` queued); at 1 the hunger gate
refuses it. The zoo measures the switch; its value is a hypothesis.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `caution_standing_descent_gated` | 0 | flag | 0–1 | `borg_caution.rs:5200` |

## The standing-stair flags of note_standing (#1176)

From the #1173 investigation. `note_standing`'s `on_upstair`/`on_dnstair`
are declared `false` and the only assignments anywhere are to `false` —
even standing on the tracked staircase leaves them false
(`borg-caution.c:805/983/996`). The consumers that read them are dead: the
danger + standing-on-up-stair arm of the `choose_stairs` trigger
(`borg-caution.c:1121` — a low-level character in real danger on an up
staircase should take the stairs up) and the `|| on_*stair` disjuncts of
the standing stair takes (1176, 1194; redundant with the feat checks when
the track and the grid agree). C carries the same dead flags and the Rust
mirrors it.

The switch restores the flags' evident intent: true when the Borg stands on
the tracked staircase, which makes the danger arm of the `choose_stairs`
trigger live. The fixture (`note-standing-flags`, `NoteStandingFlagsTest`)
drives `borg_caution` directly on a fabricated DL3 — a birth Warrior with
the `prepared_*` pins standing on a tracked up staircase (track and grid
feat), a fabricated fear map at its square sized between the trigger's
threshold (`pos_danger > avoidance / caution_stair_danger_divisor`, with
`avoidance = CURHP`) and the excessive-danger flee (`pos_danger >
CURHP * caution_flee_danger_hp_multiplier`): at the shipped 0 the trigger's
arm is dead and no stair is flagged or taken; at 1 `choose_stairs` flags
the way out and caution takes the stairs up (`<`). The zoo measures the
switch; its value is a hypothesis.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `caution_note_standing_on_stairs` | 0 | flag | 0–1 | `borg_caution.rs:1101` |

## The recovery loop on DL19 (#1211)

A Priest (Borg261124230918, CL26) spent 438 consecutive decisions
(turns 4,159,478–4,163,120) pacing a DL19 corridor at full HP with SP pinned
at 0–2/47: 61 `borg_flow_recover` routes, 27 Heroism casts through the
defense path, no rest. Two rules of the shipped core made the loop, each
contradicting the other through the same danger number:

- **The mana spend.** Five sleeping cave orcs (ARROW, innate-freq 13) sat at
  x = 75–80 of the corridor the Priest paced. A sleeping orc's arrow danger
  prices every grid within `danger_monster_max_distance` (20) — 5 per orc in
  range — so the corridor read danger 20–25, which lands in the defense
  path's "some danger but not much" window (`defend_some_danger_divisor`
  10 to `defend_some_danger_tenths` 5 of the avoidance: 17–85). In that
  window `borg_defend_aux_hero` pre-buffs for a fight that is not happening:
  nothing was visible or adjacent, HP was full, and the 2 SP a cast costs
  was everything the Priest had. The buff expires ("You no longer feel
  heroic", 23 times), the Priest regenerates 2 SP, the window still holds,
  the cast repeats — the mana never survives to be anything else. Hero,
  Berserk Strength and Rapid Regeneration all cast on `some_danger` alone;
  Bless and Smite Evil already require a monster at hand.
- **The rest veto.** The same danger 25 sits above the mana rest's own gate
  (`recover_mana_rest_danger_divisor` 10: rest only under danger 17) while
  the general recovery veto at the top of `borg_recover` allows recovery up
  to `recover_danger_divisor` 4 (danger 42), and the defense path calls the
  same 25 "not much" up to 85. The Borg that cures, pre-buffs and flows for
  recovery at danger 25 could not rest for the one resource it was missing.
  Each `borg_flow_recover` walk (first happy grid at least 7 away — the
  destination eligibility's own radius) ended at a grid the veto refused,
  the goal cancelled, and the next scan started the walk back: the
  pendulum. The corridor's rest destinations pass `borg_check_rest`'s
  monster checks because the orcs sleep (a sleeping monster beyond 8 grids
  is skipped), so the walk always found somewhere to go and nowhere to
  rest.

The switches, shipped 1 (a bug, like `explore_stepable_goals`):
`defend_prep_mana_starved` holds the three no-proximity prep casts while at
full HP with SP at or below the quarter of the maximum that arms the
recovery walk (the potion and activation fallbacks are untouched: no mana
behind them); `recover_mana_rest_full_hp` lets the full-HP mana rest read
the general recovery gate. The fixture
(`recovery-mana-loop-off/on`, `RecoveryManaLoopTest`) drives the production
decision points in the think's order on the recorded row — at the off
values the cast reproduces with the recorded keys (m,a,f) and the walk
restarts (≥ 2 flows, no rest); at the shipped 1s the cast is declined and
the Borg rests ("Resting to gain Mana"). Widths to measure through the zoo
(the request issue of #1211): whether `defend_prep_mana_starved`'s
quarter-SP bound is the right line for hurt characters (it holds only at
full HP today), and how far past the general gate a full-HP mana rest may
sit before the rest's own interrupts stop protecting it.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `defend_prep_mana_starved` | 0 | flag | 0–1 | `borg_fight_defend.rs:220` |
| `recover_mana_rest_full_hp` | 0 | flag | 0–1 | `borg_recover.rs:638` |

The v19 recovery-route guard checks the destination's danger before the walk commits. Its default is 1. The recorded off arm uses 0 to reproduce the earlier route selection.

| parameter | default | unit | range | source |
|---|---|---|---|---|
| `recover_walk_calm_gate` | 1 | flag | 0–1 | `borg_flow_misc.rs:540` |

## A stale monster at a doorway (#1229)

A flow could repeatedly issue melee Alter into a doorway whose grid still
pointed to a stale monster record. Angband checks for an occupant before
opening or closing the door. A failed lockpick also establishes that the
action reached a closed door. [`cmd-cave.c:170–216`](../engine/angband/src/cmd-cave.c#L170-L216) · [`cmd-cave.c:950–1003`](../engine/angband/src/cmd-cave.c#L950-L1003)

The Borg records the visible door when it queues the directed attack. On
the next map scan it checks for a toggle or a failed pick, before inferred
monster terrain and the door watch run. A visible occupant or combat
feedback preserves the ordinary attack handling. If the kill slot has
been reused, only the doorway's stale link is cleared. The count covers
live entries within the active range, including after deletion of an
inactive entry. The watch skips the Borg's own opening and still reports
other openings, including one after the Borg's failed pick.

The recovery is unconditional. The native fixture covers a live target,
active and inactive stale records, slot reuse, lockpick failure, and route
progress. A comparison of pinned builds can measure effects in seeded
play. [Handover](handover/2026-11-25-1229-stale-kobold-door.md)

## Inferior spare equipment (#1236)

The legacy town comparison sells inferior same-kind equipment. In the
dungeon the same-kind priority drop is limited to stacks worth at most 15 gold,
the first positive threshold in the ordinary junk policy. It runs after
urgent travel and recovery.

The priority comparison requires a fully identified spare and equipped
item. It keeps spares whose descriptions include an inscription block.
#1265 retired the former Leather Sandals exception. The native regressions
cover an unidentified spare that stays in the pack and the sale of
identified spares.

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `junk_inferior_spares` | 1 | flag | 0–1 | `borg_junk.rs:3580` |
| `junk_gear_alternatives` | 1 | count | 0–3 | `borg_junk.rs:68` |
| `town_gear_home_backups` | 1 | flag | 0–1 | `borg_town_live.rs:274` |

The removal establishes the control for the paired pilot of the #1264
redesign. [Handover](handover/2026-11-25-1265-remove-sandal-flag.md)
[Zoo pilot #804](https://github.com/diegoami/borg-zoo/issues/804)

## Exploration reserves and full packs (#1264)

When a full pack needs a slot, the Borg first discards an identified
harmful consumable or a plain spare weapon or armour stack that the worn
item clearly beats. The comparison uses known properties and the whole kit
with each item equipped in turn. It preserves an accuracy, damage, speed,
casting or departure headroom tradeoff, planned swaps, and visible special
gear. A remaining rune keeps the item eligible for identification while the
Borg has an Identify Rune scroll or a usable learned Identify Rune spell.
The same comparison serves the cheap dungeon drop, town sales and arrival
unloading. On arrival, offer a whole inferior stack to a shop before
dropping it.

A separate gate protects the remaining trip targets for light and fuel,
nutrition, healing, Phase Door, Recall and ranged combat supplies. It
also protects one usable source each of teleportation and level escape.
The town planner can take or buy one copy toward a shortfall even when
the weight ceiling would block it. It retains the gold and native
pack-capacity checks and recalculates the shortfall after each transaction.
The Recall purchase floor applies to shop spending. A low purse leaves
carried or free Home Recall eligible for the reserve.

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `junk_exploration_first` | 0 | flag | 0–1 | `borg_junk.rs:62` |

Track P ships this flag at 1 by owner decision. The compiled default is 0,
which also serves as the Zoo control.

[Zoo comparison request](https://github.com/diegoami/borg-zoo/issues/804)

## Disposal of gear with unresolved runes (#1304)

Under the ranked Home backup policy, apparent plain armour marked only
with the game's `{??}` marker can be reduced to one copy. Keep that copy
while identification is usable or fewer than two retained alternatives
cover it. With identification unavailable and two covering alternatives,
the whole armour stack can leave.

A melee spare with unresolved runes stays eligible for identification
while the Borg has a usable source. When identification is unavailable,
the ranked policy can release it if two distinct retained alternatives
cover the observed combat and swap roles. The comparison considers worn,
carried, and available Home gear. Artifacts, known activations, custom
inscriptions, staged loadouts, and active melee swaps retain protection.

The existing sale and safe drop checks apply. This changes the behaviour
of the shipped gear policy without adding parameters or changing defaults.
[Handover](handover/2026-11-26-1304-rogue-spare-gear.md)

## Gear cleanup routines agree (#1307)

Dungeon cleanup releases gear that ranks below both the worn piece and a
planned upgrade, even when the wear routine cannot make that upgrade on the
current level. Until the upgrade is worn, gear that beats the worn piece
stays, in the dungeon and in town. The active weapon and armour swap stays in the ranked plan
and in the backup cutoff. A Home or stacked pack alternative covers an
unresolved melee spare whatever the carried weight or the free pack slots.
Those limits apply to the actual wear or withdrawal. The ranked plan alone
keeps permanent lights, so one permanent backup stays. The fuelled light
reserve still releases fuelled lights that a permanent light covers. With
`birth_randarts` a partly known artifact weapon no longer counts as a
better peer. No parameter or default changes.
[Handover](handover/2026-11-27-1307-gear-routines.md)

## Gear with unknown runes (#1308)

The game marks gear `{??}` while one of its runes is unknown. An apparently
plain item carries the mark only while it has a property the player has not
learned, so the mark is evidence of a hidden ego, modifier, resistance or
curse. Under the ranked Home backup policy the pack carries at most one
unknown-rune spare per equipment slot, two for rings, chosen by visible
value. A stack keeps one copy. The rest leaves at the next safe opportunity,
in the dungeon as well as in town. Artifacts, known activations, known
curses, swaps, staged loadouts and inscriptions other than the game's own
tags keep their protections. While Identify Rune is usable (a scroll the
Borg can read now, or the spell with the mana to cast it now) the cap waits,
so the identification attempt comes first.

In town a spare with unknown runes goes to a shop that accepts it, even when
the shop pays nothing under `birth_no_selling`. The sale teaches every rune
of the item. The Borg offers the largest quantity a shop takes. When no
shop takes any, the spare waits rather than going to the floor. Fully known spares still drop when the sale pays nothing. An
unknown-rune spare is never stored at Home. The ordinary town planner keeps
it until it is identified or released. No parameter or default changes.
[Handover](handover/2026-11-27-1308-unknown-rune-spares.md)

## Retained, partly known gear covers spares (#1309)

Gear the Borg keeps whatever the plan says covers spares by its visible
properties, even with unknown runes or an untried activation: the worn
piece, an artifact, an item with a known activation, or a staged loadout.
Those properties are a lower bound on what the item gives. A known curse
removes the cover. This applies to the alternative side only; a spare is
judged by the rules above. Such gear can take the regular backup's place,
so a plain spare behind it leaves. The plan never wears, stores or releases
it on that basis. A hidden curse is an accepted risk: among the standard
artifacts only Calris has one (`artifact.txt`, air swing). With
`birth_randarts` a partly known artifact covers nothing. No parameter or
default changes.
[Handover](handover/2026-11-27-1309-observed-cover.md)

## Home backups per slot (#1310)

With `town_gear_home_backups` on, `junk_gear_alternatives` is the number
of regular backups the ranked plan keeps per equipment slot, each a pair for
the ring fingers. The shipped value is 1, the policy of #1278. A backup
beyond the first stays only when it supplies a known property that no worn
piece and no better kept backup gives. It stays only at Home, or in the
pack while the remembered Home has a free stack to store it. Diggers keep
the earlier cutoff of two better options. The unresolved gear rules keep
their two-alternative evidence. With `town_gear_home_backups` 0 the value
is still the #1276 cutoff of better options. That policy shipped with 2.

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `junk_gear_alternatives` | 1 | count | 0–3 | `borg_junk.rs:68` |

[Handover](handover/2026-11-27-1310-home-backups.md)

## Protection backups beyond the count (#1316)

With `town_home_backup_protections` on, a further Home backup whose known
properties add a resistance, Free Action, See Invisible, Hold Life,
protection from blindness or confusion, or telepathy is kept without
counting against `junk_gear_alternatives`, if no kept piece of its slot
and no worn item gives that protection. It stays only at Home, or in the
pack while the remembered Home has a free stack. Other distinct properties
(a slay, a stat, stealth) still need a count. The late-game swap kit needs
several such pieces per slot (strategy manual §12.7–12.9). Shipped on, a
hypothesis until the zoo measures it (borg-zoo#816 compares 1 and 2
backups per slot).

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `town_home_backup_protections` | 0 | flag | 0–1 | `borg_town_live.rs:254` |

[Handover](handover/2026-11-27-1316-distinct-backups.md)

## At most two spare melee weapons (#1416)

With `town_home_melee_spares` above 0 and the ranked Home backup plan on
(`town_gear_home_backups`), `borg_spare_gear::gear_plan` keeps at most that
many spare melee weapons in all, at Home and in the pack together. Spares
rank by `GearChoice::power`, then by weight (the lighter first), then by
location. An artifact or a weapon with a known activation counts like any
other spare, and the #1316 protection exemption does not apply to weapons.
The active weapon swap and a staged Home loadout stay and count; a spare past
the cap is sold in town (identification at no cost with `birth_no_selling`)
or dropped on a quiet dungeon turn. Owner decision 2026-11-28: shipped at 2.
0 restores the earlier plan. A hypothesis until the zoo measures the Home
composition at each visit (`BORG_TOWN_DUMP`); the lighter alternative can now
leave when two stronger spares outrank it.

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `town_home_melee_spares` | 0 | count | 0–8 | `borg_town_live.rs:260` |

## The Home slot budget (#1435)

With `town_home_slot_groups` the Home's 24 slots (`store:inven-max`,
`lib/gamedata/constants.txt:155`) are two budgets: **16 for gear** (weapons,
armour, jewellery, artifacts, launchers, lights; unknown wearables count) and
**8 for supplies** (the potions, scrolls, mushrooms, devices and spare
dungeon book of the #1417 gate reserve). `town_home_gear_slots` plus
`town_home_supply_slots` may not exceed 24: the game refuses to start. Each
group is ranked on its own so Home covers as many capabilities and
resistances as possible (`borg_town_home_budget.rs`):

- **Supplies**: `town_home_rank_<capability>` x coverage x fill. Coverage is
  100 percent for the first Home stack of a capability, `town_home_repeat_percent`
  for the second and 0 for a third, and 0 for a capability a spell the Borg can
  cast at `town_home_spell_fail` percent or better already renews. Fill is the
  stack's copies against the target (the `prepared_*` gate counts, else
  `town_home_reserve_target`), at least `town_home_fill_min_percent`. The 14
  capabilities and their weights are in the table below.
- **Gear**: a greedy cover of the properties the worn kit and the pieces
  already kept do not give, with `borg_home_power.rs`'s `home_<property>_one_weight`
  for the first piece and two less one for the second, times
  `town_home_gear_cover_percent`, plus `town_home_gear_power_percent` of the
  piece's power. Ties go to the lighter piece, then the earlier slot.
- **Replacements** (#1444): a stack is valued by what it adds to the Home its
  group would hold, never by a score of its own: a supply by its capability's
  value with it less without it (so a stack that would be the only source counts
  as the first, and one larger than the current source moves that one to second
  place), a piece of gear by the properties it adds. The stacks at Home are kept
  first while there is room, then the free slots take the best additions, then a
  stack replaces a kept one only when the Home after the move is worth more than
  the Home before it, from the same inputs. A Home purchase that merges into a
  stack the budget keeps uses no slot and fits; one that would merge into a stack
  put outside does not.

A stack outside its group's budget takes the role `Overflow`
(`borg_town_home::Role`): the planner never stores or buys it, and clears it
at Home (sold, or dropped when no shop buys it). Stock that is `Renewable`,
`Common` or `Reject` has no budget and is cleared as before. The soft
one-third supply goal (`home_supply_balance`) and its gear-for-supply
replacements are off while the groups are; no stack inside a budget is traded
for one of the other group. `town_home_borrow_free` lets a group place stacks in
the other's empty slots. The rules that a borrowed slot is the first given back
and that nothing is bought into one are not built (a borrowed slot holds a stack
a group has placed, like any other).

**Loop guards** (#368, #651, #1048): the visit's decisions are made once, from
the state on arrival, and stand for the visit (`Memory::decided`); an incumbent
keeps its slot unless what a challenger adds to the rest of the group beats
what the incumbent adds to it by `town_home_replace_margin_percent` (#1444); an evicted kind (for gear, the variant) is
not bought, stored or withdrawn again for `town_home_evict_cooldown_visits`
visits unless its score has risen past the margin; the stacks this visit
bought, stored or withdrew are never evicted; after `town_home_max_moves`
Home stores, withdrawals and evictions the visit places nothing new
(`shopping_max_bounces` stays the backstop); a kind is not both stored and taken in a
visit (`home_moves`, borg-rs#90).

**Version 2** (off): `town_home_shift_depth_step` above 0 gives the supply group
one slot from the gear group per that many levels of max depth past
`town_home_shift_from_depth`, up to `town_home_supply_slots_max`. The issue's
cross-group exchange (a stack of ten or more taking the weakest gear piece's
slot) is not built.

Shipped on at the owner's word (2026-11-29); 0 restores the single pool. Every
value is a hypothesis; nothing here is measured.

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `town_home_slot_groups` | 0 | flag | 0–1 | `borg_town_home_budget.rs:51` |
| `town_home_gear_slots` | 16 | slots | 0–24 | `borg_town_home_budget.rs:72` |
| `town_home_supply_slots` | 8 | slots | 0–24 | `borg_town_home_budget.rs:73` |
| `town_home_borrow_free` | 0 | flag | 0–1 | `borg_town_home_budget.rs:77` |
| `town_home_repeat_percent` | 25 | percent | 0–100 | `borg_town_home_budget.rs:267` |
| `town_home_spell_fail` | 25 | percent | 0–100 | `borg_town_home_budget.rs:248` |
| `town_home_fill_min_percent` | 10 | percent | 0–100 | `borg_town_home_budget.rs:272` |
| `town_home_reserve_target` | 5 | copies | 1–40 | `borg_town_home_budget.rs:151` |
| `town_home_gear_power_percent` | 100 | percent | 0–1000 | `borg_town_home_budget.rs:467` |
| `town_home_gear_cover_percent` | 100 | percent | 0–1000 | `borg_town_home_budget.rs:372` |
| `town_home_replace_margin_percent` | 25 | percent | 0–1000 | `borg_town_home_budget.rs:78` |
| `town_home_evict_cooldown_visits` | 3 | visits | 0–100 | `borg_town_home_budget.rs:79` |
| `town_home_max_moves` | 8 | moves | 0–1000 | `borg_town_home_budget.rs:80` |
| `town_home_shift_depth_step` | 0 | levels | 0–127 | `borg_town_home_budget.rs:74` |
| `town_home_shift_from_depth` | 30 | depth | 0–127 | `borg_town_home_budget.rs:76` |
| `town_home_supply_slots_max` | 12 | slots | 0–24 | `borg_town_home_budget.rs:71` |
| `town_home_rank_teleport` | 100 | weight | 0–1000 | `borg_town_home_budget.rs:126` |
| `town_home_rank_heal` | 90 | weight | 0–1000 | `borg_town_home_budget.rs:127` |
| `town_home_rank_speed` | 85 | weight | 0–1000 | `borg_town_home_budget.rs:128` |
| `town_home_rank_big_heal` | 80 | weight | 0–1000 | `borg_town_home_budget.rs:129` |
| `town_home_rank_level_escape` | 70 | weight | 0–1000 | `borg_town_home_budget.rs:124` |
| `town_home_rank_restore_life` | 60 | weight | 0–1000 | `borg_town_home_budget.rs:125` |
| `town_home_rank_mana` | 60 | weight | 0–1000 | `borg_town_home_budget.rs:126` |
| `town_home_rank_book` | 60 | weight | 0–1000 | `borg_town_home_budget.rs:127` |
| `town_home_rank_teleport_other` | 55 | weight | 0–1000 | `borg_town_home_budget.rs:128` |
| `town_home_rank_restore_stats` | 50 | weight | 0–1000 | `borg_town_home_budget.rs:129` |
| `town_home_rank_poison` | 45 | weight | 0–1000 | `borg_town_home_budget.rs:130` |
| `town_home_rank_destruction` | 40 | weight | 0–1000 | `borg_town_home_budget.rs:131` |
| `town_home_rank_banishment` | 35 | weight | 0–1000 | `borg_town_home_budget.rs:132` |
| `town_home_rank_glyph` | 30 | weight | 0–1000 | `borg_town_home_budget.rs:133` |

[Handover](handover/2026-11-28-1435-home-slot-budget.md)

## The Home gate reserve (#1417)

The shops sell few of what the next depth gates ask the pack for (Scrolls of
Teleportation, Potions of Healing, *Healing*, Life and Speed are in no regular
shop, `lib/gamedata/store.txt`), so a reserve builds only from what the Borg
finds or sees in the Black Market. With `town_home_gate_reserve` it banks the
kinds below at Home once max depth reaches `town_home_gate_min_depth` (5,
owner), well before the gates (`borg_town_gate_reserve.rs`). Version 1 of the
reserve fills the supply group of #1435 (`town_home_slot_groups`).

- **Kinds**: Scroll of Teleportation (the charges of a Staff of Teleportation
  count toward it), Teleport Level, Mass Banishment, Rune of Protection;
  Potions of Healing, *Healing*, Life, Speed, Restore Life Levels, Restore
  Mana (casters), Resist Poison; Mushrooms of Vigor and Purging and the stat
  potions that restore; Staffs of Teleportation, Healing, Speed, the Magi and
  *Destruction*, Wands and Rods of Teleport Other (one Home stack per kind,
  charges summed; the engine stacks them whatever the charges,
  `obj-pile.c:object_similar`). Not Clear Mind, Emergency or Terror (the Borg
  never eats them for their effect, `borg_junk.rs`), not Cure Serious or
  Critical Wounds (#1433), not staves or wands as stock for their own sake.
- **Target** (copies in the pack and at Home together): the count the
  `town_home_gate_lookahead`-th gate past max depth asks (`prepared_*`:
  Teleportation `dl10`/`dl26_min_teleports`, Healing `dl46`/`dl56_min_heal`/
  `dl100_min_healing_potions`, *Healing* and Life `..star_heal`/`dl100_min_star_heal_or_life`,
  Speed `dl100_min_speed_potions`, Restore Mana `dl100_min_restore_mana`), at least
  the count of the gate already passed; a kind no gate names uses
  `town_home_reserve_target`.
- **Deposit**: a carried stack keeps what the coming gate asks (the descent
  target, max depth + 1) and every copy beyond what Home still wants, and stores the
  rest, although it is not overweight and Home already holds the kind (the
  copies join that stack: no new slot). The planner's floor (`KitItem::gate_reserve`,
  bits 16-23 of a plan record's kit flags) takes it as one more reserve.
- **Buy**: a Home purchase of a kind below its target is offered although the
  kit holds the kind (`home_value`). It goes through the existing reserve
  purchase: after the trip's needs, within the gold reserve and
  `borg_black_market_max_percentage`, one copy a visit.
- **Withdraw**: before Recall, when the descent target reaches a gate,
  `withdraw` takes from Home what the pack lacks for the gate, one copy a step.
  The gates (`borg_prepared`) still count the pack only; a Home reserve helps
  a gate only once withdrawn. A kind stored this visit is not taken out, and one
  taken out is not stored again (`home_moves`, borg-rs#90).

Shipped on at the owner's word (2026-11-29); 0 restores the single stack per kind. Every number is a hypothesis.

| parameter | default | unit | range | source |
|---|---:|---|---|---|
| `town_home_gate_reserve` | 0 | flag | 0–1 | `borg_town_gate_reserve.rs:138` |
| `town_home_gate_min_depth` | 5 | depth | 0–127 | `borg_town_gate_reserve.rs:137` |
| `town_home_gate_lookahead` | 1 | gates | 0–10 | `borg_town_gate_reserve.rs:125` |

[Handover](handover/2026-11-28-1417-home-gate-reserve.md)

## Carried swaps and the Home (#1315)

The weapon and armour swaps are chosen from the pack only
(`borg_trait_swap.rs`), so a swap stored at Home is never used. The
ranked Home backup plan no longer stores the active swap, and the live
planner leaves a carried active swap out of its kit, so no disposition
stores, sells or drops it. A digger skips
the depth gate below. Its tunnelling bonus read `pval`, which 4.2 diggers
leave at 0, so before #1320 no swap was carried below it in practice.

Both swaps were carried only from max depth 50 (C Borg: "they are heavy").
That depth is now a parameter. The default keeps the earlier play; a lower
value is a hypothesis for the zoo.

| Parameter | Default | Unit | Range | Read at |
| --- | --- | --- | --- | --- |
| `swap_carry_min_depth` | 50 | level | 0–128 | `borg_trait_swap.rs:654` |

Taking a swap out of Home for the coming trip is not implemented (owner
decision pending in #1319). [Handover](handover/2026-11-27-1315-swap-home.md)

## The digger as the tunnelling swap (#1320)

Between max depth 25 and 40, with under 100,000 gold, `weapon_value`
(`borg_trait_swap.rs`) adds `digger * 3500 + 1000` to a carried digger's
value as the weapon swap. The C Borg takes `digger` from the item's `pval`
(`borg-trait-swap.c:274`). 4.2 objects leave `pval` at 0 and keep digging
power elsewhere, so the reward never applied, and a digger became the swap
only by its melee value. A plain Shovel at max depth 30 got swap value -1.

With `swap_digger_tunnel`, `digger` is the digging power a wielded digger
gives (`player-calcs.c:1959-1969`). That is its DIG_1/2/3 level plus its
tunnelling modifier: a Shovel 1, a Pick 2, a Mattock 3 (`object.txt`).
*Of Digging* adds TUNNEL[d4] and *of Earthquakes* TUNNEL[d6]
(`ego_item.txt`), so `digger` is 1–3 without an ego and up to 9 with one.
The reward is then 4,500 to 32,500, against 11,500 at most for the pval
scale the C constants were set for.

The Borg reads the item's actual tunnelling modifier, as it reads every
modifier (`borg_item_analyze.rs`, as the C Borg's
`borg-item-analyze.c:492-494`). The engine counts it only once the
tunnelling rune is known (`player-calcs.c:1967-1968`), so an unidentified
digger ego is valued on a number the player has not seen.

The other gates are unchanged:
- a digger is not noticed while the wielded weapon digs;
- it is not noticed while Stone to Mud is castable at 40% fail or better;
- a worthless or cursed one is skipped.

The default 0 keeps the C reading. It ships at 1 in `harness/pborg.yaml`,
with smoke identical, so it is a hypothesis until the zoo measures it.

| Parameter | Default | Unit | Range | Read at |
| --- | --- | --- | --- | --- |
| `swap_digger_tunnel` | 0 | flag | 0–1 | `borg_trait_swap.rs:668` |

[Handover](handover/2026-11-27-1320-digger-tunnel.md)

## A digger does not replace the combat weapon (#1361)

Two paths choose the weapon slot under the ranked gear plan
(`town_gear_home_backups`). The plan (`borg_spare_gear::gear_plan`) ranks
weapons by equipment power and skips diggers: a digger in the weapon slot
is only for tunnelling. The routine trial in `borg_wear_stuff` ranks each
remaining pack item by the whole kit's power, diggers included. A recorded
level 27 Priest on a DL5 staircase wielded 2,026 times, alternating
'Narthanc' and a Shovel of Earthquakes <+4 STR>: the trial wielded the
shovel, and the rule that wears equipment while a digger is wielded ran the
plan, which put the dagger back.

With `wear_digger_keeps_weapon`, a digger is a digger: it is wielded only
when no combat weapon is at hand.
- The trial skips a digger while a combat weapon is worn. A digger is still
  worn when the weapon slot is empty or holds another digger.
- The plan replaces a worn digger with any combat weapon it can wear,
  whatever their power. In the `digger-only` case a plain Dagger (1d4)
  (+0,+0) replaces the Shovel of Earthquakes (+18,+11) the moment it enters
  the pack.
- The plan still chooses between combat weapons by power.
- The Borg's own dig check, `borg_can_dig`, judges a dig by the skill with
  the best carried digger in the weapon slot (`carried_digger_skill`). This
  mirrors the engine's choice (`player-util.c:744-789`). The inherited check
  read the worn kit's skill only, which assumed the digger was wielded.
  With the dagger kept, a Human Priest's worn skill is 5, below granite's
  40, and 52 with the carried Shovel of Earthquakes (`digger-dig-gate`).
  The trial re-observes the kit with each carried digger and is kept for
  the Borg's turn. The carried skill counts only when a usable carried
  digger exists and the engine gives that skill a chance at the terrain
  (`engine_dig_chance`, `player-calcs.c:1651-1665`). Without that, the
  twitch allowance could lower a threshold below what the engine digs: at
  20 twitches granite's falls to 30, but granite needs skill above 40. Tunnelling
needs no wield: the engine wields a carried digger for each tunnelling turn
and puts the weapon back (`cmd-cave.c:534-583`). Without the ranked plan
the wear trial is unchanged.

The same flag keeps a wielded, uncursed digger in the weapon slot against
the remove trial (`borg_junk.rs:borg_remove_stuff`). With nothing else to
wield, that trial ranked bare hands above the shovel only because a carried
digger earns the tunnelling swap reward (above), and the wear trial then
put the shovel back on: in the `digger-only` case the Borg took it off and
on at thinks 57, 60 and 239 until it found a Rapier. A combat weapon
replaces the digger through the plan.

The default 0 keeps the inherited trial. It ships at 1 in
`harness/pborg.yaml`, a fix of a loop rather than a tuning, checked by the
native cases `digger-swap-loop` and `digger-only`.

| Parameter | Default | Unit | Range | Read at |
| --- | --- | --- | --- | --- |
| `wear_digger_keeps_weapon` | 0 | flag | 0–1 | `borg_item_wear.rs:945` |

[Handover](handover/2026-11-27-1361-digger-swap-loop.md)

## One digging tool is enough (#1464)

Owner rule: keep the best usable digger, whether a shovel, a pick or a
mattock, and make a weaker tool a spare. A Dunadan Blackguard on DL16
carried two plain 6 lb Shovels, (+1,+5) and (+3,+5). At turn 3,435,921 it
still carried a (+4,+1) Shovel of Digging, a (+10,+9) Shovel of Earthquakes
and a (+7,+5) Shovel of Digging, three pack slots and 18 lb.

Diggers are outside the ranked gear plan (`planned_slot`), so they fell to
the unplanned fallback in `redundant_copies`: a weaker shovel was released
only when two better ones were carried (`UNPLANNED_GEAR_CUTOFF` = 2),
"better" compared `pval`, which 4.2 diggers leave at 0 (#1320), and the
active weapon swap was never released.

With `digger_keep_best`, `redundant_copies` ranks the worn and carried
diggers by:
1. the digging skill the character gets with the tool wielded
   (`digging_skills`, the Borg's own notice, `BI_DIG`): the DIG_1/2/3
   level and tunnelling modifier (`player-calcs.c:1959-1969`), the
   Strength the tool gives (`:2240-2246`), its weight bonus when it can be
   held (`:2291-2307`) and the runes known, as the engine picks its tool
   (`player-util.c:744-789`);
2. the lighter tool;
3. to-hit plus to-dam.

One digger ranks first and stays; every other one is released like any
spare. An exact tie keeps the earlier (worn, then pack order). The dungeon
drop (`ranked_pack_spare`), the town sale (`borg_town_live.rs`, both
through `unplanned_pack_excess`) and the Home release use this one
function, so they pick the same tool.
- **The weapon swap does not keep a weaker digger.** One tool is chosen
  across the worn and carried diggers, and the swap follows the survivor.
- **A weaker wielded digger gives way** to a better carried one
  (`better_digger_than_wielded`, called from `borg_wear_stuff`): with a
  digger in the weapon slot, one that digs strictly better is wielded
  whatever the power model says, and the displaced tool is then a pack
  spare. The routine wear trial no longer swaps one digger for another, so
  the two cannot take turns. A cursed or sticky wielded digger stays, and
  an encumbered Borg does not give up Strength for the replacement, as in
  the routine wear trial.
- **Scoring does not touch the loadout.** `digging_skills` restores the
  kit, the traits and the teleport readiness (`use_teleports`,
  `use_teleport_or_level`) that the notice rebuilds; `carried_digger_skill`
  (#1361) does the same.
- **A lone digger stays**, and so does the combat weapon: a combat weapon
  is never a digger peer, so #1361's rule is untouched, and nothing here
  wields anything.
- **A digger at Home is no alternative to a carried one.** Nothing fetches
  a digger from Home for the dungeon (diggers are outside the plan), so a
  carried digger is not released for it. A carried better digger does
  release a weaker one at Home. Fetching a better digger is #1466's
  business, not this change's.
- Only known, uncursed diggers are ranked (`can_rank`), on either side, so
  the one kept is usable, and an unidentified one is neither released nor
  counted.

The default 0 keeps the inherited comparison. It ships at 1 in
`harness/pborg.yaml`, a hypothesis: the zoo has not measured it. Checked
by the unit test `one_digger_is_kept_the_best` and the native case
`digger-keep-best` (the three recorded tools, the swap on the weaker
shovel, a lone tool with a better one at Home, the readiness, a wielded
weaker digger, a worn combat weapon).

| Parameter | Default | Unit | Range | Read at |
| --- | --- | --- | --- | --- |
| `digger_keep_best` | 0 | flag | 0–1 | `borg_spare_gear.rs:1099` |

[Handover](handover/2026-11-28-1464-one-digger.md)

## Realistic depth gates and the Cure Critical Wounds floor (#1438)

The registry holds **2681** parameters with these two.

One usable long-range teleport now satisfies the DL10 gate and restock
check (`prepared_dl10_min_teleports`, `restock_dl10_min_teleports`: 1). The
shops sell no Scroll of Teleportation (`store.txt`, Alchemist); the Magic
shop's Staff of Teleportation is normal stock, so the counts of 2, 3, 5 and
8 could only come from the dungeon. The shipped DL20 restock and DL26 gates want 2, DL36's teleport or
Teleport Level 2. DL21 wants fire and one other basic resist, DL26 any two of
cold, lightning and acid from any source (worn, swap gear or a Resistance
spell, as the single checks count them) through the new combined check, with
its three single checks set to 0, and 8 Cure Serious or Critical Wounds,
which the town targets can reach. All hypotheses, not yet measured.

The teleport floors count uses (`PreparedState::use_teleports`, filled by the
inventory notice): a Staff of Teleportation is the usable charges of the stack
the escape routine picks and nothing when empty, a Teleport Level scroll counts
once, the teleport spell 1000 and a ready activation one, and none of them
while a known teleport curse holds (`escape_teleport_block`); the `BI_ATELEPORT + BI_AESCAPE` sum credited an empty staff
and counted a staff's slot and its charge both.

`town_ccw_gate_floor` makes the town planner's Cure Critical Wounds row
cover the DL10 gate's copies (`prepared_dl10_min_cure_critical`, until
`prepared_dl10_cure_critical_until_clevel`) as a requirement, before the
dear rows' Recall gate (`town_prepared_dear_after_recall`) counts, and a
shortage is noted when shopping ends. The shipped Cure Critical staple is 4
copies (was 2) and the Cure Serious staples 2 higher per class.

| Parameter | Default | Shipped | Unit | Range | Read at |
|---|---|---|---|---|---|
| `prepared_dl26_min_basic_resists` | 0 | 2 | count | 0–3 | see the table above |
| `town_ccw_gate_floor` | 0 | 1 | flag | 0–1 | see `params.rs` |

[Handover](handover/2026-11-28-1438-dl10-teleport.md)

## A staff is used from a stack that has a charge (#1450)

`inventory_staff_charged_stack` (shipped 1, compiled default 0, RULES 28): the
staff uses, their failure probes and the readiness teleport count pick the
stack of a staff through `borg_slot_charged`, the smallest pile that still has
a charge, in place of `borg_slot`, the smallest pile whether or not it is
empty. An empty singleton beside a charged stack of the same staff no longer
refuses the use. 0 is the earlier choice.

Readiness counts a Staff of Teleportation's charges only while the ordinary
staff-use failure limit (`item_use_staff_use_max_failure`) lets the Borg use it.
A staff has no activation, so the `BI_ATELEPORT + BI_AESCAPE` trait sum credits
its charges whatever its failure rate (`borg_activate_failure` answers 100 for
an item without an activation); the readiness count does not. Correction of
the #1438 text above: that sum was not what held a poor device user's staff
back.

| Parameter | Default | Shipped | Unit | Range | Read at |
|---|---|---|---|---|---|
| `inventory_staff_charged_stack` | 0 | 1 | flag | 0–1 | see `params.rs` |

[Handover](handover/2026-11-28-1450-staff-stack.md)

## Wands and rods are used from a stack that has a charge (#1475)

`inventory_device_charged_stack` (shipped 1, compiled default 0, RULES 28): the
wand and rod uses, their failure probes and the carried-device tests pick the
stack of a wand or rod through `borg_slot_charged`, the smallest pile that has a
charge (a rod stack that is not all charging), in place of `borg_slot`, the
smallest pile whether or not it is empty. Staffs keep their own switch,
`inventory_staff_charged_stack`. 0 is the earlier choice.

| Parameter | Default | Shipped | Unit | Range | Read at |
|---|---|---|---|---|---|
| `inventory_device_charged_stack` | 0 | 1 | flag | 0–1 | see `params.rs` |

[Handover](handover/2026-11-29-1475-wand-rod-stack.md)

## Arrival unload: the planner's disposals first, then the cheapest copies (#1473)

A CL13 Mage on Track P `f5db1d16` (borg-cemetery
`incidents/2026-11-29-mage-town-recall-churn`) arrived at 97.8 lb. The
arrival unload (`unload_arrival_kit`, `town_shop_overloaded = 2`) dropped 37
supply copies, among them 8 Word of Recall and 5 Cure Critical Wounds,
because `surplus_drop` ranked copies only by their fractional surplus over a
fixed target (Recall: 8 over `town_recall_reserve` 2, the first). The town
planner then sold three spare Books of Magic Spells, an unknown Potion of
Constitution and a Staff of Detect Evil (14.2 lb, its own dispositions, which
the unload never consulted) and bought 8 Recall back.

- `town_arrival_planned_disposals`: before the unload drops any supply
  surplus, it carries out the planner's first pack disposal (a sale, a drop
  or a Home deposit, `borg_town_shadow::live_disposal`, in the planner's own
  room-freeing order and ahead of its purchases). While the pack is
  encumbered (allowance below 0) it tries the lighter Home loadout before a
  protected copy goes.
- `junk_drop_by_value`: the supply copy that goes next is the one whose
  removal costs the carried-supply curves least per pound
  (`Model::removal_loss` over the copy's weight). Word of Recall, Cure
  Critical Wounds and the teleport and level escapes
  (`Model::protected_supply`) go only after every other copy, and only while
  the pack is encumbered, never for the departure room alone. The fractional
  surplus breaks ties. The same rule serves the slowed dungeon drop
  (`borg_drop_slow` with `town_shop_overloaded = 2`).

After the review of #1476 (Codex, `37508eee`):

- the Cure Critical Wounds the next depth band's gate wants
  (`ccw_gate_floor`) are a hard floor for every drop, active prepared row or
  not; `Model::protected_supply` knows Cure Critical Wounds by its kind (its
  staple row exists only from `town_variety_min_depth`);
- with both switches on, the live planner never sells or drops a protected
  copy (it values Cure Critical Wounds low, #1433, and sold 6 of 9 to make
  room after the torch purchases); Home deposits stay its own;
- the purchases after the arrival can use up the departure room: when the
  planner would leave short of it, the departure trim drops supply surplus by
  the same rule, then deposits protected surplus at the Home (within
  `deposit_fits` and the visit's Home moves), with no purchases until the
  Borg leaves; a quiver trim and the lighter Home loadout come before any
  protected copy;
- in town, the copies of the chosen stack that its targets let go and the
  weight still needs are dropped in one command
  (`Model::removable_copies`).
- after the re-review (`3b0fed2e`): a Home deposit the Home refused this
  visit or would not take now is not chosen again, by the departure deposit
  or the arrival pre-pass; and a departure trim in progress counts as a
  loadout in preparation, so the lighter swap it starts may acquire its
  piece. A refused sale or deposit is kept out of the shared dispositions
  every live selector reads (second re-review, `a2c5f8bd`).

Both ship 1 as a fix (RULES 28). The effect on play is not measured. The
native regression is `engine/tests/test_town_arrival_unload.py` with the
fixture `arrival-supply-surplus.build` (seed 105: no town monster interrupts
the first visit; a visit ends at the first think below the town).

| Parameter | Default | Unit | Range | Read at |
| --- | --- | --- | --- | --- |
| `junk_drop_by_value` | 0 | flag | 0–1 | `borg_junk.rs:1191` |
| `town_arrival_planned_disposals` | 0 | flag | 0–1 | `borg_town_live.rs:1265` |

[Handover](handover/2026-11-29-1473-arrival-unload-order.md)

## A harmful stack is ignored only where it leaves the pack (#1481)

A Human Priest on Track P `8fb22590` (borg-cemetery
`incidents/2026-11-29-priest-shop-slowness-39331`) stood on the Alchemy
shop's entrance with 5 known Potions of Slowness. The arrival unload
(`unload_arrival_kit`) chose the stack every think (`surplus_drop` puts
harmful stacks first), and `drop_surplus` sent `k f a`: the ignore menu's
"This item only", because the Borg could throw the kind later
(`retain_for_throwing`). On a shop square obj-ignore.c:ignore_drop (684) does
not drop an ignored carried object, so the stack stayed, and the next `a` was
"Unignore this item" (ui-object.c:1724/1726). The trace has 1,167 such thinks
at game turn 39,331. Replayed from the save, the loop ends only at the town
visit's bounce limit (`antibounce_count > 1350`, 1,349 thinks).

`junk_harmful_ignore_off_shop` (shipped 1, compiled default 0, RULES 28): on
a shop square `drop_surplus` first steps to adjacent clear floor
(`step_to_drop_floor`, #1397's check), or acts not at all when no safe grid
is next to it, so other checks take the turn. Off a shop square a stack
already marked ignored is only inscribed instead of going through the menu
again: cmd-obj.c:do_cmd_inscribe sets `PN_IGNORE`, and ignore_drop drops the
marked stack at once (cmd-pickup.c 77, 419 never pick it up again). A stack
whose native inscription holds `!d` or `!*` (`CarriedObject::note`, the whole
quark that obj-util.c:check_for_inscrip searches, not the Borg's 80-byte
description) keeps its slot and its note and leaves the turn to other checks.
0 is #1256's ignore wherever the Borg stands. The throw policy is unchanged.

Review of #1482 (Codex, `a7036811`): the first version inscribed the marked
stack and then queued `d` with its letter. The inscription had already
dropped it, so the `d` dropped the next stack in that slot (8 Phase Door on
the Cemetery save). The re-review (`d0b925fe`) found the `!d`/`!*` check read
the Borg's description, which cuts a long inscription: a marker after 60
letters was overwritten and the stack dropped.

| Parameter | Default | Shipped | Unit | Range | Read at |
|---|---|---|---|---|---|
| `junk_harmful_ignore_off_shop` | 0 | 1 | flag | 0–1 | see `params.rs` |

[Handover](handover/2026-11-29-1481-shop-ignore-loop.md)

## The ranked plan and the wear trial agree on a swap (#1505)

A recorded level 11 High-Elf Paladin (Track P build `213ba7a8`) wielded 976
times on staircases, alternating the Dagger 'Narthanc' (1d4) (+9,+12) [+10]
and a War Hammer (3d3) (+2,+5) <+1>, both `{??}`. Two paths choose the
weapon slot under the ranked gear plan (`town_gear_home_backups`), and they
weighed the same swap differently:
- The routine trial in `borg_wear_stuff` weighs the whole kit with the
  displaced weapon in the pack. The hammer's +1 STR lifts the carry limit
  from 2,200 to 2,400, so the load of 1,329 is over the point where
  'Narthanc' loses a point of speed (1,320, `borg_trait.rs`: half the limit
  plus a tenth) and well under the hammer's (1,440). The trial scored the
  hammer above 'Narthanc' by about 53,000 and wielded it. The hammer is
  `{??}`, so it is not in the plan (`can_rank`), and the trial owns it.
- The plan (`borg_spare_gear::gear_plan`) scores each candidate with the
  pack's other candidates removed and the displaced weapon gone, so it
  weighed 'Narthanc' at 1,192, under the threshold, and scored it above the
  hammer by 5,173. 'Narthanc' is a visible artifact weapon, which the plan
  may wear without its runes. It wielded 'Narthanc' back, at the real load.

With `wear_ranked_power_check`, the plan's upgrade is declined while the
whole-kit trial (`borg_item_wear.rs:trial_power`, the trial block the
routine path uses, without the ranged-coverage veto) says the swap lowers
the power the Borg measures now (`borg.power`). The two can no longer
disagree on the same swap, whatever bonus or load tips the balance. A
combat weapon still replaces a worn digger whatever the power
(`wear_digger_keeps_weapon`, above): that is policy, not a power choice.
With no empty pack slot to simulate, the plan is followed as before.

From the Codex (GPT-6) review of the PR:
- The ranged-coverage veto of the wear trial reads the kit while the
  candidate is worn. The first version of the split read it after the old
  piece was restored, so with 'Narthanc' as the only ranged attack the
  hammer's trial saw 'Narthanc's Fire Bolt still there and passed.
  `trial_power` now returns the coverage with the trial
  (`weight-swap-ranged`: no launcher, the hammer must not be wielded, at
  the flag 0 and 1).
- The plan names one candidate per slot. When it is declined, the slot's
  group goes to the routine trial, which tries every candidate of it on the
  whole kit (`weight-third-weapon`: a known War Hammer (+2,+6) [+6] <+1 STR>
  is wielded over the hidden-rune hammer, and 'Narthanc' stays declined).
- A piece the plan owns, tried by the routine trial after its group was
  declined, keeps the plan's eligibility of the piece it replaces
  (`allows_ranked_wear`: not sticky, not the One Ring, not marked), for the
  weapon slot and for each finger. Without it the trial could score taking
  off a sticky ring, which the engine does not offer. Rereview of the PR;
  covered by a unit test of the predicate, no native ring case.
- The town organizer (`borg_town_live::organize_gear`) applies the same
  check before it schedules `WEAR_UPGRADE`, so it does not wear what the
  ordinary pass declined. Checked by inspection; there is no native town
  case.

The native cases `weight-swap-loop` (the two weapons at a load half a pound
over 'Narthanc's threshold: one wield, to the hammer, kept) and
`weight-upgrade` (a plain Dagger wielded, 'Narthanc' in the pack: still
worn, once) run in `engine/tests/test_stair_handoff.py`
(`WeightSwapLoopTest`). At 0 the plan wields 'Narthanc' back on the next
think. On the recorded checkpoint (borg-cemetery PR 177) the same change
keeps the hammer until a scroll read lowers the load under 1,320, then the
plan wields 'Narthanc' once.

It ships at 1 in `harness/pborg.yaml`, a fix of a loop rather than a tuning.
The smoke suite plays the same games at the shipped value.

| Parameter | Default | Shipped | Unit | Range | Read at |
|---|---|---|---|---|---|
| `wear_ranked_power_check` | 0 | 1 | flag | 0–1 | `borg_item_wear.rs:973` |

[Handover](handover/2026-11-29-1505-weight-swap-loop.md)

## Necromancer spell scoring (#1514–1516)

The shipped profile sets `borg_param_attack_necromancer_spell_scoring` to 1.
Tap Unlife values the nearest undead and its mana return. Vampire Strike
values the nearest living victim, healing and the danger across legal landings.
Dispel Life scores living monsters in view. Dark Spear scores each monster
on its beam. Set the switch to 0 to compare with the previous targeting and
scoring. The native fixture runs both settings.

## Blackguard Leap into Battle (#1517)

`attack_leap_min_damage` is 10 HP in compiled defaults and the shipped
`harness/pborg.yaml`, per the owner’s direction on 2026-11-29. A value of
0 disables the spell. The ordinary planner uses its HP estimate and the
focused planner converts the floor to millihitpoints for its expected
damage. Both compute landing and blow count from the same route.
The historical Phase P2 table records the old message-feedback parameter
at its original snapshot.

## Overlapping stacks give way to a missing fundamental supply (#1556)

Owner's packing rule (#1556): when two stacks cover the same need and a slot
is needed for a fundamental capability the kit lacks, keep the stack that
covers the shared need best and free the other slot. The recorded kit (CL27
Dwarf Blackguard, Track P `5269df44`, borg-cemetery PR 181) carried 3 Rods
and 3 Staves of Curing in two slots and no Cure Critical Wounds. Both devices
cure blindness, cuts, poison, stun and confusion (`object.txt:4327-4342`,
`4769-4784`); the potion also heals 60 and cures amnesia (`object.txt:3192-3208`).
That departure had four free slots, so this rule alone would not have changed
it: it covers the slot-constrained case the issue's acceptance checks name.

The fundamental rows (`FUNDAMENTAL`; owner, 2026-11-29: "Recall: Yes. Phase
Door: No. Light Reserves: Yes. Food: Yes. And anything that is considered
fundamental for the DL you are supposed to visit with your CL") are the
prepared Cure Critical Wounds row, the Recall and light reserves, food, and the
depth gate's consumables (`GATE` and the six rows after it). The gate rows are built with the model:
`borg_prepared::consumable_shortfalls` runs the gate's static checks
(`shallow_requirements`, `deeper_requirements`) at the journey's depth, relaxes
each failed threshold in turn so the checks behind it are seen, and keeps the
consumable ones (Word of Recall, food, fuel, teleports, the cure counts, Cure
Critical Wounds), one row per requirement with its own missing copies; every
ware, pack and Home stack that counts toward one of them supplies that row a
unit a copy. A row's weight is the trip weight a missing copy. It counts in the
plan's value only once a slot is made or held for it (`Model::value_gate`):
before, the solver sees nothing, and it is never a reserve floor or a grouping
bit. A row is short when the pack holds less than its hard target
(`Model::short_fundamentals`). A stack *overlaps* when every capability it
supplies (a row with weight) another kept pack stack also supplies, and that
stack can act now (`Model::covers`, the `ACTION` marker, by the runtime's own
readiness: `borg_item_use::device_ready_now`, the charge the inventory analysis
sets, a rod stack with one rod ready included, and the use routines' failure
limits): a consumable or a ready staff or wand covers anything; a ready rod
covers only a rod; a device that is not ready covers nothing. So a Rod of Curing never stands in for
the Staff of Curing the urgent blindness and confusion routines use
(`borg_caution.rs`, the confusion and blindness chains). An overlapping stack may
not supply a short row or hold a reserve floor, and unknown, just bought,
artifact, protected, gate-reserve and last-book stacks never give way.

- **Town** (`borg_town_utility::make_way`, after the dispositions and before the
  Home withdrawals). A source of a short row (a shop ware outside the Black
  Market, a Home stack, or an urgent purchase the budget could not fit, judged
  without the credit the urgent pass gave it) that does not fit the pack, for want
  of a slot or of weight (owner: "weight is an where you also choose to make
  room"), may have an overlapping stack give way when removing it lets more of
  the source fit. The exchange's net gain at each number of copies
  (`WayPair::net`) is what the kit gains with them and without the stack (the
  gate's worth included), less what it had with the copies that fitted anyway,
  less the solver's cash loss and the stack's own loss (`Utility::keep`, power
  included); the pair with the most is chosen. The stack goes to the Home when it
  has room, else in place of a weaker Home stack where one can leave without a
  pack slot, else sold, or dropped when no shop buys it. While a slot is held for
  a short row, a Home withdrawal does not take it unless the withdrawn stack
  supplies that row; one that does is taken when it adds anything there. The plan
  keeps the exchange only if it acquires that very supply (the shop ware bought,
  the Home stack withdrawn; an urgent purchase is bought first by the live
  selector) and `net` at the copies acquired is above 0; otherwise the step is
  solved again without the rule (`borg_town_record::step_with`). The live
  adapter (`borg_town_shadow`) keeps both moves or neither: a disposal or a Home
  withdrawal it bars cancels the other. Each of the two moves carries its whole
  stack in one command, and the exchange must fit the visit's Home moves
  (`borg_town_home_budget::moves_remaining`): when the store and the withdrawal
  do not both fit but the withdrawal does, the stack is sold (or dropped)
  instead, unless it is a protected trip supply; else neither move. With
  `town_shop_overloaded` 2 the live adapter offers only the copies that fit the
  current weight; the copies it cut are marked in the model (`OFFER`), so a
  source the weight cap hid is still a source, and the exchange's purchase is
  offered them back (the solver's weight limit and the executor's still bound
  it). An urgent source can be a Home stack as well as a ware. Not on departure.
- **Dungeon** (`borg_junk::borg_drop_hole`). While a fundamental row is short,
  the overlapping stack with the least loss (`Model::redundant_pack_stack`)
  takes the place of the power-ranked scan's choice only when the kit loses
  less without it than without that choice, or when the scan finds nothing. It
  is offered only if the scan itself would offer it (`hole_keeps`: the scan's
  own keep checks, in its order), and never an exploration reserve or a stack
  pending inspection; under the safe-drop conditions of the ranked cleanup.

The switch travels in bit 2 of a plan record's `storing` row, so a replay keeps
its dispositions. It ships at 1 in `harness/pborg.yaml` as a fix (RULES 28). A
hypothesis: no zoo comparison yet.

| Parameter | Default | Shipped | Unit | Range | Read at |
|---|---|---|---|---|---|
| `town_overlap_make_way` | 0 | 1 | flag | 0–1 | `borg_town_utility.rs:339` |

[Handover](handover/2026-11-29-1556-overlap-slots.md)

## Unload spare equipment in town (#1573)

With `town_unload_spares` the live town planner clears the pack's spare
equipment at the first chance of a visit, before the arrival unload and the
urgent purchases (`borg_town_live::unload_spare`). Before it, the gear
cleanup (`organize_gear`) waited behind every urgent purchase, and a regular
backup stayed in the pack whenever Home had no room. The step first runs
that ranked cleanup (wear an upgrade, make Home room for a backup under the
#1435 budget, release what the plan releases, an identified piece to Home
first), then takes each pack piece of an equipment slot (weapons,
launchers, armour, rings, amulets) still carried, except:

- the active weapon or armour swap (`borg_junk::is_swap`);
- the upgrade the ranked gear plan wears next, and while that upgrade waits
  any piece that beats the worn one (`gear_plan`);
- one copy of a stack that beats the worn piece while a full pack keeps the
  plan from wearing it (review of #1578), also when the ranked cleanup
  (the melee cap included) would release every copy: the other copies leave,
  and with one left the plan wears it;
- lights (their fuel and light reserve, #1546), diggers (the engine wields a
  carried one to tunnel, cmd-cave.c:534-583), throwing weapons (#1200), the
  One Ring, and a piece with an inscription of the player's own.

Where it goes:

| piece | first | else |
|---|---|---|
| identified | Home (`STORE`), while Home takes it: the native store has room, the #1435 budget has a free gear slot or the deposit merges into a Home stack (the engine's own `object_mergeable` in `OSTACK_PACK` mode, as store.c:847 asks for the Home), keeps it inside and has moves left | dropped; a melee weapon the #1416 cap releases is sold or given to a shop first |
| unidentified (`needs_ident` or unaware) | the first shop that takes it by the native buy lists (store.txt:43-87: the General Store and the Armoury also take cloaks; the Black Market takes anything), whose sale teaches its runes (store.c:532-534 and 1948-1952, 0 gold under `birth_no_selling`) | dropped |

A melee weapon the #1416 cap releases does not go to Home: the cap counts
Home and pack together. A refused deposit or sale is remembered for the
visit (`sale_rejected`), so the next decision drops the piece, and a piece
stored this visit is not released from Home again before the visit ends. The
step needs the ranked gear plan (`town_gear_home_backups`) and is off while
the Recall-first loadout is on (`town_shop_overloaded` 0 or 1 with
`town_loadout_power_loss`), which wears a lighter carried piece. Owner rule
of 2026-11-30, shipped on in `harness/pborg.yaml` as the fix of an observed
defect (RULES 28); not measured. 0 restores the earlier cleanup. Recorded
case: Borg Cemetery [PR #184](https://github.com/diegoami/borg-cemetery/pull/184).

| Parameter | Default | Shipped | Unit | Range | Read at |
|---|---|---|---|---|---|
| `town_unload_spares` | 0 | 1 | flag | 0–1 | `borg_town_live.rs:270` |

[Handover](handover/2026-11-30-1573-unload-spares.md)

## Spares stay at Home until displaced (#1586)

Owner rule of 2026-11-30, after PR #1578: spares "will go home until they
are displaced by something more important and if there is no room left, the
first to go are the equipments occupying slot which have already a spare,
apart from what the character equips". On the melee cap: "the rule replaces
the cap, just do not make me carry redundant".

- `town_home_melee_spares` ships at 0 (was 2): no cap of two spare melee
  weapons. A redundant weapon still leaves the pack: `town_unload_spares`
  sends it to Home like any other identified spare.
- `town_home_spare_displacement` (shipped 1): when Home has no room for an
  identified spare (`home_takes_spare`) and its own equipment slot holds no
  spare at Home (fewer than two for the ring fingers), a Home piece of a slot
  that holds more than that gives way (`town_home_spares_per_slot`, 1: one
  spare per slot, twice that for rings; `borg_town_live::displace_for`,
  `displacement_victim`). The least valuable goes first, an artifact last.
  A staged Home loadout and a piece Home refused to give back stay. The piece
  is withdrawn and sold where a shop pays, else dropped
  (`release_home_stack`); a piece taken from Home this visit is not stored
  again. When no slot has a second spare, the spare is dropped as before
  (#1573), and the #1435 budget's ranking still governs everything else.
  Worn gear never counts.

Shipped on as the owner's rule (RULES 28); not measured. 0 restores #1573's
drop.

| Parameter | Default | Shipped | Unit | Range | Read at |
|---|---|---|---|---|---|
| `town_home_spare_displacement` | 0 | 1 | flag | 0–1 | `borg_town_live.rs:265` |
| `town_home_melee_spares` | 0 | 0 (was 2) | count | 0–8 | `borg_town_live.rs:260` |
| `town_home_spares_per_slot` | 1 | 1 | pieces | 1–8 | `borg_town_live.rs:2628` |

[Handover](handover/2026-11-30-1586-home-spare-displacement.md)

## The weight a kit carries is priced by the speed it costs (#1577)

Owner, 2026-11-30: no hard weight limit on what PBorg buys, takes from the Home
or keeps. Before, the town planner, its live adapter and the execution checks
held every acquisition to the carry allowance `BI_CARRY / 2 - BI_WEIGHT`. The
engine (`player-calcs.c:2222-2229`) takes the first speed point only at
`BI_CARRY / 2 + BI_CARRY / 10`, one more for each further tenth, so the
allowance refused weight that cost no speed at all (12 lb at `BI_CARRY` 1200).

With `town_carry_speed_cost` the planner prices a kit's load by its durable
speed (`borg_town_carry`): the unloaded speed is `BI_SPEED` less what does not
last (timed haste, slowness and terror, a gorged stomach, the bat form), with
the load's penalty given back; equipment speed, slowing curses and Strength
from gear count. Each point the load costs is priced at the speed it is lost
at: `town_carry_speed_percent` of the trip weight (`borg_town_w_trip` times the
trip's exposure) at or above `town_carry_speed_pivot`, and
`town_carry_speed_growth` percent of the point above it for each point below.
The same price decides:

- **purchases** (`borg_town_solve::solve_load`): no weight limit; the whole
  basket's load is subtracted from its value, with what a try-on puts on (its
  speed and its weight limit, measured on the durable kit without the load,
  `borg_town_carry::durable`, so the power a ware adds does not count the
  load twice);
- **Home withdrawals**: a withdrawal pays for the speed its weight costs;
- **stores, sales and drops**: a stack's copies go when the speed they regain
  is worth more than they lose (less what they are still worth at the Home
  when stored), only the copies the band needs; stacks no one of which crosses
  a band alone are shed together when the group's reward exceeds its loss,
  the reward counted once (`borg_town_utility::speed_group`);
- **the live layer**: the execution checks keep slots, gold and the store's own
  limits but no weight limit; the arrival unload lightens while the load costs
  speed, and a supply drop must regain a point for more than it loses; the
  quiver trims shed what regains the next point; a spare from the Home only
  while it costs no point. `town_departure_free_weight` no longer applies.

The settings and the kit's unloaded speed travel in a plan record's `carry`
row, and its try-on rows carry the speed and limit changes, so a replay prices
as the visit did. Shipped at 1 in `harness/pborg.yaml` as a fix (RULES 28); the
curve's values are the owner's placeholders. A hypothesis: no zoo comparison
yet.

| Parameter | Default | Shipped | Unit | Range | Read at |
|---|---|---|---|---|---|
| `town_carry_speed_cost` | 0 | 1 | flag | 0–1 | `borg_town_carry.rs:409` |
| `town_carry_speed_percent` | 10 | 10 | percent of the trip weight | 0–10000 | `borg_town_carry.rs:110` |
| `town_carry_speed_growth` | 200 | 200 | percent | 100–10000 | `borg_town_carry.rs:102` |
| `town_carry_speed_pivot` | 110 | 110 | speed | 0–199 | `borg_town_carry.rs:103` |

[Handover](handover/2026-11-30-1577-speed-carry-cost.md)

## The slowed dungeon drop prices weight as the town did (#1663)

With `town_shop_overloaded = 2` and `town_carry_speed_cost`, `borg_drop_slow`
dropped supply copies one a turn, down to the staple targets, while the load
cost any speed: in the dungeon `supply_surplus` did not price the load, so the
first speed point was worth any amount of stock past the targets, while the
town priced it at `town_carry_speed_percent` of the trip weight and bought
into it. A Half-Elf Priest (oil curve 150%, staple 8) bought 16 flasks and
dropped 8 on DL1; across 90,000 turns it bought 190 flasks and dropped 108,
and 27 Cure Light Wounds.

With `junk_slow_shed_percent` above 0 the dungeon drop uses the town's rule:
the fewest copies of the chosen stack that reach a lower speed band go,
together, only when the speed they regain (at the last departure's carry cost,
`borg_town_carry::trip_kit`, #1664) times the percent is worth more than they
lose on the supply curves, all the copies together (`removal_loss_of`: each
copy removed is worth more than the last, so not one copy's loss times their
number; oil leaves its throwing bottles before its lantern fuel), whatever
`junk_drop_by_value`; a cut that would spend an exploration reserve, a restock
potion or send the Borg back to town is ruled out while the cuts are
compared, so a smaller allowed one still goes. At 100 a count the town's solve chose is not shed
straight away (unit test `what_the_town_buys_the_dungeon_keeps`); below 100 a
modest slowdown is kept and a heavy overload is still relieved
(`the_shed_percent_moves_shedding_one_way`). Shipped at 100 as a fix
(RULES 28), not measured; #1665 ships the pair, #1666 measures it.

| Parameter | Default | Shipped | Unit | Range | Read at |
|---|---|---|---|---|---|
| `junk_slow_shed_percent` | 0 | 100 | percent | 0–1000 | `borg_junk.rs:1155` |

## The arrival unload does not shed what the visit buys back (#1668)

With `town_shop_overloaded = 2` and the carry cost, the arrival unload sheds
first (the planner's own first disposal, `town_arrival_planned_disposals`, then
supply surplus), priced against the load the Borg arrives with; the purchase
solve after it prices the lighter pack. The speed cost is a step per band, so a
copy the arrival shed to regain a point can cost nothing on the lighter pack,
and gold is worth nothing to the planner (`borg_town_w_gold` 0): a Half-Elf
Priest handed a Novice's Handbook to the bookseller for no gold and bought one
for 25 gold 11 game turns later (borg-cemetery#196).

- `town_arrival_no_buyback`: a kind the arrival unload sells, drops or stores is
  not bought or taken from the Home again on the same visit (`buy_rejected`, as
  the quiver trim's kinds). A visit that needs it again buys it on the next.
- `junk_town_exact_loss`: the arrival's supply drop prices a batch as the slowed
  dungeon drop does (#1663): the exact loss of the copies together, whatever
  `junk_drop_by_value`, with oil's throwing bottles leaving before its lantern
  fuel over every carried oil stack, for the loss, the stack order and the
  exploration reserve.

Shipped at 1 as fixes (RULES 28), not measured; no save before the recorded
round trip exists, so it was not replayed.

| Parameter | Default | Shipped | Unit | Range | Read at |
|---|---|---|---|---|---|
| `town_arrival_no_buyback` | 0 | 1 | flag | 0–1 | `borg_town_live.rs:1123` |
| `junk_town_exact_loss` | 0 | 1 | flag | 0–1 | `borg_junk.rs:1225` |

## The visit does not buy back what it disposed of (#1673)

`town_arrival_no_buyback` (#1668) covers the arrival unload only. The ordinary
planner re-solves after each transaction on the pack the last one left, so a
copy it sold, dropped or stored to make the load lighter can cost no speed on
the lighter pack (a speed band is a step), and gold is worth nothing to it
(`borg_town_w_gold` 0): a Half-Elf Priest handed a Cure Light Wounds potion to
the Alchemist for no gold and bought one for 20 gold 16 game turns later
(borg-cemetery#196).

- `town_visit_no_buyback`: every sale, drop or Home deposit the planner queues
  (`set_action`) is remembered once the inventory carries fewer identical
  copies (`settle_disposal`), for the visit; `buy_rejected` then refuses an
  identical copy (`same_copy`: `borg_town_loadout::same_item` with the charges
  and the fuel), from the shops and the Home. A better or recharged item of
  the same kind is not a copy, so an upgrade or a fresh torch is still bought.

- `town_partial_no_slot_cost`: the cause. The dispositions charged a whole
  pack slot (`burden`) to the copies past a stack's floor
  (`town_store_keep_min`, the reserves, the book and gate floors), though the
  copies kept still fill it (`freed.pack_slots` counts none for them): the
  fourth Cure Light Wounds potion of four, worth 316 against 2500, was
  "worthless" and given away. With the switch such copies are charged no
  slot, as a Home take that joins a carried stack opens none; they go only
  for what they really cost (weight, through the carry cost) or when they
  are worth nothing. The setting travels in bit 3 of a plan record's
  `storing` row.

Shipped at 1 as fixes (RULES 28), not measured. With the slot fix the guard
did not change a key on the replay below; it stays for a speed cut that the
purchases refill. On the replay of the #1663 save the guard alone removed every same-visit buy-back (3 to turn 622,580, 7 to 800,000);
the gold at the end of a stretch moved both ways (lower to 622,580, higher to
800,000), with the trajectories, after the first refused buy-back.

| Parameter | Default | Shipped | Unit | Range | Read at |
|---|---|---|---|---|---|
| `town_visit_no_buyback` | 0 | 1 | flag | 0–1 | `borg_town_live.rs:1150` |
| `town_partial_no_slot_cost` | 0 | 1 | flag | 0–1 | `borg_town_utility.rs:381` |

## Covered reserves are not held for town in the dungeon (#1597)

`keep_in_dungeon` (#1241) holds for town, in the dungeon cleanups
(`borg_drop_junk`, `borg_drop_hole`), the first pack stack of each reserve kind
that has no copy at the Home. It compares kinds only, so a stack that another
stack already covers was held too: in #1593's case it held fourteen stacks, and
the full-pack cleanup's first pass had only the Cure Light Wounds potions left
to score (#1596's handover).

The owner's rule (2026-11-30: "apply the same logic of removing duplicates and
leave staples") applies #1556's overlap test to that hold.
`borg_town_home::released_reserves` takes the held stacks, least valuable first
(`Model::loss_of`). It releases one when every capability it supplies is
supplied by another occupied pack stack that can act now and is not itself
released (`Model::covers`: a consumable or a ready staff or wand covers
anything, a ready rod only a rod). So one cover always stays.

A released stack is not dropped by force: the cleanup weighs it like any other
stack. Never released:
- artifacts;
- unknown or uninspected stacks;
- books;
- exploration reserves;
- protected trip supplies;
- a stack supplying a short fundamental row.

Shipped on as the owner's rule (RULES 28), not measured (RULES 14).

| Parameter | Default | Shipped | Unit | Range | Read at |
|---|---|---|---|---|---|
| `junk_release_covered_reserves` | 0 | 1 | flag | 0–1 | `borg_junk.rs:90` |

[Handover](handover/2026-11-30-1593-restock-cleanup-loop.md)

## Pickups no longer push paid supplies out (#1667)

With the carry cost and the priced dungeon shed (#1663), the town fills the
pack up to a speed band edge: a step costs nothing until it is crossed, so the
best basket stops just short of it. The Priest of #1663 left town at 107.9 lb
with the edge at 108.0. Every pickup then crossed the band, and the slowed drop,
which offers supplies and not loot, shed paid oil for a fifth torch or a fourth
Novice's Handbook. In the replay of the borg-cemetery#196 save, 7 of 10 slowed
drops came within 60 game turns of a pickup.

- `town_carry_loot_room`: the town prices the load (`borg_town_carry::priced_weight`:
  the purchase solve's kit, the arrival unload, the trims and the Home) this
  percent of a speed band (a tenth of the weight limit) heavier, leaving that
  room below the next band. The dungeon prices without it.
- `junk_slow_shed_slack` (owner: leave town with 100 lb, shed from 140 lb):
  the load on leaving town is recorded (`borg_town_live::trip_weight`); while
  the dungeon load stays within this percent past it, no supply copy is shed
  (`surplus_drop`) and pickups are not priced; past it the slowed drop prices
  its cuts on the real load as before.
- `flow_take_carry_cost`: past the slack, the object flows (`take_select`
  and the stair-scum selector) do not go to more copies of a held potion,
  scroll or food when the speed point they cost, at the departure's price times
  `junk_slow_shed_percent`, is worth more than they add on the supply curves.
  Equipment, lights, flasks, ammunition, books and kinds no curve values are
  taken as before (review of `0995aba4`); the floor count is the one last
  seen in view.

Replay of the borg-cemetery#196 save (turns 532,580 to 622,580): slowed drops
10 (all off) → 0 (shipped), oil bought 70 → 57, Cure Light Wounds never
below 4. Shipped as fixes (RULES 28), hypotheses until #1666 measures them.

| Parameter | Default | Shipped | Unit | Range | Read at |
|---|---|---|---|---|---|
| `town_carry_loot_room` | 0 | 50 | percent of a speed band | 0–1000 | `borg_town_carry.rs:325` |
| `junk_slow_shed_slack` | 0 | 40 | percent of the departure load | 0–1000 | `borg_junk.rs:1123` |
| `flow_take_carry_cost` | 0 | 1 | flag | 0–1 | `borg_flow.rs:2769` |

[Handover #1667](handover/2026-12-01-1667-loot-room.md)

## A cleanup never starts a trip to town (#1603)

#1593's loop had a general shape. A dungeon cleanup removed something that a
return-to-town rule counts. The Borg went back, bought it again, and the
cleanup removed it again. #1602 closed it for healing potions. The other
supply checks are open to the same mismatch:
- light and fuel;
- food;
- Phase Door;
- the per-depth cure counts;
- Heal and *Healing*;
- the kit restock.

In each case the cleanup's own guards (the exploration reserve) measure the
supply differently from the check, or not at all.

The owner's rule (2026-11-30: "do a general guard"): every cleanup that prices
a stack by simulating its removal now also asks the supply checks, with the
removal in place, through `borg_prepared::supply_return`. That is
`borg_must_return_to_town`'s own active rule (`restock`: the static checks, or
the dynamic formulas when those are on, and the kit's), without its
time-on-level wait. The cleanups are `borg_drop_junk`, `borg_drop_hole` and
`borg_drop_slow`. Two picks that simulated nothing get a simulation of their
own: `borg_drop_hole`'s make-way pick and its full-pack spare (an inferior
spare or a partly used torch). When only some copies of a staff or wand
leave, they take their share of the charges, as the engine splits them
(`obj-util.c:960-979`), before the check. A stack whose removal would send the Borg home, when nothing sends
it home now, is skipped. One check covers every return reason, including ones
added later. When a check already fails, the cleanups are unchanged. The
healing restock's own minimum stays guarded by `junk_keep_restock_potions`.

Shipped on as the owner's rule (RULES 28), not measured (RULES 14).

| Parameter | Default | Shipped | Unit | Range | Read at |
|---|---|---|---|---|---|
| `junk_keep_return_supplies` | 0 | 1 | flag | 0–1 | `borg_junk.rs:96` |

[Handover](handover/2026-11-30-1603-cleanup-return-guard.md)

## Phase Door: valued, not required (#1606)

Owner, 2026-11-30: "Let us make phase door NOT REQUIRED. Valuable, but not
required. 0 as required, but with a somewhat better tail." Shipped values only;
no code changes. A hypothesis, not measured (RULES 14).

| Setting | Was | Now | Effect |
|---|---|---|---|
| `town_phase_reserve` | 3 | 0 | no Phase Door is a town requirement (#761's reserve off) |
| `restock_dl6_min_phase_door` | 1 | 0 | no return to town for want of one from DL6 |
| `town_staple_phase` | 6 (Warrior, Paladin, Rogue, Blackguard 8; Ranger 11) | 8 (10; 13) | two more full-value copies on the curve before the 80 percent decay |

Phase Door was already outside #1556's fundamental supplies, and the depth
gate asked for none until this change. `town_phase_max` (15, Ranger 20) still ends the curve.

[Handover](handover/2026-11-30-1606-phase-door-not-required.md)

## Granite digging loops: a stale target and an endless vault dig (#1587)

Two recorded games spent thousands of turns digging granite.

**Case A, a stair flight into a stale monster grid.** The level 19 Elf Ranger
`Borg261130030010` (Track P build `dbd3e9eb`) fled toward the down stairs on
DL7 and remembered a kobold at the grid its route crossed. The engine held
granite there. `borg_flow_stair_more` stepped with `+9` (alter) 577 times,
from game turn 1,163,452 to 1,169,870, and the engine answered "You chip away
futilely with your swap digger at the granite wall." each time. The handler
for that message forgot the monster record only when the goal was `GOAL_KILL`,
and the flight's goal was a stair flow.

The message proves the record stale whatever the goal. The engine attacks a
monster in the grid before it digs (`cmd-cave.c`, `do_cmd_alter_aux`), so a
zero chance of digging means no monster is there. With
`futile_dig_forgets_target` the handler forgets the record at the grid the
Borg acted on (`goal.g`, set by `borg_play_step`) whatever the goal, and ends
the goal so the flow is replanned. The message is trusted only while the Borg is not confused: a confused
alter goes in a random direction 75% of the time (`player-util.c:1353-1376`),
so it may be about a grid the Borg did not aim at. A legitimate melee target never gets the
message, and a nonzero chance prints "You tunnel into ..." instead, which the
handler does not touch.

**Case B, an endless vault excavation.** The level 26 High-Elf Paladin
`Borg261130121455` (Track P build `52182c2c`) finished one tunnel and then
spent 3,467 digs on the next granite wall at DL18: 35 eastward `T6` commands
from game turn 3,802,276 to 3,831,176, each repeated by the engine up to 99
turns (`cmd-core.c:84`). The log was "You tunnel into the granite wall with
your swap digger", so the chance was nonzero (granite is `skill - 40` per
1600 turns, `player-calcs.c:1651-1665`), only small. No stale target was
involved.

With `vault_dig_max_commands`, ordinary vault excavation (`GOAL_VAULT`) counts
its `T` commands per wall grid and per level (`FlowMiscState::vault_digs`).
At the budget, `borg_play_step` ends the goal, and `borg_flow_vault` no longer
lists that grid, so the flow takes another wall or ends. Stone to Mud, when
the Borg has it, is tried before the dig and is never counted. A command while
confused is not counted either (the engine digs a random neighbour). The budget
does not touch digging for other goals. It is a backstop, not the whole fix: the
inherited handler for "You tunnel into the granite wall." (and the quartz and
magma ones) never matches, because the engine's message ends with a "with your
hands", "with your weapon" or "with your swap digger" clause
(`cmd-cave.c:629-630`); the recorded log is exactly that form. Repairing the
handler would also clear the goal after the first command of any digging goal,
which is a wider change left to the owner (see the handover).

Shipped at 10 commands, about 1,000 digs: 90% for a granite chance of 4 in
1600 per turn, 26% for a chance of 1. **Hypothesis**: no measurement chose
10. It is a bound against a recorded 35-command loop, not a tuning; the zoo
can compare other values.

The native cases in `engine/tests/test_stair_handoff.py` (`GraniteDigLoopTest`):
- `stale-kobold-granite-on` and `-off`: a stair flight whose first step is
  `+4` at a remembered kobold in granite, with the engine's own alter and
  message. On: the record is forgotten and the next thinks do not attack it
  again. Off: the record stays.
- `vault-dig-budget-on` and `-off`: one diggable granite wall beside a perma
  wall. On: ten `T6` commands, then the vault flow ends, and a new level digs
  again. Off: 60 of 60 thinks dig.

Both ship on in `harness/pborg.yaml`, fixes of loops rather than tunings.

| Parameter | Default | Shipped | Unit | Range | Read at |
|---|---|---|---|---|---|
| `futile_dig_forgets_target` | 0 | 1 | flag | 0–1 | `borg_messages.rs:950` |
| `vault_dig_max_commands` | 0 | 10 | count | 0–1000 | `borg_flow_misc.rs:129` |

[Handover](handover/2026-11-30-1587-granite-dig-loops.md)

## Findings of Astra's audits: haste in danger, a healing return with no route, the quiver and make-way drops (#1623, #1625, #1626)

Three source-traced findings of the audits (#1609, #1613, #1603), each a
parameter that ships on (RULES 28; **not measured**, none of them reproduced in
a recorded game). The earlier play stays at 0.

**#1623, an active haste counted twice.** `BI_SPEED` already carries the
timed haste (`borg_trait.rs`: +10 for FAST or SPRINT at either
`trait_speed_timed`, +10 for TERROR when it is on), and `borg_danger` added
10 more whenever `temp.fast` was set, which the timer sets (and, with
`trait_timed_sync`, keeps). At base 110 a hasted Borg was priced 130, where the
engine's speed is 120 (`player-calcs.c:2176-2181`): one Borg action gave the
monsters four game turns, not five, so a reply of 8 tenths of an attack
rounded up to one attack instead of 11 tenths rounding up to two, and a potion
could pass the survival gate on one attack fewer. With
`danger_haste_counted_once` the +10 stays only when `BI_SPEED` does not carry
the haste: a simulated new haste (`borg_fight_defend.rs` sets `temp.fast` for
one probe, with no timer) and a durable try-on (`borg_town_carry::durable`
leaves the timer out of `BI_SPEED`). TERROR alone under C's +5
(`trait_speed_timed` 0) is left as it was (the residual in
`trait_speed_timed`). The audit's other direction, reading
`engine::player_combat_speed()` for the actual fight, would also price speed
from equipment the trait already counts; it is not taken. Unit test
`an_active_haste_is_priced_once` (energy 20 against 30, windows 5 against 4).

**#1625, a healing return with no route.** `borg_leave_level` returned
`follow_return`'s result before any ordinary exit choice. With no reachable
up stair and no Recall that result is false in every caller, so the bored and
exhausted-exploration callers never reached the ordinary choice (rise by other
stairs, recall, explore for up stairs, or a dive held while rising), and the
next think searched again. With `restock_return_route_fallback` a false
`follow_return` (not while a Recall is read) falls through to the ordinary
choice, which carries the healing need itself (review of #1645): it climbs
(no power dive overrides that: the two that come later, for a dead Morgoth
and for a Borg ready for DL99, are skipped for it), and when no up stair can
be reached it explores for up stairs and dives (held while rising, #483, and
past `caution_rising_explore_ticks` not held), as for any other need to go
up. It
raises no town flag (`goal.rising`) for it, so the flag cannot outlive a
restored reserve (`rising_to_town` already counts the return), and it reads
no Recall: `follow_return` has, with the flight-survival gate (#758), and the
ordinary arms would skip it. `borg_must_return_to_town` leaves the healing
reason out while the choice stands in for the return. The ordinary choice's
other rising reasons are untouched. Suspected mechanism of #935 (a Ranger
"Going to town" 226 times); not reproduced. The audit's second suggestion, to
retry the route only when the map, the healing or the Recall changes, is not
done: the search stays one per think, as the ordinary choice's own does.
Native fixture: `HealingRestockTest.test_failed_return_route_leaves_the_exit_to_the_ordinary_choice`
(on and off, a wall blocks the only staircase).

**#1626, a drop that can be picked up again.** `borg_dump_quiver` and the
make-way drop of `borg_drop_hole` (#1556) drop where the Borg stands on plain
floor, a trap, a glyph or a pile included; the drop is ignored where it lands,
so a scattered stack (`obj-pile.c:drop_find_grid` skips a trap grid, its own
start too) is not ignored and `pickup_always` takes it back on the next
crossing. With `junk_clear_floor_quiver_makeway` both step to clear floor
first (`step_to_drop_floor`, as #1397 and #1549 did for the other drops). A
step is an action taken; with no clear grid the drop waits. Native fixture:
`CursedSparesTest.test_quiver_dump_steps_off_a_glyph_first` (on and off, clear
floor and a glyph). The make-way branch shares the helper
(`clear_floor_before_drop`) but has no native case of its own: its candidate
needs a full pack, a Rod and a Staff of Curing, and a missing fundamental.

| Parameter | Default | Shipped | Unit | Range | Read at |
|---|---|---|---|---|---|
| `danger_haste_counted_once` | 0 | 1 | flag | 0–1 | `borg_danger.rs:2108` |
| `restock_return_route_fallback` | 0 | 1 | flag | 0–1 | `borg_healing_restock.rs:313` |
| `junk_clear_floor_quiver_makeway` | 0 | 1 | flag | 0–1 | `borg_junk.rs:727` |

[Handover #1623](handover/2026-11-30-1623-haste-counted-once.md) ·
[#1625](handover/2026-11-30-1625-healing-return-no-route.md) ·
[#1626](handover/2026-11-30-1626-quiver-makeway-clear-floor.md)

## One digger is the whole requirement (#1655)

borg-rs's town planner (borg-rs#87) gave the digging row (`DIG`) the trip's
support demand, as a consumable: one unit per `borg_town_support_turns` of the
trip, about seven for a CL37 Mage. A Shovel is a tool. The plan bought seven
Shovels (the highest line of the plan), `digger_keep_best` (#1464) dropped all
seven as surplus, and the planner bought them again: 304 purchases, 140,448
gold, in borg-zoo#887's replay. The Mage already carried a better digger as
its weapon swap (`swap_digger_tunnel`), which the town kit leaves out
(`borg_town_shadow::kit_of`, #1315), so the planner counted no digger at
all. With `town_digger_one` the row is a requirement of one digger, worth
what the first one was worth on the earlier curve (`digger_row_weight`), and
nothing past it, and the swap's digging counts as carried (no supply row, so
no disposition sells or stores the swap): the planner and the spare policy
keep the same one. Both are needed: the requirement alone still bought one
Shovel a cycle (334 in the replay), the swap count alone would still want
six more. Replay of the scenario to turn 10,845,143: 304 purchases off,
none on. Limitation (review of #1659, P3-1): any digger meets the row,
whatever its digging skill, so a weak carried digger now keeps the planner
from buying a better one, which the trip-scaled demand allowed (#1662). A fix
of a loop, shipped on (RULES 28), not measured. Unit test:
`borg_town_capability::tests::one_digger_keeps_its_first_value_and_values_no_more`.

| Parameter | Default | Shipped | Unit | Range | Read at |
|---|---|---|---|---|---|
| `town_digger_one` | 0 | 1 | flag | 0–1 | `borg_town_capability.rs:2400` |

[Handover #1655](handover/2026-11-30-1655-one-digger.md)

## Carry speed retune: the slack in speed points, a steeper town price (owner, 2026-12-01)

The Gnome Mage of #1677 died at Slow (-3), carrying 129 lb under a 150 lb
limit. Two settings let it get there:

- **Dungeon (#1667):** `junk_slow_shed_slack` 40 let the load grow 40% past
  the departure load before any shed. From a departure at about 86 lb, that
  alone reaches -3.
- **Town (#1577):** `town_carry_speed_percent` 10 with growth 200 priced the
  first lost point at 20% of the trip weight, the second at 40% and the third
  at 80%. A stack of 21 Identify Rune scrolls or a second Staff of Detect
  Evil outbid that.

The owner's choices:

- **The dungeon's slack in speed points:** `junk_slow_shed_slack_points` 1.
  The load may cost at most one speed point more than the load the Borg left
  town with (`borg_town_carry::tolerated_points`). -1 keeps the percent rule.
- **A steeper town curve:** `town_carry_speed_percent` 30 and
  `town_carry_speed_growth` 300. The points cost 90%, 270% and 810% of the
  trip weight.

All three are hypotheses until borg-zoo measures them.

| Parameter | Default | Shipped | Unit | Range | Read at |
|---|---|---|---|---|---|
| `junk_slow_shed_slack_points` | -1 | 1 | speed points | -1–10 | `borg_junk.rs:1130` |
| `town_carry_speed_percent` | 10 | 30 | percent of the trip weight | 0–10000 | `borg_town_carry.rs:110` |
| `town_carry_speed_growth` | 200 | 300 | percent | 100–10000 | `borg_town_carry.rs:102` |

## Unvalued copies are shed first (#1681)

With `town_shop_overloaded = 2` and the carry cost, the town planner leaves the
carried potions, scrolls and food to the arrival unload
(`borg_town_shadow::protects_arrival_supply`), and the arrival unload and the
slowed dungeon drop shed a stack only when its own cut reaches a lower speed
band for more than it loses (`Kit::shed_cut`). A stack the curves value at
nothing but that weighs less than a band never went, and a kind with no staple
row (`Model::discard_copies`' last arm) was never a candidate. The Gnome Mage of
#1677 carried 21 Identify Rune and 18 Remove Hunger scrolls, about 20 lb, at
Slow (-3) against a food floor of about four scrolls, and the dungeon's slowed
drop dropped Cure Light Wounds instead. (The Potions of Speed #1680's replays
saw go were not carry sheds: the planner had stored them at the Home and gave
them away from there at normal speed, #1683.)

- `junk_shed_unvalued`: while the load costs speed, the arrival unload (with
  `junk_town_exact_loss`) and the slowed dungeon drop (with
  `junk_slow_shed_percent`) first shed, together, the copies of a stack whose
  leaving costs nothing on the supply curves (`Model::unvalued_copies`), before
  any priced cut and whether or not they reach a band alone. A potion, scroll or
  food that serves only requirements (a negative demand, or a gate row) is also
  a candidate, keeping one copy; a kind on a curve, such as a Potion of Speed
  even where its curve weighs nothing, is not. The targets, the exploration
  reserve and, in the dungeon, the restock potions, the return check and the
  danger check still hold. On arrival in town this shed comes before the
  planner's own priced disposals (`town_arrival_planned_disposals`,
  `borg_junk::unvalued_drop`; review of #1684), which may not touch an
  `Overflow` stack and could otherwise sell cures first.

Replays at `31b703a6` (the Mage rows are unchanged at `44afb883` at #1680's
price; at the shipped price the arrival order changes the later visits: the
Home's Speed potion is no longer given away). Replays of 90,000 game turns from the #1677 living save (turn 2,706,814) and of
the borg-cemetery#196 Priest save (turn 532,580), `keep-load-rng`; the share of
dungeon time at each load penalty, read from the Borg's weight and limit each
think:

| Replay | Off | On |
|---|---|---|
| Mage, 10 / 200 (shipped before #1682) | -3 80%, -2 20%; departures -3, -3, -3 | -3 1%, -2 69%, -1 30%; departures -2, -2, -2 |
| Mage, #1680's price (30 / 300, shipped since #1682) | -3 15%, -2 47%, -1 38% | -3 1%, -2 4%, -1 95% |
| Priest, 30 / 300 (shipped since #1682) | -1 3% | at `31b703a6`: identical keys (no unvalued copies carried, and the early arrival shed did not exist yet). From `44afb883` the arrival sheds before the planner: 2 of 3 Neutralize Poison and 4 dried fruits, and 1 Cure Light Wounds sale instead of 3 |
| Priest, 10 / 200 | -1 26% | at `31b703a6`: -1 24%; in town drops 2 of 3 Neutralize Poison (a one-copy requirement at weight 0), 2 rations and 2 apples (food still over its floor). From `44afb883` the same kinds go on arrival, earlier |

Unit tests `copies_past_a_requirement_cost_nothing` and
`only_requirements_make_a_kind_unvalued` (`borg_town_capability`). Shipped at 1
as a fix (RULES 28), not measured.

| Parameter | Default | Shipped | Unit | Range | Read at |
|---|---|---|---|---|---|
| `junk_shed_unvalued` | 0 | 1 | flag | 0–1 | `borg_junk.rs:1096` |

## Several stacks reach a band together, and spare books are candidates (#1681)

After `junk_shed_unvalued` (#1684), the arrival unload and the slowed dungeon
drop still took a stack's cut only when it reached a lower speed band by itself
(`Kit::shed_cut`), and no spellbook was a candidate. A spare [First Spells] is
worth a requirement tail (4,166 against 100,000 for the copy the Borg reads on
the #1677 Mage) and weighs 3 lb against a 15 lb band, so below ground it was
never shed, however slow the load. The town planner prices such copies in its
speed group (`borg_town_utility::speed_group`); the other passes did not.

- `junk_shed_group`: when no stack's cut pays alone, `Kit::group_cut` takes,
  for each lower band, the copies with the least loss per pound until their
  weight reaches it, and sheds the group when the speed it regains (at the
  departure's price in the dungeon, times `junk_slow_shed_percent`) exceeds
  its loss together (`Model::removal_loss_of`). The exploration reserve is kept
  by the group as a whole. Owner: Word of Recall, the teleport and level
  escapes and the healing potions are never in a group (`Model::group_keeps`);
  Phase Door may be. Oil is left out, because its single cut takes the throwing
  bottles first. The cheapest stack goes first; the next think prices what is
  left of the band, in the dungeon with the restock, return and danger checks.
- `junk_spare_books`: a spellbook's copies past its requirement row's target
  are candidates (`Model::discard_copies`), priced like any other copy.

A first try without the owner's restriction dropped Phase Door, Word of Recall
and six Cure Critical Wounds on the Mage. With it, and without the books, no
group paid on either save. Replays of 90,000 game turns, `keep-load-rng`, on
top of #1684, both switches on against off, as shares of dungeon time at each
load penalty:

| Replay | Off | On |
|---|---|---|
| #1677 Mage, 10 / 200 (shipped before #1682) | -3 4%, -2 68%, -1 28% | -3 1%, -2 65%, -1 34%; drops 6 of 15 Phase Door and 2 of 3 [First Spells] together on DL12 |
| Mage, 30 / 300 (shipped since #1682) | -2 4%, -1 95% | -2 5%, -1 35%, unslowed 60% |
| borg-cemetery#196 Priest, either price | | identical keys |

No replay died. Unit tests: `light_stacks_reach_a_band_together`
(`borg_town_carry`) and `group_cuts_keep_escapes_recall_and_cures`
(`borg_town_capability`). Shipped at 1 as fixes (RULES 28), not measured.

| Parameter | Default | Shipped | Unit | Range | Read at |
|---|---|---|---|---|---|
| `junk_shed_group` | 0 | 1 | flag | 0–1 | `borg_junk.rs:998` |
| `junk_spare_books` | 0 | 1 | flag | 0–1 | `borg_junk.rs:992` |

## A detection device counts as one device, not charges (#1688)

The device-detection row (`DEV_DETECT`, #895) asked for `town_device_detect`
charges (shipped 5). The #1677 Gnome Mage carried two Staves of Detect Evil, 3
charges each: one alone fell short of 5, so the second held part of the
requirement. `Model::discard_copies` had no arm for a device either, so neither
the arrival unload nor the slowed dungeon drop ever saw it, and the town
planner kept both staves (10 lb) at Slow (-3).

Owner (2026-12-01, option 1): count devices, not charges.

- `town_device_detect_devices`: the row asks for one charged device, and each
  copy with a charge is one device on it, whatever its charges. The charges stay
  on the shared detection curves (`MONSTERS`, `MAP`), and a staff below its
  average charges is still a recharge target, so the town refills them by
  Recharging or buys a charged one.
- A copy of a detection device past the first of its kind is a candidate in
  `Model::discard_copies` (keeping one), priced like any other spare: its loss is
  its charges' worth on the shared curves and, on the row itself, the
  requirement tail past its one device (`town_requirement_tail_percent`). The
  arm reads the whole stack, so a pooled stack whose one copy holds no charge
  is a candidate too: a copy leaving it takes no charge (GLM review of #1692).

The attack, escape and control device rows (`town_device_attack`, `_escape`,
`_control`) have the same shape (charges as the target, each copy supplying its
charges, no `discard_copies` arm) and are unchanged. The owner decided only the
detection row.

Review of #1692 (P2): a device row takes what the engine's split gives a part
of a stack (obj-util.c:distribute_charges), not `n` times one copy. One of two
staves sharing one charge is empty and fills no requirement; a rod counts only
when ready now, a moved part taking the charging rods first. A `DEVICE_STACK`
marker (weight 0, recorded with the model) carries the stack's copies, usable
charges or ready rods, and the rows that count devices; `Model::units`, the held
totals and `discard_copies`' target check apply it. The forecast stays on the
shared curves.

Replays (canonical case: borg-cemetery
[`studies/device-count-1688-1694`](https://github.com/diegoami/borg-cemetery/tree/8b421c104fc2d12c94c6e2eaa0796283e64fe812/studies/device-count-1688-1694), build `3e39f045`): at the shipped
settings the #1677 Mage and the borg-cemetery#196 Priest play identical keys;
with the three #1681 switches off, the Mage's town sells one Staff of Detect
Evil at turn 2,716,650 and keeps the other.

No replay died. Unit tests `a_second_detection_device_is_a_spare` and
`a_device_requirement_takes_the_engine_split` (`borg_town_capability`). Shipped at 1 as a fix (RULES 28), not measured.

| Parameter | Default | Shipped | Unit | Range | Read at |
|---|---|---|---|---|---|
| `town_device_detect_devices` | 0 | 1 | flag | 0–1 | `borg_town_capability.rs:6277` |

## The attack, escape and control device rows count one device too (#1694)

After #1688 the owner asked for the other three device rows (#895) to count
devices as well. They asked for `town_device_attack` (10), `town_device_escape`
(5) and `town_device_control` (5) charges, each copy supplying its charges, and
`Model::discard_copies` had no arm for these devices.

- `town_device_rows_devices`: each of these rows asks for one charged device,
  and each copy with a charge is one device on it. The charges stay on the
  shared curves (`ATTACK`, `TELEPORT`, `CONTROL`, `OTHER`), and a recharge
  target still marks a device below its average charges.
- The `discard_copies` arm of #1688 now takes a device whose device rows all
  count devices (`device_spare`). It keeps the first copy of the kind; the
  copies past it are priced like any other spare (the shared curves and the
  row's requirement tail). It reads the whole stack, so a pooled stack whose one
  copy holds no charge is a candidate too (GLM review of #1695).
- The Staff of Teleportation stays out of group cuts (`Model::group_keeps`,
  `TELEPORT`) and keeps its purse floor (`town_device_escape_min_gold`).

The engine's split of #1692's review (`DEVICE_STACK`) covers these rows: a
Home stack of two Wands of Magic Missile sharing one charge fills no attack
requirement with one copy, and a cooling Rod of Fire Bolts none now.

Replays (canonical case: borg-cemetery
[`studies/device-count-1688-1694`](https://github.com/diegoami/borg-cemetery/tree/8b421c104fc2d12c94c6e2eaa0796283e64fe812/studies/device-count-1688-1694), build `4ecca494`): on the #1677
Mage at the shipped settings, the last visit sells the Wand of Magic Missile (7
charges) and keeps Lightning Bolts (6), where off it sold Lightning Bolts: one
attack wand meets the row, and the planner keeps the one worth more on the shared
attack curve. The Mage with the #1681 switches off and the borg-cemetery#196
Priest play identical keys.

No replay died. Unit tests `a_device_is_a_spare_only_on_rows_that_count_devices`
and `attack_and_control_devices_take_the_engine_split` (`borg_town_capability`). Shipped at 1 as a fix (RULES 28), not measured.

#1718 (post-merge review of #1692, P2): a stack's reserve floor on these rows
(`Model::row_keep`, read by the town dispositions) follows the same split. It
keeps the fewest copies whose leaving ones take no more than the row can spare,
where one copy's units times the stack kept none: two staves sharing one charge
keep one. Linear stacks keep the old formula. Tests
`a_device_reserve_floor_takes_the_engine_split` and
`a_pooled_device_stack_keeps_its_reserve_floor`, and the native fixture
`device-pooled` (the spare arm and the floor on the live model).

| Parameter | Default | Shipped | Unit | Range | Read at |
|---|---|---|---|---|---|
| `town_device_rows_devices` | 0 | 1 | flag | 0–1 | `borg_town_capability.rs:6283` |

## Flee a level announced as dangerous (#1701)

borg-core parsed the danger feeling the engine announces on arrival
(`display_feeling`, cmd-cave.c:1737-1764, on every new level below the town,
game-world.c:978-979) into `think_dungeon.feeling_danger` and never read it;
the 4.2 C Borg is the same (borg-update.c:1682). The Human Warrior 212818316
(zoo run 46690175195, `9f319641`; borg-cemetery D-0b646648) powerdived to DL5,
read "Omens of death haunt this place", explored, opened a Minor-demons pit
drawn at depth + 10 and died paralysed.

- `level_feeling_leave_max`: a danger feeling of 1 to this value makes the
  Borg flee the level from its first think there (`borg_level_feeling::think`,
  before the caution: `goal.fleeing`, the core's "next staircase, up or down",
  with the flight's own rules for Recall and the stair choice). 1 = "Omens of
  death", 2 = "murderous", 3 = "terribly dangerous" (owner, 2026-12-02: ship
  3). 0 ("still uncertain") is never a reason. Never on DL100 or when ready
  for Morgoth, as the excessive-danger flight.
- `level_feeling_leave_max_clevel`: at or above this character level the
  feeling is not a reason to flee. Shipped 51 (always flee), for the zoo to
  try lower caps.
- The feeling is believed only on the level that announced it
  (`feeling_danger_time`, stamped where `borg_update` parses it, before
  `new_level` stamps `time.level`), so a stale feeling cannot carry over.

Unit tests: `leaves_only_the_announced_dangerous_levels` and
`a_feeling_belongs_to_the_level_it_was_announced_on` (`borg_level_feeling`).
Shipped on as a fix (RULES 28), not measured (RULES 14). The earlier play is
`level_feeling_leave_max = 0` (harness/pborg-legacy-defaults.yaml).

| Parameter | Default | Shipped | Unit | Range | Read at |
|---|---|---|---|---|---|
| `level_feeling_leave_max` | 3 | 3 | feeling index | 0–9 | `borg_level_feeling.rs:71` |
| `level_feeling_leave_max_clevel` | 51 | 51 | character level | 1–51 | `borg_level_feeling.rs:73` |

## Blind: observed damage, the blind heal, the Rod of Curing and unseen blows (#1714, #1712, #1713)

The Human Rogue 1935149248 (zoo run 46873531621, `3916bf7f`; borg-cemetery
D-4f47e6c0, the report linked from diegoami/borg-cemetery#210) was blinded one
game turn after its Staff of Teleportation's last charge and stayed blind at 30
of its 31 last thinks. Its danger without fear read 0 (unseen monsters are not
in `st.kills`) and its danger with fear sat at the `danger_maximum` cap. It
drank 24 cure potions for the blindness, the cheapest first (13 Cure Light, 10
Cure Serious, 1 Cure Critical), healed its HP not once, and died with 9 Potions
of Cure Critical Wounds and a Rod of Curing it never zapped. It lost 8 to 75 HP
a world tick (`state.log`).

- **Observed damage** (`borg_blind::observe`, the first thing
  `borg_think_dungeon` does): the HP lost since the last think, against that
  think's HP plus what its heal restores. `expect_heal` is called by
  `borg_quaff_potion`, `borg_use_staff(_fail)` and `borg_zap_rod` and uses
  the engine's HEAL_HP, `max(missing * m / 100, base)` capped by the HP
  missing (effect-handler-attack.c:201-230), with the potion, staff and rod
  values from object.txt. A staff or rod heal is kept apart and dropped when
  the engine reports the use failed ("You failed to use the staff properly.",
  "You failed to zap the rod properly.", no charges, still charging;
  cmd-obj.c:66-93, 852), so a failed use adds no made-up damage (review of
  #1716, finding 1). Losses are kept for `blind_damage_window` game turns
  on the level. The observed damage is the largest of them (owner, 2026-12-02:
  the peak, not the mean). Heals by spell or activation are not counted, so
  after one the loss reads low.
- `blind_heal_rounds` (0 = off; shipped 3): `borg_heal`'s first check. Blind, with HP at
  most this many rounds of the observed damage `d` (owner, 2026-12-02: rounds
  left rather than a share of the maximum HP; 3 for the zoo arm), the Borg
  heals before it cures the blindness. When no carried heal outlasts the next
  round (`d >= HP + best heal`), it first tries an escape that works blind:
  the Staff of Teleportation, then the teleport activation. A spell needs
  sight (player-util.c:1096) and a scroll cannot be read
  (cmd-obj.c:748). Otherwise it uses the cheapest of Cure Light, the Cure
  Light staff, Cure Serious, Cure Critical, the Staff of Healing, the Rod of
  Healing, the Potion of Healing, *Healing* and Life whose heal covers `d`,
  else the largest. Each emergency heal keeps its reserve and counts toward
  the escape test only when that reserve allows it (review of #1716, finding
  3): the Potion of Healing behind `caution_blind_heal_loss`, *Healing* and
  Life behind the ez-heal reserve of "Fixing Confusion/Blind". Cure Critical
  is drunk without `item_use_ccw_min_stock`. All but the Rod of Healing also
  cure blindness (CURE:BLIND, object.txt). From then on, the rest of
  `borg_heal` reads `d` as its danger while blind, instead of the capped fear
  sum (review of #1716, finding 4): the confusion and blindness cures and the
  Healing Levels. The other caution and bravery decisions do not; it is a
  blind heal, not a whole blind mode.
- `caution_blind_rod_curing` (0 = never; shipped 1): the Rod of Curing in the blindness
  cure and in Confusion Levels 2 and 5. 1 = before every potion, outside
  `try_in_order`, because the shipped `item_use_consumables_first` would move
  the potions ahead of a device. The rod heals nothing, so at 1 it goes first
  only when the Borg outlasts the next round without a heal: the danger below
  the HP, and while blind the observed damage once some loss is observed
  (`rod_survives`, review of #1716, finding 2; with none yet the danger
  stands, re-review). With 1 it also comes first in `borg_recover`'s costly
  blindness and confusion cures, which otherwise keep it last (finding 5).
  2 = after every option. CURE:BLIND, CUT,
  POISONED, STUN, CONFUSED, time:100 (object.txt). A rod charges once a
  world tick (game-world.c:1080).
- `escape_phase_unseen_adjacent` (0 = off; shipped 1): an unseen monster's blow
  (`note_unseen` without `ranged`, recorded as `unseen_blow_turn` and
  `unseen_blow_at`) within `escape_phase_unseen_blow_turns` game turns, on the
  square the Borg still stands on, counts as an awake enemy on an adjacent
  square for the Phase rule. The fight's danger is then at least `d`. With no
  known adjacent foe, `escape_phase_lost_danger_percent` decides alone, since
  `fight_lost`'s foe list is empty. A projection's hit ("You are hit by ...")
  does not count.

Unit tests (`borg_blind`): `the_loss_counts_the_heal_the_borg_used`,
`the_window_and_the_level_bound_the_record`,
`a_second_think_in_the_same_turn_keeps_the_expected_heal`,
`heal_hp_is_the_engine_formula`,
`threatened_counts_rounds_of_the_observed_damage`,
`the_cheapest_heal_that_covers_the_damage_comes_first` and
`only_a_recent_blow_on_this_square_is_adjacent`; after the review of
#1716: `a_failed_device_heal_is_no_damage`,
`the_rod_goes_first_only_when_the_borg_survives_without_a_heal` and
`an_allowed_emergency_heal_prevents_the_escape`. The three switches shipped
at 0 in #1716; the owner turned them on (2026-12-03): rounds 3, the rod first,
the Phase change, with `smoke-borg-rs` re-recorded. Hypotheses, not measured
(RULES 14); borg-zoo#946 measures them, 0 retains the earlier play. The worlds
`harness/worlds/blinders-x4.txt` and `blinders-x8.txt` favour the 124
non-unique races that can blind.

| Parameter | Default | Shipped | Unit | Range | Read at |
|---|---|---|---|---|---|
| `blind_heal_rounds` | 3 | 3 | rounds | 0–10 | `borg_blind.rs:232` |
| `blind_damage_window` | 30 | 30 | game turns | 10–500 | `borg_blind.rs:96` |
| `caution_blind_rod_curing` | 1 | 1 | choice | 0–2 | `borg_caution.rs:308` |
| `escape_phase_unseen_adjacent` | 1 | 1 | flag | 0–1 | `borg_escape.rs:521` |
| `escape_phase_unseen_blow_turns` | 20 | 20 | game turns | 1–200 | `borg_escape.rs:525` |

## A staircase before a stuck Recall (#1725)

Owner, 2026-12-03, on the Rogue 997402916 of borg-zoo run 47013395228
(`4.2.6-reborn-rust-trackp-d6a9412c`): "every time he ends up in the WoR
decision, he first check if a stair is reachable and take it? A stair in
either way? If it goes down then the decision to go up immediately should
also kick." At game turn 11,471 the Rogue stood on the DL1 up staircase it
had arrived by. The bored stair walk had no step to queue (cost 0), the
think fell through the bravery boosts and the jumpstart to the twitch
fallback, which read the last Word of Recall; at the next think "Resting for
Recall" came before "Take stairs up". The Recall later dropped it on a DL1
dead end next to a floating eye, which killed it at 14,659.

- `recall_stairs_first`: before the Recall of the twitch fallback
  ("Recalling (twitchy)"), the bored "Recalling to town (no stairs)" and the
  breeder-level Recall (#722), with a Recall carried, none counting down and
  descent not forced (`recall_stairs_gate`), the Borg:
  1. takes an up staircase underfoot (`<`), or a down one as a #1705 stair
     bounce (`>`, with `stair_bounce_from` set, so the first think one level
     below goes back up), when stairs are connected (`gen-util.c:429-436`),
     it is not hungry, weak or low on food, and `more_refused` does not
     refuse the bounce (a held sale, light, Recall). Before the bounce it
     casts the leave-level spells, as #1174's underfoot dive does;
  2. otherwise, with light, walks to the nearest staircase on its map (an up
     staircase, or a down one under the bounce's conditions): read from the
     map, since the jumpstart wipes the stair lists. Owner, 2026-12-03:
     "within 30 steps, clean path only": the route has at most
     `recall_stairs_first_max_steps` steps, enters only known grids, none
     with a known monster on it or next to it, none with danger
     (`clean_stair_walk`). No fight-through, no flight danger rule. The walk
     is committed as an ordinary flow, so the next thinks' `borg_flow_old`
     continue it. After the review of #1731, while that flow is the
     committed one (`RecallWalk`), each step is checked clean again on the
     current map, and a monster on or beside the next step ends the walk
     (`recall_walk_step_clean`). On the staircase, the dungeon think takes
     it before caution (`recall_walk_arrived`): a down one as a bounce under
     the same conditions as 1., so a stale `stair_more` cannot take it
     without the return. The walk is the Borg's only while its goal
     (`GOAL_BORE`) is still active (re-review of #1731): a goal cancelled
     before arrival, by poison on the last step for example, drops it;
  3. otherwise reads Recall as before.
- The Recalls that are trips home or flights from danger (restock, rising
  from DL5+, the danger flight, poison, the leash, lightless or confused
  recovery, the town's Recall down) are unchanged.

Replays (`harness/run.sh` at the run's settings): at 0 the key stream is
byte for byte the zoo's, death at 14,659; at 1 the Rogue takes the up
staircase at 11,471 ("# Taking the up staircase underfoot instead of
Recall (#1725)"), keeps its Recall and lives to the 100,000-turn cap at
CL7. Unit tests (`borg_flow_stairs::recall_stairs_first_tests`) and the
engine fixture `RecallStairsFirstTest` (`recall-stairs-first`: up
underfoot, the bounce, a hungry Borg's 30-step walk continued by the next
think, 31 steps refused, a corridor beside a floating eye refused, the
detour around it in the open taken; after the review of #1731, a monster
coming beside or onto the next step ends the walk, and a walk to a down
staircase with a stale `stair_more` ends in the full dungeon think with `>`
as a bounce and the return `<`). Shipped on as a fix (RULES 28), not
measured (RULES 14); 0 is the earlier play
(`harness/pborg-legacy-defaults.yaml`).

| Parameter | Default | Shipped | Unit | Range | Read at |
|---|---|---|---|---|---|
| `recall_stairs_first` | 1 | 1 | flag | 0–1 | `borg_flow_stairs.rs:1101` |
| `recall_stairs_first_max_steps` | 30 | 30 | steps | 1–249 | `borg_flow_stairs.rs:1128` |

## Keep ammunition before a launcher is found; drop it first when space is needed (#1728)

Rogue 997402916 (borg-zoo run 47013395228, Track P `d6a9412c`) started with no
launcher. At turn 6,835 it picked up 19 Rounded Pebbles, and `borg_dump_quiver`
dropped them on the same think ("Bad ammo in quiver.") and inscribed them
`borg ignore`: the dump keeps only ammunition whose tval is `BI_AMMO_TVAL`, which
only a wielded launcher sets (`borg_trait`), so with none every piece of
ammunition was "bad". At 9,502 it wielded a Sling of Power (x2) (+8,+15) and never
had a shot for it (2 gold from 5,989 to its death).

- `junk_keep_unlaunched_ammo` (owner, 2026-12-03: keep the ammunition, "but then
  we would have to make sure that he does dump them first when he still has not
  found the weapon and he needs the space"): while no launcher is wielded, the
  quiver dump keeps up to this many shots, arrows and bolts. Uncursed and not
  known to be negatively enchanted (those go as before), whole stacks (the drop
  inscribes a whole stack, #1652), the ones that can be thrown first (`THROWING`,
  object.txt: every shot, "It can be shot with a sling or thrown"), then by
  quiver position. Every class can wield every launcher (class.txt sets only the
  starting kit), so no ammunition kind is excluded for a class. 40 = one quiver
  allocation (constants.txt `carry-cap:quiver-slot-size`, obj-gear.c
  `pack_slots_used`): 16 lb of pebbles, 8 of arrows.
- **First to go.** While no launcher is wielded, the kept stacks are dropped
  before anything else when space is needed, the last kept stack first
  (`borg_junk::unlaunched_ammo_drop`, through `drop_surplus`, inscribed
  `borg ignore surplus`, so `pickup_always` does not take it back, #1626):
  - a full pack in the dungeon: `borg_drop_hole`'s first drop after an empty
    lantern shell, a stack whose drop frees a pack slot (`quiver_frees_slot`);
  - weight: `surplus_drop`'s first drop once the load passes the slack
    (`junk_slow_shed_slack`), so the dungeon's slowed drop and the town's
    departure trim; in the town's arrival unload, before the unvalued copies and
    the planner's own disposals; and the legacy slowed drop's first;
  - a pack slot in town: `allocation_trim` gives the kept stack up first to any
    purchase the pack has no slot for (`LivePlan::slot_value` is computed while
    kept stacks exist, not only with `town_quiver_extra_slot_percent` below
    100).
  The town planner otherwise never sells, stores or drops a quivered stack (its
  kit is the pack's, `borg_town_shadow::kit_of`), so the dump was the only path
  that threw the pebbles away.
- The take flow (`borg_flow_take`) does not go to more ammunition while no
  launcher is wielded and the kept copies are at the cap.
- With a launcher the dump is the one before: its own ammunition under the
  quiver and missile limits (the kept pebbles become a sling's ordinary
  ammunition), any other dumped.
- `attack_throw_unlaunched_ammo` (owner, 2026-12-03: "add it to the possible
  attacks"): each kept quiver stack is a throw candidate of
  `borg_attack_aux_object`, beside the surplus weapons (#1200) and the junk
  potions (#1253), rated as they are: the engine's thrown damage
  (`ranged_damage`, player-attack.c:554-582, the THROWING multiplier for a
  shot, none for an arrow or a bolt), the throwing skill's hit chance and
  `native_throw_range`. A Rounded Pebble does about 3 a hit. The throw keys are
  `v`, `|` and the quiver digit (ui-object.c: the quiver menu's selections are
  its digits). The pebbles are not a ranged means for the caution
  (`ranged_means`): the stair walk and the Recall choices are unchanged.

Unit test: `unlaunched_ammunition_keeps_whole_stacks_throwable_first`
(`borg_junk`). Native fixtures:
`CursedSparesTest.test_unlaunched_ammo_is_kept_then_dropped_first` (40 and 0:
no launcher, a sling, a bow, and a full pack) and
`JunkConsumablesTest.test_unlaunched_pebbles_are_thrown` (a Warrior with no
launcher throws a pebble from the quiver at a mouse 5 grids away; with
`attack_throw_unlaunched_ammo` 0 it does not). Shipped on as a fix (RULES 28),
not measured (RULES 14). The earlier play is `junk_keep_unlaunched_ammo = 0`
and `attack_throw_unlaunched_ammo = 0` (harness/pborg-legacy-defaults.yaml).

| Parameter | Default | Shipped | Unit | Range | Read at |
|---|---|---|---|---|---|
| `junk_keep_unlaunched_ammo` | 0 | 40 | quivered ammunition | 0–400 | `borg_junk.rs:3146` |
| `attack_throw_unlaunched_ammo` | 0 | 1 | flag | 0–1 | `borg_fight_attack.rs:3488` |

## Breeders: leave, then flee, by the kills against the births (#1740)

Owner, 2026-12-03, on Gnome Paladin 1285833235 of borg-zoo run 47159371704
(breeders-x8, Track P `6bac5b6f`): "I think the error was creating another
decision tree"; "they should both compare kill rate with breeding rate, but
with different thresholds"; the leave "as fleeing, but half or one third
(configurable)"; "we should have a setting to turn C1 / C3 on". borg-zoo run
47214350835 (policy 3 against policy 2, borg-zoo#756) found that the
"kill first" half of `caution_breeder_stoppable` brings experience in
breeders-x8 (CL5 reached in 4 more and 14 fewer games without it, p = 0.031)
while the Paladin dies only with it: keep kill first, replace the lost-level
flight.

Before #1740, at policy 3 a level was lost to breeders by the class count
(`caution_breeder_hunt_max_count`) or by the stoppable test, and a lost level
ended the stand, so C's breeder flee, `borg_check_breeders`'s leave and flee
and the breeder scary guys fired (the scary flag starts caution's "Desperate
for Stairs (three)" walk, before the attack); Recall was held, then forced
after `caution_breeder_lost_recall_turns`.

- **`caution_breeder_rate_leave`** (flag, compiled and shipped 1 since 2026-12-04; 0 before). At 1, in
  `note_breeders_stoppable`, on judged thinks (the attack planner has a
  target):
  - **leave**: the births weighed at the leave threshold
    (`caution_breeder_stoppable_births_percent` x 100 /
    `caution_breeder_leave_fraction_percent`) reach the kills on
    `caution_breeder_stoppable_confirm` thinks in a row: `start_leaving`
    ("# Leaving (breeders: ...)"), owned by the rule
    (`breeder_rate_leaving`), not set over another leave, and withdrawn when
    no breeder is known ("# Not leaving: no breeder known any more"). The
    hunt is untouched: the near kill flow (20 grids) still takes breeders,
    then the leave block walks to the stairs;
  - **flee**: the births at `caution_breeder_stoppable_births_percent` reach
    the kills as long: the level is lost as before, and `start_fleeing`
    ("# Fleeing (breeders outpace the kills)"): the main think's flee block,
    after `borg_attack` and before the kill flows;
  - the count loses no level; no lost-level Recall hold or timer;
  - during the rate leave or the flight, a breeder on the stair path
    (`dangerous_path_blocker`, borg_flow_stairs.rs) is judged on its damage
    alone (`params::damage_only`): a giant white mouse at CL4 is 37 with the
    fear prices and 4 without.
- **`caution_breeder_leave_fraction_percent`** (50): 50 leaves at 400%
  against the flight's 200%, 33 at 606%, 100 with the flight. A hypothesis.
- **`caution_breeder_c_flee`** (flag, compiled and shipped 0 since 2026-12-04; 1 before): C1
  (`borg_check_breeders`'s "Ignoring breeders" leave and flee), C2 (caution's
  "Fleeing (breeder level)") and C3 (mice and worm masses as scary guys by
  count). 0 turns all three off whatever the stand says.

Shipped on 2026-12-04 (owner: "let us use them and switch off those that
become moot"): `caution_breeder_rate_leave` 1, `caution_breeder_c_flee` 0, and
`caution_flee_recall_breeders` 0 (#557, which the owner called redundant: with
`caution_flee_recall` 1 and `caution_flee_recall_gate_below_depth` 1, both
shipped, the breeder exception is never asked, so 0 changes no play). Moot
with these values, but left as they are because they have no off value of
their own: `caution_breeder_lost_recall_turns` (0 would mean Recall at once)
and `caution_breeder_flee_max_level`; the scary list's breeder entries read
`caution_breeder_c_flee`. The zoo pilot is borg-zoo#966.

Unit tests (`borg_caution::breeder_policy_tests`):
`the_leave_threshold_is_a_fraction_of_the_flight`,
`between_the_thresholds_the_borg_leaves_and_does_not_flee`,
`the_rate_leave_is_withdrawn_only_without_a_flight`. Not measured (RULES 14): replays of two breeders-x8 deaths only.

| Parameter | Default | Shipped | Unit | Range | Read at |
|---|---|---|---|---|---|
| `caution_breeder_rate_leave` | 1 | 1 | flag | 0–1 | `borg_caution.rs:7422` |
| `caution_breeder_leave_fraction_percent` | 50 | 50 | percent | 1–100 | `borg_caution.rs:7424` |
| `caution_breeder_c_flee` | 0 | 0 | flag | 0–1 | `borg_caution.rs:5266` |
