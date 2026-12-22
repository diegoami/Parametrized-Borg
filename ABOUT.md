The Parametrized Borg (PBorg) is a Borg ported to Rust, with several behavioural extensions that can be turned on and off or configured in a parameter file (`pborg.yaml`), in a similar way as the upstream Borg in C, which uses `borg.txt`.

The focus of the PBorg is survivability. The idea is to be able to survive the early game more reliably than the C Borg. In my own measurements, almost 100% of the PBorgs get past the early game to character level 10 and beyond, while only around 60% of CBorgs get that far, and PBorg usually reaches level 30 and beyond. 
This has been verified with hundreds of headless runs, the latest one can be found [here](https://diegoami.github.io/borg-zoo/runs/pborg-vs-cborg-500k-big/50682543037-1/index.html).

You can either build an Angband executable yourself containing the PBorg or download one from the [releases](https://github.com/diegoami/Parametrized-Borg/releases). After creating a character, you might want to set Angband's base delay to 0 for full speed: press `=` to open the options, then `d` (*Set base delay factor*), type `0`, press Enter, then Esc. The PBorg is then started the usual way: Ctrl-Z, Enter to dismiss the warnings, `y` when Angband asks whether to use the Borg commands, and `z` at the `PBorg command` prompt.

At the very beginning it stair-scums a lot, and then spends some time at dungeon level 1, until it gets confident to dive down (setting `borg_param_stair_scum`, in `lib/user/pborg.yaml` in a release package or `harness/pborg.yaml` in a source build).
This way low-level deaths are reduced, and there are also changes in gameplay, for instance paying more attention to positioning rather than overrelying on phase doors. In a couple of places it breaks the convention that it should not know more than the player would; other than that it does not cheat.


The improvements come also from analyzing deaths produced by headless runs, introducing new behaviours and tuning parameters. However, the core of the original Borg is mostly there yet. The biggest leverage for improving survivability was the execution of many experiments, tuning parameters in my [Borg-Zoo]([https://github.com/diegoami/Parametrized-Borg](https://diegoami.github.io/borg-zoo/). The other big part was using AI, of course - at the end my approach was asking them to explain me parts of the code in pseudo-code, prompting them to do some changes, and review the changes in the pseudo-code that they provided me.   


Internally, I still do not understand how the Borg works. I was hoping to make the Borg less complicated, but in the end the PBorg turned out to be even more complicated, with more than twice as many lines of code. 
Some of the issues I have found out working on the "Pborg" are finding a way back as fixed for the Borg Proper. Other parts  of the PBorg are based on a different philosophy and are more of a redesign. However, I have not yet given up on the idea of making a more easily comprehensible and maintanaible Borg, but that will be another track. 
