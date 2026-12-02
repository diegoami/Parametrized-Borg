## 2026-12-02: Walk away from never-moving monsters the list does not name (#1703)

P8, as a fix of the death D-2fc301a6 (Gnome Druid 1954553879, a brown mold,
borg-zoo run 46866994157; owner, 2026-12-02; RULES 28).

## Done

- `harness/scary_monsters.txt`: the brown, green, disenchanter and hairy
  molds are `ranged` entries. The block's own rule ("never-moving monsters to
  DL12 whose blows do more than damage") named no mold. With #1147's
  `caution_walk_away_immobile` (shipped 1), these entries are walk-away
  monsters.
- `caution_walk_away_unlisted` (new, shipped 1; RULES 28): `walk_away_listed`
  also accepts a monster that never moves and has a blow worse than plain
  damage (#713's `annoying_effect`) the Borg is not protected from (#852's
  `effect_protection`). No list entry is needed: red, shimmering and death
  molds, the blue, green and spotted jellies' elemental touches, and any never-mover we
  never wrote down are covered. A grey or yellow mold (`SPORE:HURT` only) stays
  a target. A brown mold stops being a walk-away monster once the Borg
  resists confusion. The earlier play is `0` in
  `harness/pborg-legacy-defaults.yaml` together with the scary list before
  #1703 (sha256 `f35bfc49...`): the four mold entries stay active at `0`.
- Review of #1704 (finding P2): a list entry used to make a walk-away
  monster whatever the Borg's protections. Now `walk_away_class` checks
  #852's `not_protected_from_all` for list entries too, so a brown mold is
  fought again with confusion resistance. This also applies to the entries
  that were there before (a grey mushroom patch with rConf is fought).
  `shipped_list_molds_and_protection` tests it with the shipped list.
- `harness/worlds/allmolds-x8.txt`: a world where all nine molds are favoured
  8x, for the zoo (RULES 20/21). `molds-x8` (#1022) favours the grey mold
  alone.

## Found

- The Druid's 500 game turns beside the mold: brown mold matched #867's hold
  (an immobile, non-unique monster with a `CONFUSE` blow), so the confusion
  cure waited and the Borg attacked a 63-HP mold with a 1d4 dagger.
  `may_move_away` refuses every step while confused. Only #1147's walk-away
  step moves a confused Borg away, and it needed a list entry.
- #867's hold checks that an attack exists, not that it can kill soon. Its
  reasoning is the grey mushroom patch's 2 HP. With the molds now walk-away
  monsters, the hold no longer decides there, but it still applies to any
  unlisted confuser the Borg resists nothing against and cannot step away
  from (cornered).

- One counterfactual rerun of the D-2fc301a6 game (this commit, the
  dossier's settings and its retained scary list `f35bfc49...`, which has no
  mold; `rerun-death.py --any-build`). So only `caution_walk_away_unlisted`
  differs. It plays the same until turn 72,830, where the Borg no longer
  flows toward the mold's reach, never stands next to it, and lives to the
  100,000-turn cap at CL7. A named case, not a measurement.
- The smoke suite plays the same 4 games as `smoke-borg-rs` (no mold met),
  so the reference is unchanged.

## Left, and for the owner

- Not measured (RULES 14). The zoo request (allmolds-x8 with higher-level
  saved characters, and the RULES 21 pilot in that world and the normal world)
  is linked from #1703.
- The unlisted rule also makes the elemental jellies, which never move
  (blue, green and spotted jelly), walk-away monsters. They were
  XP targets. The zoo should show whether that costs progress.
- #867's hold could require a quick kill (a few blows), so a big confuser is
  never fought confused. Not done here.
