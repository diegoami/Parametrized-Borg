## 2026-12-01 documentation audit of the player and contributor guides (#1687)

At `e1ce7490`, `track-p` contained 3,520 tracked Markdown files. Of these,
2,574 were in `docs/deaths/` and 398 in `docs/handover/`. They record past
runs and decisions. Their age tells us little about today's instructions.

A scan of the root Markdown files, top-level docs, architecture, player
and contributor guides, harness and tool guides, and package README
found all 454 relative file references in those 49 pages resolved.
This count covers file paths, excluding fragments and external URLs.

The content review focused on 17 entry points and operational guides:
the root README, AGENTS, RULES, PLAN, docs index, play guide, six
contributor pages, architecture index and roadmap, release guide,
harness README and tools README. Thirteen had confirmed stale or
overbroad instructions. The root README and docs index also received
navigation edits. The contributor pages on changing play and measuring
with the zoo already matched the workflows checked.

| Area | Evidence and correction |
| --- | --- |
| Play and packaging | The guide linked to a copy absent on main. The release guide gave CBorg’s file as PBorg’s settings. The package script stages both files and the guide. The alpha release is a draft with Linux, Windows and source archives. |
| Development | The vendored core pin differs from the reference checkout pin. R tasks use the R integration branch. Green CI alone does not authorize a merge. |
| Debugging | The harness skips death export for synthetic depth starts and accepts a bounded character record. The resolved-settings receipt records class differences from defaults. |
| Planning and reference material | P6 was promoted in #822, P7 folded into P8, and the R ledger records R4 and R4.5 acceptance and R5 in progress. The strategy and design documents live under docs/. |

The PR updates the two audience guides in place. Historical evidence,
upstream manuals and individual strategy and calibration claims were
outside the content review. No gameplay or release action was requested.

Review follow-up corrected the active settings path in rule 20 and the P9 gate,
checked R status against its branch at `d74c8a98`, and dated the S0 draft contents.
