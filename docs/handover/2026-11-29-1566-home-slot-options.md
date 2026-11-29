## 2026-11-29 — Enable Home slot borrowing and depth shifting (#1566)

The shipped Track P profile sets both options to 1 at the owner's request.
Home ranking can retain an existing stack in the other group's spare slots.
Purchases and deposits still use each group's own capacity.

The depth step is the number of levels per slot transferred from gear to
supplies. With the compiled 16 gear slots, 8 supply slots, DL30 start, and
12-slot supply cap, a step of 1 transfers four slots by DL34.

| Maximum depth | Gear | Supplies |
|---|---:|---:|
| DL30 or shallower | 16 | 8 |
| DL31 | 15 | 9 |
| DL32 | 14 | 10 |
| DL33 | 13 | 11 |
| DL34 or deeper | 12 | 12 |

The native town fixture covers a strict one-slot supply budget and the
shipped borrowing behavior. Whether new deposits should use borrowed slots
remains an open design question. [#1442](https://github.com/diegoami/borg-reborn-rs/issues/1442)
tracks related group-capacity checks.
