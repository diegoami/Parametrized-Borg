# Fixed PBorg track

`track-fixed-pborg` is synchronized with
[PBorg v0.1.0-alpha.5](https://github.com/diegoami/Parametrized-Borg/releases/tag/v0.1.0-alpha.5)
at `aae9cd17`, with the `2505941e` Borg core and Angband `df767401`.
Compare subsequent simplifications against the published release at this
pin. The first fixed build branched from `1b756d91`, the configurable PBorg
specimen from the [original OBorg v19 Zoo pilot](https://github.com/diegoami/borg-zoo/issues/1052).

## Fixed policy

The PBorg core accepts the embedded shipped policy, including compiled
fallbacks and the shipped class and race overrides. It rejects changes to
those settings from `user/pborg.yaml` or `BORG_PARAM_*`, and accepts the
shipped scary-monster list by content. The harness can still specify birth
race and class. Seeds, scenario setup and engine options are run inputs.

The initial batch removes two disabled paths for unseen monsters, Light
Room to reveal a believed target and spending that target’s remaining shots
when an unseen death message arrives. Both switches were zero for all
classes and races, with no scoped overrides in the pinned profile. The
remaining attack logic continues to count each launched shot and use the
existing belief and spread rules.

## Parity and OBorg ports

For each batch, identify the parameter and its effective values across all
classes and races. Remove a branch only when those values make it
unreachable. Keep predicates that depend on the character or live game
state. Compare the batch with its configurable PBorg baseline on the same
engine, input settings, compiler, births and seeds. Use `harness/diff` on
the shipped smoke suite and replay named fixtures that reach the affected
subsystem. Compare keys, messages, state and terminal outcomes. A matching
smoke run checks the covered cases. The reachability argument comes from
the fixed values and code.

Port each accepted behavior change to OBorg in its own reviewable commit,
with the PBorg source commit and parity evidence. Profile overrides and
historical configurable fixtures can still be reproduced on the pinned
baseline.

## Initial validation

The fixed build and the baseline build matched on all four shipped smoke
starts and all three exact-turn smoke starts. Compared keys, messages,
engine-state logs and gameplay summaries. The baseline binary was built at
`04f67d70`. Its build inputs are identical to the ones at `1b756d91`.
Both builds used x86-64 GCC 14.2.0 and Rust 1.100.0. The remaining 2,869
parameter receipts, including their class and race mappings, matched.
Scoped YAML overrides, environment parameter overrides and the historical
profile were rejected before play.
