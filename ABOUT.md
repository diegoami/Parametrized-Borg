## An experimental, alternative Borg with very high survivability in the early game

The [Parametrized Borg](https://github.com/diegoami/Parametrized-Borg) (PBorg)'s focus is survivability. To measure its success, I built the [Borg Zoo](https://diegoami.github.io/borg-zoo/). It gives different Borgs the same starts, leaves them to play on their own and compares the results. In [one of my experiments](https://diegoami.github.io/borg-zoo/runs/pborg-vs-cborg-500k-big/50682543037-1/index.html), all the PBorgs survived the early game, while more than half of the C Borgs died.

It is a port of the Angband Borg to Rust. To tune it, I have added several behaviours that you can turn on and off or fine-tune in `pborg.yaml`, much as you configure the original C Borg in `borg.txt`.

You can either build Angband with the PBorg yourself or download an executable from the [releases](https://github.com/diegoami/Parametrized-Borg/releases). After creating a character, you might want to set Angband's base delay to 0 for full speed. Press `=` to open the options, then `d` (*Set base delay factor*), type `0`, press Enter, then Esc.

You start the PBorg the usual way. Press Ctrl-Z, Enter to dismiss the warnings, `y` when Angband asks whether to use the Borg commands, and `z` at the `PBorg command` prompt.

At the very beginning it stair-scums a lot. It stays close enough to the stairs to make a run for it if it gets into trouble. It then spends some time on dungeon level 1 until it feels confident enough to dive. The setting for stair-scumming is `borg_param_stair_scum` in `lib/user/pborg.yaml` in a release package or `harness/pborg.yaml` in a source build.

There are other changes in the way it plays. For instance, it pays more attention to positioning and relies less on Phase Door. In a couple of places it breaks the convention that the Borg should know only what the player knows, but there is no cheating apart from that.

Most of the original Borg is still there. Some of the new behaviours came from going through the headless runs in which the PBorg died and trying to work out what it should have done differently. What helped most, though, was running experiment after experiment in the Zoo and tuning the parameters.

The other big help was AI, of course. In the end I would ask it to explain a piece of the Borg to me in pseudocode, ask it to make a change and then go over the revised pseudocode to see what it had done.

I still do not understand how the Borg works. I was hoping to make it less complicated, but in the end the PBorg turned out to be even more complicated, with more than twice as many lines of code.

Fixes for some of the bugs I found while working on the PBorg are making their way back to the original C Borg. Other parts of the PBorg are based on a different philosophy and are more of a redesign.

I have not yet given up on the idea of making a Borg that is easier to understand and maintain. But that will be another track.

If anybody gives the PBorg a try, I’d be glad to hear how it goes. If it dies, gets stuck or does something weird, please [open an issue](https://github.com/diegoami/Parametrized-Borg/issues/new) and attach the save file.
