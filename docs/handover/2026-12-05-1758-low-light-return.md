# Return before the last light goes out

[#1758](https://github.com/diegoami/Parametrized-Borg/issues/1758)

The Finuros save shows a lightless Borg repeatedly trying to find a way to
known up stairs at DL1. The game has no seed or recording. The save and
its final messages are in the [#1756 discussion](https://github.com/diegoami/Parametrized-Borg/pull/1756#issuecomment-7431022559).

The ordinary town-return decision now has its own low-light reason. It
triggers while the last usable light still burns, at the owner-selected
250-fuel-turn threshold. Gold and character level do not gate it. A usable
spare, refuel, or sufficient light from other equipment avoids the trip.
The usual town-restock delay applies so a Borg that returns from town with
the same low torch cannot go straight back. Forced descent skips the
ordinary early return. The threshold is a hypothesis pending Zoo measurement.
Stair-scumming has its own independently configurable light reserve.

Lightless recovery looks for an up route on the remembered map, tries
usable Recall, and probes the edge of the map within its existing budget.
When the exit search is exhausted, the Borg logs the reason and stops for
intervention. With the existing fallback enabled, each confused turn
without usable Recall can go to ordinary play, then recovery resumes when
confusion clears. A down staircase is ordinary
floor for the search. The native regression covers that distinction, the
delay after a town visit, and stopping on a down stair with no safe way up.
