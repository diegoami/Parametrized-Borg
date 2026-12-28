# Launcher range boundary (#1697)

Launcher scoring now includes the final square allowed by Angband's
projectile range. The aiming filter still uses the engine's distance and
the launcher's exact range. Only the launcher passes the extra path step
to the shared scorer. The quiver still uses the existing aim and ammo
selection rules for each profile.

The native fixture calls the launcher with a ×2 sling and compatible
ammunition. It covers clear shots at engine distances 9, 10 and 11 in
horizontal, vertical and diagonal directions, plus a wall before a
range-10 target. On the prior scorer, the fixture fails at the horizontal
range-10 shot with score zero. CI runs the fixture with the native engine.

Scope is the projectile range endpoint. The passable-rubble case in #1017
is a separate issue.
