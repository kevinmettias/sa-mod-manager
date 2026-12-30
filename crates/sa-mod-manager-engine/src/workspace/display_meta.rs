use crate::prelude::*;

mod store;
mod effective;
mod local_record;
mod readme_excerpt;
mod line_shape;
mod backfill;

pub use self::store::{are_names_outdated, read_display_meta};
pub(crate) use self::store::{display_meta_path, write_display_meta};
use self::store::write_renewed_display_meta;
pub use self::effective::{effective_display, list_display};
pub(crate) use self::local_record::{local_record, record_from_texts};
use self::readme_excerpt::{first_readme_title, first_readme_paragraph, is_title_mod_id_match};
use self::line_shape::{is_readme_title_shaped, is_instruction_first, is_instruction_shaped, is_mojibake_shaped, is_prose_shaped};
pub use self::backfill::{DisplayBackfillReport, backfill_display_metadata};

/// How much fetched prose is kept for a summary and for a description.
const SUMMARY_CHARS: usize = 180;
const DESCRIPTION_CHARS: usize = 4000;

#[cfg(test)]
mod tests;
