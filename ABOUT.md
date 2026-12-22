The Parametrized Borg (PBorg) is a port of the Angband Borg to Rust. I have added several behaviours that you can turn on and off or fine-tune in `pborg.yaml`, much as you configure the original C Borg in `borg.txt`.

The focus of the PBorg is survivability. The idea is to get through the early game more reliably than the C Borg.

In [one of my headless experiments in the Borg Zoo](https://diegoami.github.io/borg-zoo/runs/pborg-vs-cborg-500k-big/50682543037-1/index.html), I gave the two Borgs the same 540 starts and let them play for up to 500,000 turns each (build `95956af50`). All 540 PBorgs were still alive at the end. Of the C Borgs, 325 died, 214 were still alive and one got stuck.

By the 500,000-turn mark, 272 PBorgs and 145 C Borgs had reached character level 10. The furthest any of them got was character level 17 for the PBorg and 19 for the C Borg.

You can either build Angband with the PBorg yourself or download an executable from the [releases](https://github.com/diegoami/Parametrized-Borg/releases). After creating a character, you might want to set Angband's base delay to 0 for full speed. Press `=` to open the options, then `d` (*Set base delay factor*), type `0`, press Enter, then Esc.

You start the PBorg the usual way. Press Ctrl-Z, Enter to dismiss the warnings, `y` when Angband asks whether to use the Borg commands, and `z` at the `PBorg command` prompt.

At the very beginning it stair-scums a lot. It stays close enough to the stairs to make a run for it if it gets into trouble. It then spends some time on dungeon level 1 until it feels confident enough to dive. The setting for stair-scumming is `borg_param_stair_scum` in `lib/user/pborg.yaml` in a release package or `harness/pborg.yaml` in a source build.

There are other changes in the way it plays. For instance, it pays more attention to positioning and relies less on Phase Door. In a couple of places it breaks the convention that the Borg should know only what the player knows. It can tell [exactly how long a status effect will last](https://github.com/diegoami/Parametrized-Borg/issues/1709) and [whether a square out of sight is lit](https://github.com/diegoami/Parametrized-Borg/issues/1710).

Most of the original Borg is still there. Some of the new behaviours came from going through the headless runs in which the PBorg died and trying to work out what it should have done differently. What helped most, though, was running experiment after experiment in my [Borg Zoo](https://diegoami.github.io/borg-zoo/) and tuning the parameters.

The other big help was AI, of course. In the end I would ask it to explain a piece of the Borg to me in pseudocode, ask it to make a change and then go over the revised pseudocode to see what it had done.

I still do not understand how the Borg works. I was hoping to make it less complicated, but in the end the PBorg turned out to be even more complicated, with more than twice as many lines of code.

Fixes for some of the bugs I found while working on the PBorg are making their way back to the original C Borg. Other parts of the PBorg are based on a different philosophy and are more of a redesign.

I have not yet given up on the idea of making a Borg that is easier to understand and maintain. But that will be another track.
