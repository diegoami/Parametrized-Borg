## 2026-11-29: Enable Home slot borrowing and depth shifting (#1566)

The shipped Track P profile sets both options to 1 at the owner's request.
Gear and supplies can borrow unused slots, and the supply budget gains one
slot per level of max depth past DL30, up to 12. The compiled defaults are 0.

[#1442](https://github.com/diegoami/borg-reborn-rs/issues/1442) tracks the
separate group-capacity checks for purchases and deposits.
