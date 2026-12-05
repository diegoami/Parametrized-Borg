## 2026-11-30: Enchant scroll targets, follow-up (#1579)

Fixes the two P2 findings of the Codex re-review of #1575 at `06703cfa`.
The owner merged #1575 with them open and agreed this approach. Everything
is under the existing switch `town_weapon_enchant_targets` (shipped 1); no
new parameter.

### What was done

1. **The same *Enchant Weapon* target before and after it is held.** The
   need traits never count a held star scroll. `borg_notice` notices the
   equipment before the inventory sets `BI_AENCH_SWEP`, so they stay at the
   plain target of 8. The planner's gate now reads the raised need
   (`star_raises_need`) whether or not a copy is held. The read
   (`enchant_weapon`) uses it when the pack holds a *Enchant Weapon*
   (`holds_scroll`, only under the switch), so a copy bought for a +9 weapon
   is kept and read rather than sold unread.
2. **No armour-scroll value from a weapon target.** Enchant Armour, and
   *Enchant Armour* judged as if held, are refused while
   `borg_enchant_to_a` has no worn armour target (`armour_target_in`, its
   gate and search lifted out unchanged, with the same raised need for the
   star scroll). The shared enchantment row is on only for a weapon or an
   armour target. A weapon target can still turn the row on, but every
   armour scroll is refused without its own target, so it gains nothing.
   The model keeps its rows, so town records are unchanged.

### Checks

- New unit tests:
  - a *Enchant Weapon* keeps its target once `BI_AENCH_SWEP` is set;
  - armour targets: none at 8, the least enchanted piece below 8, the star
    scroll up to the limit held or not, none at the limit;
  - a weapon-only kit refuses Enchant Armour;
  - the row is off for an armour need with no target.
- CI's cargo commands and the citation check pass. Smoke result: see the PR.

### What is left

- No native town has played either case, and the zoo hasn't measured it
  (RULES 14): a hypothesis.
- With the switch on, the armour read also uses the raised need when the
  pack holds a *Enchant Armour*. That is a change to how a held star scroll
  is used, matching what the planner bought it for.
