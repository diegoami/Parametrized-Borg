## 2026-11-29: the Wand of Dragon's Breath, investigated and not enabled (#1507)

**Superseded by PR #1519** (`2026-11-29-1507-attack-wares.md`), which implements the wand and the Dispel Undead scroll behind switches, with native games. The facts below (the distance falloff of an arc, the menu the Borg must answer) are for checking that PR's rating of the wand.

The owner asked to work on #1507 (attack wares the Borg never uses). A first step
aimed the Wand of Dragon's Breath; the review of `f5969fed` found it unsafe, and it is
reverted. The wand stays excluded (`WORTHLESS`), the lookup and the attack entry are as
borg-rs has them. What was learned, for the next attempt:

- **The attack table's Dragon wand never matches a kind.** `BF_WAND_DRAGON_FIRE` and
  `BF_WAND_DRAGON_COLD` look up 3.x's "Dragon's Flame" and "Dragon's Frost"; this game
  has one wand, "Dragon's Breath" (`object.txt`: SELECT one of ARC acid, electricity,
  fire, cold or poison, dice 160, 30 degrees; 1+d3 charges; level 60 or deeper, cost 2400).
- **Damage falls off with distance.** `project.c` stores, for an arc, the damage at
  grid distance i as `min(dam, diameter * dam / (i + 1))`; for a 30 degree arc the
  source diameter is 4 * 60 / 30 = 8 (`effect-handler-attack.c`). The full 160 holds up
  to 7 grids, then 1280/(i+1): 116 at 10, 80 at 15, 60 at 20. A flat 100 overstates a
  long shot; the score must use the target's distance (`borg_launch_arc` models arcs
  for the dragon armour).
- **SELECT is a menu the Borg must answer.** The wand asks which element after the aim
  key. `borg_attack_aux_wand_bolt` answers only with a `selection` (`select_effect`
  presses `'b' + selection`); with -1 it sends nothing and the menu stays open. The
  menu letters for this wand are not verified, and the Borg could choose the element
  the target resists least, which a one-element entry cannot.
- **No native check was possible.** The harness has no way to put a wand in a game
  (`engine/frontend/synthetic-build.c` supports only mundane base kinds).

**Left** (all on #1507): the Wand of Dragon's Breath with a per-target element choice
and the engine's falloff, behind a native aim through the prompt; the Scroll of Dispel
Undead (a scroll attack); the Staffs of Starlight and Earthquakes and the Potion of
Dragon Breath, which the staff helper does not model. Every new `BF_` entry renumbers
the generated header, `BF_MAX`, the attack-preference inventory test and the randart
cut at `BF_ACT_STARLIGHT`.
