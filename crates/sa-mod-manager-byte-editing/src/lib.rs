//! What any bytes hold and how they are changed, whether they come from a file or from a
//! running program. Nothing here knows a game, a save or a window: the byte pages, the
//! templates and the live memory of the manager all stand on this.

pub mod block_textures;
pub mod checksum_rule;
pub mod comparison;
pub mod digest;
pub mod document;
pub mod inner_files;
pub mod inspector;
pub mod laid_key;
pub mod listing;
pub mod patch_files;
pub mod pixels;
pub mod marks;
pub mod records;
pub mod search;
pub mod source;
pub mod survey;
pub mod text_table;
pub mod transforms;
pub mod values;
