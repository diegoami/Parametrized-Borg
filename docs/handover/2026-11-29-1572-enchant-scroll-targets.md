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
- Enchant Armour keeps the shared row and C's armour need; the issue does
  not cover it.
- The target is the current kit only. A plan that buys a weapon below the
  threshold in the same visit does not value the scroll until the next plan.

### Review of #1575 (Codex, pin `86814d50`)

Both P2 findings are fixed in the follow-up commit.

1. **A swap weapon as the only target.** The shared enchantment row was on
   only for the three need traits, so a scroll whose one target was the swap
   weapon (`enchant_weapon_swap_to_*`) had no value. Under the switch the
   row is on for an armour need or for a weapon target, plain or star, so
   the swap counts and a weapon need trait with no target no longer does
   (`enchant_row_wanted`).
2. **\*Enchant Weapon\*.** It is now refused like the plain scrolls when
   neither bonus has a target. It is judged as if held, in the pack or in a
   shop: the read stops at `borg_enchant_limit` instead of the plain-scroll
   target, and the need gate also passes on what the need traits would count
   once it is held (`star_raises_need`: the wielded weapon and launcher
   below the limit, the swap below 10). An under-enchanted shield is armour
   need only, so it no longer keeps a weapon scroll.

New tests: a swap weapon as the only target, *Enchant Weapon* at the limit
it grants (a weapon at +9 is its target and not a plain scroll's; every
weapon at the limit with a shield below its target is none), the refusal of
all three kinds, and the row's on-condition with the switch off and on.
Neither finding was played in a native town.
