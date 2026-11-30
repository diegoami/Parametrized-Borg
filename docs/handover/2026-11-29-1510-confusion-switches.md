## 2026-11-29: The confusion cure switches ship on (#837, #1510)

The owner asked why `caution_confused_clw_cure` was 0 and then said "set it to
one, things have changed, and activate everything and let us ship all active".
Asked how wide that was, the owner chose the confusion group plus the six ware
switches: not every off switch (39 on/off switches still ship 0 on purpose,
among them paired alternatives and experiments).

### What was done

`harness/pborg.yaml` now ships `caution_confused_clw_cure` 1 and
`caution_confused_cure_before_walk` 1, next to the six ware switches of #1519.
No code changed.

- `caution_confused_clw_cure` (#837): a Potion of Cure Light Wounds is a
  confusion cure (`TIMED_DEC:CONFUSED` 20, `object.txt`), after Clear Mind and
  the Serious and Critical Wounds potions. With `item_use_cure_light_staff` on
  (#1510) the Staff of Cure Light Wounds is a confusion cure in the same
  chains, under the same switch.
- `caution_confused_cure_before_walk` 1: a confused Borg that carries a cure
  does not start a Desperate for Stairs walk, since 75% of a confused Borg's
  steps go astray. The cure is what the chain would use, and #1519's review
  made the staff count only if it would fire at the confused device skill.
  (2 would forbid the walk whether or not a cure is carried; not chosen.)

### How it was checked

The smoke suite on the shipped core is identical to `smoke-borg-rs` (4/4;
its games do not meet a confused Borg, so no reference is re-recorded). The
workspace tests and CI's engine fixture list (the 27 test-build runs) pass.

### What is left, and owner decisions

- No zoo measurement of either switch, nor of the six wares (RULES 14, 20):
  the owner shipped them before one. The #837 deaths (borg-zoo#566: a Mage and
  a Necromancer at a grey mushroom patch, a Mage at a kobold shaman) are the
  cases to replay.
- The remaining 39 off switches were not touched.
