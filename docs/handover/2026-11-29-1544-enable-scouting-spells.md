## 2026-11-29: Enable Detect Life and Bat Form in the shipped profile (#1544)

The shipped `harness/pborg.yaml` on Track P now sets
`borg_param_light_detect_life` and `borg_param_escape_bat_form` to 1. The owner
requested enabling both after reviewing the Detect Life report from #1536.
The built-in parameter defaults remain 0.

The borg-rs smoke re-recording script found that all four shipped traces
matched `harness/reference/smoke-borg-rs`: warrior, mage, priest and the
Kobold Mage overexertion scenario. The 100,000-turn Druid Fox Form
town-reversion regression also passed on the enabled shipped settings.

This DL1 Druid fixture found an out-of-sight kobold using Detect Life.

```sh
harness/run.sh OUT 101 8 2 220 menu,start-depth=1,start-monsters=small_kobold:1:8
```

A synthetic Necromancer fixture cast Bat Form while scouting, then reverted
and drank its Potion of Neutralize Poison. The Bat Form run used a local
fixture that advanced the Necromancer and injected poison after the first
bat move. Both runs read the shipped profile directly.

The [Track P sanity run](https://github.com/diegoami/borg-reborn-rs/pull/1536#issuecomment-7261981793)
reported 3 deaths in 10 Druid starts on a local cherry-pick that cast Detect
Life, compared with 0 in 10 on the baseline. The exact local commit is
unavailable for independent inspection. The result applies to the enablement
decision, and a population comparison remains open. Two of the three deaths
followed a refused flight Recall. The review identifies increased monster
awareness as a possible contributor, with no traced causal link to the deaths.
