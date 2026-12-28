# Handle tunnel progress messages (#1617)

Angband adds a tool clause when a tunnel attempt fails with a nonzero chance
of success (`cmd-cave.c:541-551,629-630`). The Borg now recognizes those
messages for granite, quartz and magma. Granite progress resets the
anti-bounce count and clears a wall goal. A correction from one seam type to
the other clears the goal and retains any remembered treasure. A confused
tunnel can hit another grid, so its message cannot update the aimed-at grid.

The recorded granite message previously left the anti-bounce count at 50 in
the native vault fixture. The fixture now checks that the message resets the
count and ends the current flow between commands. This exercises the next
vault replan too. It can select the same wall until its per-level command
budget is spent. The ten-command budget stays in place. The budget-off case
checks that replanning alone keeps selecting the wall.
