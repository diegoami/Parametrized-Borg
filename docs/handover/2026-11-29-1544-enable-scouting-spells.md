# Enable Detect Life and Bat Form in the shipped profile (#1544)

The shipped `harness/pborg.yaml` on Track P now sets
`borg_param_light_detect_life` and `borg_param_escape_bat_form` to 1. The owner
requested enabling both after reviewing the Detect Life report from #1536.
The built-in parameter defaults remain 0.

The borg-rs smoke re-recording script found that all four shipped traces
matched `harness/reference/smoke-borg-rs`: warrior, mage, priest and the
Kobold Mage overexertion scenario. The 100,000-turn Druid Fox Form
town-reversion regression also passed on the enabled shipped settings.

A DL1 Druid fixture found the out-of-sight kobold using Detect Life. A
synthetic Necromancer fixture cast Bat Form while scouting, then reverted
and drank its Potion of Neutralize Poison. Both runs read the shipped
profile directly.

The local checks verify integration and preserve the existing regression
fixture. The feature's survival impact remains unmeasured for the shipped
implementation.
