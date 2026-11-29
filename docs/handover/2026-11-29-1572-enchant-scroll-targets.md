## 2026-11-29: Weapon-enchant scrolls only for a target (#1572)

A new switch, `town_weapon_enchant_targets` (compiled 0, shipped 1 in
`harness/pborg.yaml`), makes the town planner buy and keep a plain Enchant
Weapon To-Hit or To-Dam scroll only while the enchanter has a target for
that bonus. With no target the kind is refused (`refused_kind`): it is not
bought, a pack or Home copy is sold or dropped in town, and a floor copy is
not walked to.

The target is the enchanter's own selection. `enchant_weapon`
(`borg_item_enchant.rs`) now asks `weapon_target`, its need gate and search
lifted out unchanged: the wielded weapon and the launcher (a plain x2
launcher stores its enchants), the swap weapon, then ammo behind a good ego
launcher. Use, purchase and retention therefore follow one rule. The reading
gates (blindness, confusion, the level timer, light) and the "has a scroll"
gate are not part of it, so a scroll with a target is kept until it can be
read. The refusal is recomputed at every call, so the read that takes the
last target to its threshold releases the remaining copies, and a new weapon
below the threshold brings them back.

### What was found

The planner had one enchantment row for every enchant effect. It was on
whenever `BI_NEED_ENCHANT_TO_A + _TO_H + _TO_D` was above zero, so an armour
need was enough to value both weapon scrolls. That fits the recorded Mage
`Borg261129235441`: its rapier (+8,+17) and long bow of Accuracy (+15,+9)
are past the plain-scroll target of 8, yet it carried one scroll of each
(evidence: diegoami/borg-cemetery#183).

### Checks

- CI's cargo commands and `scripts/check-param-citations.py` pass.
- New unit tests, with no engine: the recorded kit has no target, To-Hit and
  To-Dam are judged separately, a read that reaches the threshold releases
  the scroll, the x2-launcher and unidentified-weapon rules, the ammo rule,
  and the refusal helper (only the matching bonus, *Enchant Weapon* and
  Enchant Armour untouched).
- Smoke on the shipped core: 4/4 runs identical to `smoke-borg-rs`, since no
  smoke character reaches an enchant scroll. Nothing re-recorded.

### What is left and owner decisions

- Not measured in the zoo (RULES 14): a hypothesis.
- No native game has played the sale. The recorded case is a paused game,
  not a replayable town visit.
- *Enchant Weapon* and Enchant Armour keep the shared row. Under
  `borg_enchant_limit` (12) the star scroll has targets the plain one lacks,
  so judging it needs its own rule.
- The target is the current kit only. A plan that buys a weapon below the
  threshold in the same visit does not value the scroll until the next plan.
