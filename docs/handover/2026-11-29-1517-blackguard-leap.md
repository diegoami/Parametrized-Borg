## 2026-11-29 — Predict Leap into Battle from movement spent (#1517)

The ordinary attack and focused fight forecast share the route calculation.
It follows the engine's direction order, stops at blocked or occupied steps,
and rounds the spell's blows from the movement left. The forecast skips
routes that depend on unknown terrain or movement effects such as traps.
Both planners pass the predicted blow count to their respective damage
scoring. The cast targets the intended monster’s grid. The existing minimum
score applies to the predicted ordinary damage
in both paths. The old gate read a message flag whose values could never meet
the shipped threshold.

The corridor cases check levels 10, 25, and 40 at distances one through four.
A level-10 Leap across three movement steps lands adjacent with zero blows,
so it gets no attack score. The route tests also cover detours, blocked
approaches, intervening monsters, and an unknown first step. The corridor,
detour, and obstruction expectations were checked against the pinned
engine's `effect_handler_MOVE_ATTACK` in an isolated C fixture.
