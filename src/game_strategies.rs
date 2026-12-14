//! Adapter strategies: per-game behaviour behind `GameAdapterId` so policy
//! code asks the adapter instead of matching game ids. Placement, overlay
//! recognition, detection vocabulary, save locations/scans/snapshots,
//! adoption, bootstrap checks, runtime logs, content hazards and GTA V DLC
//! guidance live here.
include!("game_strategies_parts/part_01.rs");
include!("game_strategies_parts/part_02.rs");
include!("game_strategies_parts/part_03.rs");
include!("game_strategies_parts/part_04.rs");
