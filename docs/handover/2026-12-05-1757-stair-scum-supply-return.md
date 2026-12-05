# Stair-scumming and resupply

[#1757](https://github.com/diegoami/Parametrized-Borg/issues/1757) · [PR #1756](https://github.com/diegoami/Parametrized-Borg/pull/1756)

A watched Gnome Mage starved after running out of light and failing to find
an up staircase. The dead save retains the last messages. There is no live
starting save or recording for a deterministic replay of the death.

The low-HP stair-scumming mode and the DL1 loot shortcut yield if the Borg
is hungry or weak without food, or has no effective light. The loot shortcut
also yields if it cannot maintain light. The ordinary return sets the rising
goal, with the existing restock delay for food to prevent immediate town
bounces. Cleanup cancels only the routes stair-scumming committed. Native
coverage exercises the ordinary return, the delay, and ownership of loot
routes. Historical fixtures pin the 28 HP cutoff they were recorded with.

The owner requested a common cutoff of 24 max HP, down from the 28 in #1208.
The YAML and compiled value agree. Food and light handling and the cutoff
are measured together under [Zoo #990](https://github.com/diegoami/borg-zoo/issues/990).
The earlier pilot ran on `d65390f3`, before the review changes to resupply.
The current gameplay pin needs a new exact-build pilot before advancing.
