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
