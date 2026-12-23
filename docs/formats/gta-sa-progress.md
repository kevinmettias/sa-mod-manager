# GTA San Andreas progress checklist (GTA SA true 100%)

Evidence for `packages/gta-sa/progress.toml`. The save layout is described in
`packages/gta-sa/save-layout.toml`; this page records what each category reads
and what still needs measurement. No real save or game file is committed.

## Current mappings and their evidence

| Category | Items | Current state source | Evidence |
|---|---|---|---|
| Gang tags | 100 | `tags` array byte: `255` = not sprayed, otherwise sprayed | Verified on the owner's save and the `progress_fixture.b` fixture (3/100 done). |
| Unique stunt jumps | 70 | `stunt_jump` records, `completed` field | Verified on the owner's save and the fixture (2/70 done). |
| Snapshots | 50 | `stats.int[111]` (stat 231) | GTAMods Saves (GTA SA), Block 16: the 223 int stats start at SCM stat ID 120, so index = ID − 120. Sanny Builder's SA stat table gives 231 = "Snapshots taken" (232 = "Total snapshots"); 231 − 120 = 111. The owner's 2026-12-16 save reads `0` at 149 (stat 269) and `50` at 112 (stat 232, total snapshots), confirming why the old index was wrong. Still needs the pickup-diff confirmation. |
| Horseshoes | 50 | `stats.int[121]` (stat 241) | Same source: 241 = "Horseshoes collected" (242 = total), 241 − 120 = 121. The old index 159 is stat 279 and reads `0`. Still needs the pickup-diff confirmation. |
| Oysters | 50 | `stats.int[123]` (stat 243) | Same source: 243 = "Oysters collected" (244 = total), 243 − 120 = 123. On the owner's 2026-12-16 save index 123 reads `11`, matching the collected oysters, while index 124 reads `50` (stat 244, total oysters). Still needs the pickup-diff confirmation. |
| Game completion percentage | — | `stats.float[0]` (stat 0) | Sanny Builder SA stats: stat 0 is "Progress made" (float stats 0-81 map directly to stat IDs; GTAMods Block 16 lays out 82 floats at +0x000 followed by integer stats from stat ID 120). This is the game's own progress figure used as `game_percent`. |

## Save pairs needed from the owner

For each of snapshots, horseshoes and oysters: save, collect one known pickup
of that kind, save. Use a second different pickup for confirmation. The
resulting `saves raw --diff` before/after pair records the exact stat index and
increment, which becomes the cited source in this page before
`packages/gta-sa/progress.toml` is changed.

For the additional true-100% categories, the source should be the game's stat
list, the owner's `main.scm` increments, or a measured save pair around one
known in-game change. An index without a source or a measured diff is not
recorded.

## Candidate mappings for remaining true-100% categories

The Sanny Builder SA statistics table
(<https://docs.sannybuilder.com/scm-documentation/sa/stats>) lists these
integer stats; subtracting 120 gives the `stats.int` index used by
`save-layout.toml`:

| Stat ID | Sanny name | Save field | Status |
|---|---|---|---|
| 144 / 145 | Unique Jumps found / done | `stats.int[24]` / `[25]` | Cross-check only; the save also has the per-jump `stunt_jump` array already used. |
| 147 / 148 | Missions passed / Total number of missions in game | `stats.int[27]` / `[28]` | Candidate for a missions count category; the total is a save field, while `progress.toml` currently supports a static item count, so it needs a sourced fixed total or a layout/schema change. |
| 168 | Rampages passed | `stats.int[48]` | Candidate count; total count still needs a source. |
| 174 | Shooting range levels passed | `stats.int[54]` | Candidate for schools; total level count still needs a source. |
| 234 | Territories taken over | `stats.int[114]` | Candidate count; no fixed total is cited yet. |
| 321 / 322 | Hidden Packages found / Tags sprayed | `stats.int[201]` / `[202]` | Cross-check for tags (the per-tag array is used); hidden-package total still needs a source. |

These are documented stat mappings, not yet package checklist entries: the
player's saves must confirm the values against real game progress (and the
races, schools, territories and assets categories need per-item or fixed-total
sources before being added).

The GTA SA save also carries `pickup` records (620 × 32 bytes, including
`model`, `type`, `flags` and position) and a 20-entry `pickup.picked_up`
array in `packages/gta-sa/save-layout.toml`. Whether those records map
one-to-one to snapshots, horseshoes and oysters still needs the owner's
save pair; the pickup diff should also record the array index and record
fields, not only the aggregate stat.
