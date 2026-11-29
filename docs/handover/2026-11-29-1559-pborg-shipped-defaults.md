## 2026-11-29: Use the shipped PBorg settings when pborg.yaml is missing (#1559)

The Rust binary embeds `harness/pborg.yaml` and the shipped scary-monster
list, and includes both in the build identity. A missing settings file
now selects borg-rs with the shipped profile. Earlier builds selected
reborn in the same case. The loader warns once when it uses the embedded
profile. The shipped list is used if that profile selects it and no
on-disk copy is present.

The review found that the first version failed in the recorder's empty
user directory. The native regression now compares shipped play with an
empty user directory and with only the YAML removed, and checks the
warning with an explicit borg-rs selector. Linux and macOS repeat this
comparison before packaging.

The task awaits CI and owner acceptance before integration into Track P.
