## 2026-11-29 — Predict Leap into Battle from movement spent (#1517)

The ordinary attack and focused fight forecast share the route calculation.
It follows the engine's direction order, stops at blocked or occupied steps,
and rounds the spell's blows from the movement left. The forecast skips
routes that depend on unknown terrain or movement effects such as traps.
Both planners pass the predicted blow count to their respective damage
scoring. The cast targets the intended monster’s interior grid. The former
gate read targeting feedback whose values could never meet the shipped
threshold. The owner enabled the replacement, `attack_leap_min_damage`,
at 10 HP in compiled defaults and shipped settings on 2026-11-29.
A value of 0 disables the spell. The focused planner converts the floor
to millihitpoints. Each planner
compares against its own damage estimate, with route and blow count shared.

The corridor cases check levels 10, 25, and 40 at distances one through four.
A level-10 Leap across three movement steps lands adjacent with zero blows,
so it gets no attack score. The route tests also cover detours, blocked
approaches, intervening monsters, and an unknown first step. The corridor,
detour, and obstruction expectations were checked against the pinned
engine's `effect_handler_MOVE_ATTACK` in an isolated C fixture.

The forecast skips a route when the engine’s next step would enter a shop.
The published branch is `task/blackguard-leap` and omits the issue number
in the branch-name convention.

The Track P8 borg-zoo exit run will cover Leap at the shipped 10 HP floor
as part of the combined Track P build. An isolated on/off comparison has
not been run.

The CI smoke suite plays Warrior, Mage and Priest. Blackguard gameplay
coverage is planned for the Track P8 borg-zoo run.
