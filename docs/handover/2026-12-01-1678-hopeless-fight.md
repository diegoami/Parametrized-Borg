# 2026-12-01 — #1678: the hopeless-fight branch

## What was done

The branch is a new module, `borg-core/src/borg_hopeless.rs`, declared ours in
`scripts/borg-core-vendor.py`. It has 15 `hopeless_*` parameters, all off by
default (`hopeless_fight = 0`). `borg_caution` asks it after the
standing-on-stairs note and before its own heals and escapes.
`score_attack_spell` asks it whether to hold mana back. The spec is the one
consolidated on #1678 from the owner's decisions of 2026-12-01 and the
review findings.

- **Hopeless when either trigger fires:**
  - **The horde verdict:**
    - Only as many attackers hit in melee at once as the Borg's grid has
      open sides; the rest queue.
    - Attackers are those that reach the Borg within `hopeless_reach_turns`;
      archers in view add `hopeless_archer_share_percent` of their damage.
    - The Borg kills one attacker at a time at its pooled sustained rate,
      fastest kills first.
    - Each cure counts only for its heal minus that turn's incoming damage,
      and `hopeless_ccw_reserve` Cure Critical Wounds are kept back.
  - **The optimistic #759 race is lost** (`hopeless_race_trigger`).
- **Status rules act first:** the branch stands aside while the Borg is
  poisoned, cut, confused, blind or hallucinating.
- **Actions:**
  1. If a won channel is reachable first (`hopeless_channel_*`), move to it.
     A channel is won only if every attacker in reach has an attack the
     Borg is allowed to use (review of #1679 at 1211f13): the pooled melee
     rate cannot win a corridor against a monster the scary list forbids it
     to melee.
  2. Otherwise teleport when threatened.
  3. Otherwise read Word of Recall at once, overriding #758's forecast
     (`hopeless_recall_overrides_forecast`).
  4. While Recall counts down:
     - walk to a staircase if #539's check finds one reachable;
     - otherwise wait unless threatened;
     - when threatened, teleport;
     - otherwise Phase Door when surrounded (`hopeless_phase_surrounded`,
       `hopeless_surrounded_adjacent`);
     - otherwise drink the strongest cure past `hopeless_cure_loss_percent`.
  5. Attack spells keep the teleport spell's mana (`hopeless_mana_reserve`).
- **The latch** holds the decision until the level changes or no awake
  monster is within `hopeless_unlatch_distance`.

## How it was checked

- CI's commands all pass: `cargo fmt --check -p borg-reborn-rs`, clippy with
  `-D warnings`, the workspace tests, `cargo test --release -p borg-core`
  (1,306 tests including the module's 5), `scripts/tests` and
  `check-param-citations.py`. The `--fix` refreshed the citations that the
  hook in `borg_caution.rs` moved.
- **Default off:** the smoke suite on the default core (borg-rs) is
  identical to `harness/reference/smoke-borg-rs`, 4 of 4 runs, messages
  and state.
- **On** (`PBORG_SET=borg_param_hopeless_fight=1`), in borg-cemetery's
  constructed #1677 scenarios (scenario frontend hook, not in this PR), 50
  seeds each:
  - **The orc horde when the teleport staff emptied:** 2 deaths in 50
    (shipped 12; prototype 1).
  - **A 7-orc fight:** 0 deaths (shipped 3). The first verdict was won in
    23 runs, and lost in 27 once the level's horde had joined.

  Evidence: borg-cemetery `incidents/2026-12-01-watch-gnome-mage-snaga-2710105`,
  ANALYSIS.md sections 5–11.

- **Native fixture** (`test-hopeless`, `engine/tests/test_hopeless.py`),
  three cases:
  - `channel`: the Borg steps toward a won corridor;
  - `channel-late`: it does not when attackers reach the corridor first;
  - `channel-forbidden`: it does not when one attacker in reach is a cave
    orc the test's scary list allows only throws against. With the old
    `!lost()` check this case stepped (key `1`).

## What was not checked

- **Ordinary play:** how often the branch fires, how often it fires in
  fights the Borg would have won, and what each early trip costs. That is
  a borg-zoo measurement (RULES 20). A request draft is in the Cemetery
  case, `counterfactual/zoo-request-1678.md`.
- **The channel and stairs steps** only ran in the scenarios. There the
  corridor fight was judged lost, and no staircase was reached before
  Recall fired.
- **Other classes** were not tested, only a CL18 Mage. Teleport spells
  other than Teleport Self were wired up but never cast.

## For the owner

- **Defaults:** every value is a hypothesis. The shipped `harness/pborg.yaml`
  does not turn the branch on.
- **Next step:** filing the borg-zoo request, and its arms, is yours.
