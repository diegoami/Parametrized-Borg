# Stair-scumming and resupply

[#1757](https://github.com/diegoami/Parametrized-Borg/issues/1757) · [PR #1756](https://github.com/diegoami/Parametrized-Borg/pull/1756)

A watched Gnome Mage starved after running out of light and failing to reach
known up stairs. The [dead save](https://github.com/diegoami/Parametrized-Borg/pull/1756#issuecomment-7431022559)
retains the last messages. A deterministic replay would require a live
starting save or a recording. The character had 26 max HP at death, above the
new cutoff. The ordinary dark-stair loop is tracked in
[#1758](https://github.com/diegoami/Parametrized-Borg/issues/1758).

The low-HP stair-scumming mode and the DL1 loot shortcut yield if the Borg
is hungry or weak without food, has no effective light, or is down to 250
fuel turns with no spare light or usable fuel. The early light threshold is
configurable and starts at the same value as torch maintenance. The loot shortcut
also yields if it cannot maintain light. The ordinary return sets the rising
goal, with the existing restock delay while the light still burns to
prevent immediate town bounces. Darkness still asks for an immediate return.
Cleanup cancels only the routes stair-scumming committed. Native
coverage exercises the ordinary return, the delay, the torch threshold with
and without a usable spare, and ownership of loot routes. Historical fixtures
pin the 28 HP cutoff they were recorded with.

The owner requested a common cutoff of 24 max HP, down from the 28 in #1208.
The owner also set the maximum character level to 4. At level 5, the
low-HP mode stops and discards its cached route. Level drain cannot re-enable
it. The older DL1 loot shortcut after fleeing town has its own entry
conditions. The YAML and compiled values agree.
Food and light handling and the cutoff
are measured together under [Zoo #990](https://github.com/diegoami/borg-zoo/issues/990).
The earlier pilot ran on `d65390f3`, before the review changes to resupply.
The current gameplay pin needs a new exact-build pilot before advancing.
