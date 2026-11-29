## Necromancer attack scoring (#1514, #1515, #1516)

The shipped `borg_param_attack_necromancer_spell_scoring` setting is 1.
Set it to 0 to replay the previous decisions on `track-p`.

Tap Unlife and Vampire Strike predict the engine-selected victim across current
observations, including when the focused planner is evaluating another monster.
Tap Unlife averages damage and mana separately over the possible dice rolls.
Vampire Strike credits healing up to the actual drain and missing HP. It scores
the landing danger over all eight possible starting directions and rejects a
cast with no legal landing.

Dispel Life scores living monsters in view and queues the three cast keys.
Dark Spear follows its slope through the aimed grid. The previous beam walker
could repeatedly score a square beyond a short aim.

The rules come from Angband's `lib/gamedata/class.txt`, `src/target.c`,
`src/effect-handler-attack.c`, `src/effect-handler-general.c` and
`src/project.c`. The release unit tests check the dice and landing arithmetic.
The native `NecromancerAttackTest` exercises the shipped setting and the
comparison setting through the initialized engine. The default smoke roster
exercises other classes. Effects on survival have not been measured.
