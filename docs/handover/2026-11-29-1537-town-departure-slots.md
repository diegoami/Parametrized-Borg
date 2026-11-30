## 2026-11-29 · Disable the town departure slot target (#1537)

The shipped PBorg profile sets `town_departure_free_slots` to 0. The
carry-weight buffer and the room budget for the Word of Recall reserve remain
in use. The departure message now reports `keep 0` for the fixed slot target.

Re-recorded the four-game `smoke-borg-rs` reference from the clean setting
commit `07284802a` with the default borg-rs core. All four runs match the
new reference. Against the previous reference, the uncompressed input and
state logs are byte-identical for every run. Three message logs change only in
the reported slot target. No new death occurred in the smoke suite.

The smoke games do not measure the effect on a crowded inventory. The owner
waived review for this settings PR.

**2026-11-30, landing (owner: "change it").** `track-p` (`ea90192f`, after
#1645) merged into the branch; only the generated `smoke-borg-rs` files
conflicted, and they were re-recorded from the merge (`415af1b7`). Against
`track-p`'s reference, the keys and state logs are byte-identical in all four
games; three message logs no longer print the "Town departure room … (keep 2)"
note. The smoke starts still do not exercise a crowded pack.
