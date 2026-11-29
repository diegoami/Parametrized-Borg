## 2026-11-29 — Rest safely through timed conditions at full HP (#1518)

The recovery path can choose `R&` for confusion, hallucination, fear, or stun
at full HP on a character with combat regeneration. It uses the same terrain,
monster, and danger checks as ordinary rest. Missing mana alone triggers
neither recovery rest mode on a combat regenerator. The all-points rest gate
from #1294 is present on the Track P base.

The regression test covers full HP with and without a timed recovery need,
ordinary caster mana recovery, and injured combat regenerators.

In a local headless fixture, a full-HP Blackguard with 1/10 mana issued `R&`,
cleared stun, and resumed movement with 0/10 mana. The unstunned control
issued no rest. The adjacent-kobold control fought while stunned and issued
no rest during that interval.

Angband's `R&` waits for full HP, for every active `COMPLETE_REST` effect
to clear, and for any pending recall or deep descent to finish. Combat
regeneration waives the full-mana condition. This recovery branch starts for confusion, hallucination, fear,
or stun. Blindness, poison, and cuts prevent this branch from starting.
Slow, paralysis, amnesia, terror, and scrambled stats can prolong an
otherwise eligible rest. The engine already queues sleep while paralysed,
so paralysis needs no Borg command. See
`player-util.c:player_resting_complete_special:1495-1510`,
`player-timed.c:player_timed_continues_rest:1142-1153`,
`game-world.c:process_player:895-899`, and
`lib/gamedata/player_timed.txt`.

Only complete recovery rest uses the shared safety checks directly.
Rod recharge and recovery-grid selection still defer at full HP for combat
regenerators. Mana rest also keeps its #1294 exclusion because `R*` needs
both HP and mana to fill.

The local checks cover the defect. The Track P8 zoo run is the proposed
population check. The published branch is `task/blackguard-rest` and omits
the issue number in the branch-name convention.

The headless acceptance fixture was run locally and was not committed.
The committed predicate test covers the recovery decision in isolation.
CI smoke plays Warrior, Mage and Priest. The Track P8 borg-zoo run is the
planned Blackguard gameplay check for the combined Track P build.
