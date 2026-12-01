## Joint departure inventory reference (#1676)

The small exhaustive oracle in tools/town_departure_reference.py compares
final pack counts under one purse and slot limit. Fixtures supply whole-kit
utility. On a tie it prefers fewer quantity commands, including staying put.
Run python3 -m unittest discover -s tools/tests -p test_town_departure_reference.py.

The first cases cover the fourth CLW in #1673, an exchange for two complementary
items, settling after the exchange, and an unaffordable purchase with no selling.
These are synthetic checks of the objective. Gameplay outcomes await zoo measurement.

Still tracked by #1676 are Home, quiver, gear, engine stack limits, carry speed,
production search and confirmed execution. The reference currently models a single
shop offer per group and free disposal. Retained-gold calibration remains open.
