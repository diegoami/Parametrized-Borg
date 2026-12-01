# #1693 Native tests for the Recall horde predicate

The native fixture calls `horde_wait` once per case with a pending Recall,
seven nearby awake monsters and the ordinary Recall restriction inactive.
Test-only probes collect the same estimate's candidate scores, accepted
horde hits, ranking winner and scored Fire Ball aims. The positive cases
cover the winning and non-winning ball, both cones, both Druid blasts,
the Dispel Undead scroll and Whirlwind. The other cases require a useful
Mass Sleep, a rejected two-hit Fire Ball aim alongside an accepted
one-hit aim, and a Dispel Evil that scores against a monster outside
the horde. The fixtures run in the engine fixture job with
`BORG_TEST_FEATURES=test-horde-wait`.

The fixture uses the Borg's constructed observations and Angband's live
race, item and class records. It tests decision scoring and leaves the
playback and population checks to the existing smoke and Zoo suites.
