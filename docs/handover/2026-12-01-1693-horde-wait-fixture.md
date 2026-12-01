# 2026-12-01 — #1693: native tests for horde_wait's group-attack check

## What was done

A native fixture, cargo feature `test-horde-wait`, think hook
`BORG_TEST_HORDE_WAIT`, and `engine/tests/test_horde_wait.py` with 11
cases. It is wired into the CI test build (`ci.yml`) and the `--fixtures`
list (`test-engine.sh`).

Each case builds a room with a horde of 7 within three grids of the Borg
(adjacent for Whirlwind), Recall pending on DL5, and a constructed
character with one named attack. Spells are learned on the Borg's own
records (status, book index, level 50, mana, `BI_FAIL1` 30); devices and
scrolls go in its pack. The case then:
- asserts `horde_wait`'s entry conditions: the setting on, Recall pending,
  DL2+, the horde count, and `recall_restricts` false;
- calls `horde_wait` once with a probe (`FightAttackState::horde_probe`),
  which records per attack kind the raw score, the horde members damaged,
  the horde members touched (any type) and the ranking's winner;
- asserts the **named kind's own** score is positive and its own count,
  plus the predicate.

| Case | Class | Named attack | Asserts |
|---|---|---|---|
| ball | Warrior | Wand of Stinking Cloud | own hits ≥ 2, it wins, no wait |
| ball-second | Warrior | Stinking Cloud, with a Wand of Drain Life | own hits ≥ 2, another kind wins, no wait |
| acid-spray | Mage | Acid Spray (cone) | own hits ≥ 2, no wait |
| dragons-breath | Warrior | Wand of Dragon's Breath (cone) | own hits ≥ 2, no wait |
| lightning-strike | Druid | Lightning Strike (blast) | own hits ≥ 2, no wait |
| volcanic-eruption | Druid | Volcanic Eruption (caster-centred) | own hits ≥ 2, no wait |
| dispel-undead | Warrior | Scroll of Dispel Undead (line of sight), zombified kobolds | own hits ≥ 2, no wait |
| whirlwind | Blackguard | Whirlwind Attack (adjacent sweep) | own hits ≥ 2, no wait |
| mass-sleep | Druid | Mass Sleep | touched ≥ 2, damaged 0, wait |
| dispel-evil-off-horde | Warrior | Staff of Dispel Evil, non-evil wild dogs, one distant snaga | scores, touches no horde member, wait |
| aim-pairing | Warrior | `choose_bolt_with_score` with fixed scores | the −5 two-hit aim and the +7 one-hit aim are both scored; count 1 |

## How it was checked

- All 11 cases pass.
- **Mutation checks:**
  - counting status effects as damage makes `mass-sleep` fail;
  - committing an aim's count before its validation makes `aim-pairing` fail.
- CI's commands, clippy with the feature, `check-param-citations.py` and
  `borg-core-vendor.py check` pass.
- Smoke is identical to `smoke-borg-rs` (4 of 4): the probe is off outside
  the fixture.

## What was not checked

- The aim pairing is tested on the bolt path with fixed per-aim scores, not
  with a Fire Ball that wakes a sleeper. The cone's aim loop
  (`borg_launch_arc`) has the same pairing and no case of its own.
- The device paranoia rolls are set to 0 in the fixture, so the cases are
  deterministic.
