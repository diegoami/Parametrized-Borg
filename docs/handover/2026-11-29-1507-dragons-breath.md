## 2026-11-29: the Wand of Dragon's Breath is aimed (#1507, first step)

The owner asked to work on #1507 (attack wares the Borg never uses) and #1511 (the caps
and purse ramps; its review fixes are in `2026-11-29-1503-poison-cures.md`).

**Found.** Of the five wares in #1507 only the wand has a ready slot. The attack
table already holds `BF_WAND_DRAGON_FIRE` and `BF_WAND_DRAGON_COLD`, entries for
3.x's "Dragon's Flame" and "Dragon's Frost" wands, which do not exist in this game
(`object.txt` has one wand, "Dragon's Breath"), so both looked up a kind that is
not there and the Borg never aimed it. The others have no slot: the Scroll of
Dispel Undead needs a scroll attack (the table has device, spell and rod attacks,
no scroll), the Staffs of Starlight and Earthquakes and the Potion of Dragon
Breath are directional or area effects the staff helper (`borg_attack_aux_staff_dispel`)
does not model, and every new `BF_` entry changes the generated header numbering,
`BF_MAX`, the attack-preference inventory test and the randart cut at
`BF_ACT_STARLIGHT`.

**Done.** `sv_wand_dragon_fire` looks up "Dragon's Breath" (`borg_item_val.rs`), and
`BF_WAND_DRAGON_FIRE` aims it as a bolt of pure damage 100 (`borg_fight_attack.rs`;
the dice are 160 of a random one of acid, electricity, fire, cold and poison in a
30 degree arc, 1+d3 charges, so a little over half and no resistance assumed). It is
off the `WORTHLESS` list, so the town planner values it (ATTACK) and a rich Borg can
buy it; the junk list already kept `sv_wand_dragon_fire` and now matches a real
kind. `borg-core-vendor.py check` passes (both files are declared hooks).

**Not checked.** The kind lookup in a running game (the name is `object.txt`'s, as
the other wands'), and a fight with the wand: the smoke games never reach one.
`BF_WAND_DRAGON_COLD` still looks up a missing kind and is left as it was.

**Left** (on #1507): Dispel Undead (a scroll attack), Starlight, Earthquakes and the
Potion of Dragon Breath, with a measurement for each that buying pays; they stay on
`WORTHLESS` until then.
