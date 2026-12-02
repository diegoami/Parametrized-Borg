## 2026-12-01: Joint departure inventory reference (#1676)

The small exhaustive oracle in tools/town_departure_reference.py compares
final pack counts under one purse and slot limit. Fixtures supply whole-kit
utility. On a tie it prefers fewer quantity commands, including staying put.
Run python3 -m unittest discover -s tools/tests -p test_town_departure_reference.py.

### Findings

The cases cover the fourth CLW in #1673, an exchange for two complementary
items that settles with affordable stock left, and an unaffordable purchase
with no selling. They also cover keeping a tied current stack, rejecting each
negative budget or weight, and choosing a discard when an overfull pack ties.
These are synthetic checks of the objective. Gameplay outcomes await zoo measurement.

Still tracked by #1676 are Home, quiver, gear, engine stack limits, carry speed,
production search and confirmed execution. The reference currently models a single
shop offer per group and free disposal. Before adding a second shop or Home, model
sources within a stack and count commands per source. Fixtures currently
guarantee that each group fits one legal stack.
 A production comparison must enforce engine stack limits and use the same
supply order for residual ties. The owner still needs to choose the retained-gold
weight for calibration.
