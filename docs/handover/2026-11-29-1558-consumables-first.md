## 2026-11-29: Consumables before devices for the same immediate need (#1558)

### What was done

One switch, `item_use_consumables_first`, compiled 0 and **shipped 1** in
`harness/pborg.yaml`. Each cure chain the issue covers is now a tagged list
run by `borg_item_use::try_in_order`. Every option is a `Consumable` (a
potion or mushroom), a `Device` (a staff or rod) or `Other` (a spell, an
activation, or the Potion of Healing as the HP reserve). `use_order` moves
every device written before the chain's last consumable to just after it,
keeping the devices in order. Nothing else moves. With the switch at 0 the
order is exactly as written, so play is unchanged.

| chain | before | with the switch |
|---|---|---|
| `borg_recover` costly stun | Staff of Curing, Rods of Curing and Healing, then CCW | CCW first |
| `borg_recover` costly cuts | CLW staff, Staff of Curing, rods, heal activations, CCW | activations, CCW, then the staffs and rods |
| `borg_recover` costly blindness | ... CLW potion, **CLW staff**, CSW, CCW, Staff/Rod of Curing | the CLW staff after CCW |
| `borg_recover` heal damage (the second effect) | Rod of Healing, CSW, CCW, activation | CSW, CCW, the rod, the activation |
| `borg_caution` blindness | ... CLW potion, **CLW staff**, CSW, CCW, Staffs of Healing and Curing, !Healing | the CLW staff after CCW; !Healing stays last |
| `borg_caution` poison | spells, !Neutralize, activations, **Staff of Curing**, the mushrooms, CCW, spells, Staff of Healing | the Staff of Curing after CCW |

The device stays the fallback. A consumable that is absent, unusable, or held
back by a stock floor (`borg_quaff_crit` keeps `item_use_ccw_min_stock`)
returns false, and the chain goes on to the device. None of these chains reads
a scroll, so the blind or confused scroll case of the issue never arises in
them.

Left out on purpose: the combat and emergency heals (`borg_heal`, the Recall
wait, the questor heal). There a Rod of Healing and a wound potion do not meet
the same need, because the chains pick by heal size under danger. The cheap
cure chains (activations and spells only, no staff or rod) and the confusion
chains were left alone too, since they already try their consumables first.

### How it was checked

- `cargo test --release -p borg-core` (1148 pass). New tests:
  `consumables_first_orders_the_cure_chains` (each chain's tag list in both
  modes) and `consumables_first_keeps_the_device_fallback`.
- `cargo fmt --check -p borg-reborn-rs`, clippy, the workspace tests and
  `check-param-citations.py` pass.
- **Smoke on the shipped core with the switch at 1: 4/4 runs identical to
  `smoke-borg-rs`**, so no reference is re-recorded.

**Not checked:** no native game puts the Borg in one of these states with
both a consumable and a device. A synthetic build cannot start hurt
(`synthetic-build.c` sets `chp = mhp`, the `observed` HP is only validated),
and none starts blind, stunned or poisoned. The chains are unit-tested only
through their tag lists. Nothing measures that the change pays (RULES 14): it
is a hypothesis.

### For the owner

- Whether the heal activations (`Other`) should also count as devices. The
  issue names staffs and rods, so they keep their places here.
- The Potion of Healing is treated as a reserve, not as a cure to spend before
  a staff. Say if it should move too.
- #1557 (PR #1565) is the stocking rule, and #1556 is the pack-space rule.
