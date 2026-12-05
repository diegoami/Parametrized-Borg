# #1649 Compile the shipped PBorg profile

The registry and core settings table now start from the shipped profile. Class
defaults are sparse so an absent class entry still allows a race override.
The parity tests compare the production parsers with the runtime profile for
every parameter and class and all common core settings.

The engine-free decision unit tests use the historical constants when there
is no initialized profile. This keeps the standalone test binary linkable,
since it does not contain Angband engine symbols. Engine-backed checks use
the production defaults. The old smoke baseline remains explicit in the
harness with `BORG_CORE_OVERRIDES=off`. Town plan step replay still uses the
effective knowledge weight stored in each record.

Review with #1651, which provides the file layering and the opt-out used by
the legacy harness profile.

Review follow-up: the archived town Phase Door and wild-cat fixtures stage
the recorded settings with explicit historical defaults for missing keys.
Their saves, run inputs and outcome assertions stay pinned to the original
evidence. The branch includes the Recall fixture already merged in #1698.

The re-review caught a second use of the old defaults in preparedness
diagnostics. Fixed C messages now compare the active requirement with the
legacy common threshold they describe. Other thresholds use the formatted
reason, so a one-teleport gate reports `teleports: 0 < 1`.
