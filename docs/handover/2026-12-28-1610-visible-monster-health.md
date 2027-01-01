# Use visible monster health in combat (#1610)

The default Borg now keeps the visible health bar and the life rating the
player has learned through monster recall. The engine adapter mirrors
`ui-display.c:prt_health_aux` for visibility and star count. It follows
`mon-lore.c:lore_append_toughness` for the life rating and
`monster_flags_known` for fast regeneration.

The fight race, poison forecast, town hunts, statistical fast-fragile
rule, and lone-target checks require a visible bar and a learned life
rating for an HP-dependent verdict. Legacy damage and danger scores use
the last visible health band and a depth-based estimate before the rating
is learned.
That estimate follows DANGER-04 in the strategy manual, using twenty
times the creature's native depth and twenty HP in town.

Tests cover bar boundaries, distinct actual HP pairs that render the
same bar, the loss of a visible bar, and an unknown life rating.

Both smoke references were recorded from the clean `b0ccb663` build.
Each profile had three turn-cap completions and its existing synthetic
Mage death with the same keys and final turn. The shipped Warrior and
Mage each ended one character level lower. The historical-default
Warrior reached dungeon level 2, up from level 1. These runs check replay
identity and exercise the new estimates on the default core.

The stair-handoff, stranding, underfoot-stair, and unknown-consumable
incidents pin their historical monster-health observations in the
native test-feature build. Their seed routes and assertions are
preserved. The fixture environment variable and raw HP fields are
compiled out of the shipped build.

Zoo compared the production health change at `0664bbae` against its
`track-p2` merge base `c8b5a365` for 45 paired starts at 100,000 turns.
Both builds completed all starts with zero deaths. The base reached
character level 5 in 36 starts and the candidate in 34. [Zoo pilot](https://github.com/diegoami/borg-zoo/actions/runs/52254995651)
