## 2026-12-06: the `borg-rs` pin moves to 4e23de14

Third step of the v17 carry (the engine #1773, the `borg-core/` refresh #1774;
RULES 21): `pins.json`'s `borg-rs` entry, which the `reference/borg-rs/` copies
follow, moves in its own PR. Stacked on #1774 (it edits one line of
`docs/architecture/borg-core.md` that #1774 also edits). No task issue exists.

**Done.** `python3 scripts/refresh-sources.py --update borg-rs`:
`8c5d000a` to `4e23de14` (borg-rs `main`, the merge of the Track O2 work on top of
the v17R carry, #467; 361 commits since the old pin; `read_on` 2026-12-06).
Six copied documents changed (`C-CONSUMER-ADOPTION.md`, `ENGINE-UPGRADE.md`,
`FORK-CORRECTIONS.md`, `REPLAY-TOOLKIT.md`, `harness.md`, `adoption/status.json`)
and `reference/README.md`; the death index is unchanged.

**Not the vendored core.** `borg-core/PIN` is `597f39e8`, borg-rs's `track-p`
line (#1774), not this `main` commit; the pin here only decides which borg-rs
documents are copied, and the sentence in `docs/architecture/borg-core.md` says so.

**Checked.** `scripts/tests` (including the reference-copy tests). The full
`scripts/check-reference.py` needs `vendor/borg-runner` (not in this session),
so the copies were not compared with their sources by that script; they were
written by `--update` from a fresh clone of borg-rs at `4e23de14`.

**Not checked.** What the six changed documents mean for our work was not read
beyond the diff stat (FORK-CORRECTIONS gained 36 lines, `adoption/status.json`
the v17R and later entries): the report of
`scripts/refresh-sources.py` for the other sources was not run (they are not
moved here).
