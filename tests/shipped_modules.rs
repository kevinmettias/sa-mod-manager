//! The packages' shipped WebAssembly modules, asked through the plugin host as
//! the program asks them. The fixtures use the games' real file framing with
//! made-up contents.

#[path = "shipped_modules/install.rs"]
mod install;
#[path = "shipped_modules/encrypted_saves.rs"]
mod encrypted_saves;
#[path = "shipped_modules/map_images.rs"]
mod map_images;
#[path = "shipped_modules/marker_positions.rs"]
mod marker_positions;
#[path = "shipped_modules/radar_tiles.rs"]
mod radar_tiles;
#[path = "shipped_modules/remastered_map.rs"]
mod remastered_map;
