# Return before the last light goes out

[#1758](https://github.com/diegoami/Parametrized-Borg/issues/1758)

The Finuros save shows a lightless Borg repeatedly trying to find a way to
known up stairs at DL1. The game has no seed or recording. The save and
its final messages are in the [#1756 discussion](https://github.com/diegoami/Parametrized-Borg/pull/1756#issuecomment-7431022559).

The ordinary town-return decision now has its own low-light reason. It
triggers while the last usable light still burns, at the owner-selected
250-fuel-turn threshold. Gold and character level do not gate it. A usable
spare, refuel, or sufficient light from other equipment avoids the trip.
The threshold is a hypothesis pending Zoo measurement.

Lightless recovery prefers a known route up or usable Recall. If it can
find neither and can reach a down staircase over the remembered map, it
can take that stair once per continuous dark episode. This keeps the Borg
from alternating endlessly between two floors. The standard trap, monster
and danger checks still apply to the route.
