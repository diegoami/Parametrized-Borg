## 2026-11-29 — Rest safely through timed conditions at full HP (#1518)

The recovery path can choose `R&` for confusion, hallucination, fear, or stun
at full HP on a character with combat regeneration. It uses the same terrain,
monster, and danger checks as ordinary rest. Missing mana alone triggers
neither recovery rest mode on a combat regenerator. The all-points rest gate
from #1294 is present on the Track P base.

The regression test covers full HP with and without a timed recovery need,
ordinary caster mana recovery, and injured combat regenerators. The pinned
engine's `player_resting_complete_special` continued while stun was active and
ended complete rest as soon as it cleared with mana still below maximum.

In a local headless fixture, a full-HP Blackguard with 1/10 mana issued `R&`,
cleared stun, and resumed movement with 0/10 mana. The unstunned control
issued no rest. The adjacent-kobold control fought while stunned and issued
no rest during that interval.
