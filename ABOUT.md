## ABOUT

The Parametrized Borg is a Borg version ported in Rust and with several behavioural extensions, which can be turned on and off or configured with a parameter file (pborg.yaml). butIn a similar way as the upstream Borg, in C, which uses borg.txt.

The focus of the PBorg is survivability. The idea is to be able to survive the early game more reliably than the Borg. According to my measurements, more than 99% of the PBorgs survive the early game and get to level 15 and beyond, while less than 70% CBorg get so far. It reliablies reach level 30 and beyond, although it might be slower to level and dive than the Borg.

You can either build an Angband executable yourself containing the PBorg or you can download an executable from the releases in github. After creating a character, you might want to set the delay to 0 ( type =, d) and then the PBorg is started the usual way: Ctrl+z,y,z.

At the very beginning it stair-scums a lot, and then spends some time at dungeon level 1, until it gets confident to dive down (setting _borg_param_stair_scum_).
This way low level deaths are reduced, and there are also changes in gameplay, for instance paying more attention to positioning rather than overrely on phase-doors.
The improvements come also from analyzing deaths produced by headless runs, introducing new behaviours and tuning paramters. However, the core of the original Borg is mostly there yet.

I hoped to make the Borg less complicated, but in the end the PBorg turns out to be even more complicated, having twice the line of codes. In a few places it breaks the convention that it should not know more than the player would, but other than that it does not cheat.
