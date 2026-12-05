## P8 Necromancer attack scoring (#1514, #1515, #1516)

The owner classified the three issues as P8 bug fixes and chose to ship them together with scoring enabled.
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

The implementation and acceptance tests are complete. The remaining integration step is owner approval to merge PR #1530 into `track-p`. The owner can request a Necromancer survival comparison in borg-zoo using the two switch settings.

Merge commit `1ad41f17` incorporates `track-p` at `1431dd85`, including both shipped confusion cures. For a future zoo comparison, use one integrated commit and its shipped `harness/pborg.yaml` for both arms and vary only `borg_param_attack_necromancer_spell_scoring`.
