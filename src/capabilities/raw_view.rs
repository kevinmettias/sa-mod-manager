//! The generic raw save view: hex/text rows with category colours, the field
//! tree, search, numeric inspection and diff markup that all read one
//! annotated layout.

mod diff;
mod html;
mod search;
mod style;
mod tree;
#[cfg(test)]
mod tests;

use crate::capabilities::save_layout::annotated::AnnotatedLayout;
use crate::prelude::{AppError, Path, fs};

pub(crate) use self::diff::RawDiff;
pub(crate) use self::search::{NumericInspector, RawSearchHit};
pub(crate) use self::style::RawByteStyle;
pub(crate) use self::tree::RawFieldNode;

const ROW_BYTES: usize = 16;

/// One 16-byte row of the hex and text dump.
#[derive(Clone, Debug)]
pub(crate) struct RawRow
{
    pub offset: usize,
    pub bytes: Vec<u8>,
    pub ascii: String,
    pub utf16: String,
}

/// One built raw view over a save and its annotated layout.
pub(crate) struct RawView
{
    pub(crate) bytes: Vec<u8>,
    pub(crate) annotated: AnnotatedLayout,
    pub(crate) diff: Option<RawDiff>,
    pub(crate) rows: Vec<RawRow>,
    style_map: style::ByteStyleMap,
}

impl RawView
{
    /// Build the raw view for one save.
    pub(crate) fn build(bytes: Vec<u8>, annotated: AnnotatedLayout) -> Self
    {
        let changed = vec![false; bytes.len()];
        let style_map = style::ByteStyleMap::new(bytes.len(), &annotated, changed);
        let rows = build_rows(&bytes);
        return Self {
            bytes,
            annotated,
            diff: None,
            rows,
            style_map,
        };
    }

    /// Build the raw view for one save compared against another.
    pub(crate) fn build_with_diff(
        left_bytes: Vec<u8>,
        left: AnnotatedLayout,
        right_bytes: &[u8],
        right: &AnnotatedLayout,
    ) -> Self
    {
        let diff = diff::compute_diff(&left_bytes, &left, right_bytes, right);
        let changed = diff::changed_flags(&left_bytes, right_bytes);
        let style_map = style::ByteStyleMap::new(left_bytes.len(), &left, changed);
        let rows = build_rows(&left_bytes);
        return Self {
            bytes: left_bytes,
            annotated: left,
            diff: Some(diff),
            rows,
            style_map,
        };
    }

    /// The style of the byte at one offset.
    pub(crate) fn style_at(&self, offset: usize) -> RawByteStyle
    {
        return self.style_map.style_at(offset, &self.annotated);
    }

    /// The nested field tree of the annotated layout.
    pub(crate) fn field_tree(&self) -> Vec<RawFieldNode>
    {
        return tree::field_tree(&self.annotated.fields);
    }

    /// Search by field path, value in stored form or hex byte pattern.
    pub(crate) fn search(&self, query: &str) -> Vec<RawSearchHit>
    {
        return search::search_raw_view(&self.bytes, &self.annotated, query);
    }

    /// Inspect the bytes under the cursor at every common width.
    pub(crate) fn inspect_numeric(&self, offset: usize) -> NumericInspector
    {
        return search::inspect_numeric(&self.bytes, offset);
    }

    /// Render the self-contained HTML raw view page.
    pub(crate) fn html(&self, title: &str) -> String
    {
        return html::render_html(self, title);
    }
}

/// Build the raw view for a save, using a matching package layout or neutral
/// unmapped styling when no package format matches.
pub(crate) fn raw_view_for_save(path: &Path, bytes: &[u8]) -> Result<RawView, AppError>
{
    let annotated = match annotate_with_packages(path, bytes)?
    {
        Some(annotated) => annotated,
        None => empty_layout(bytes),
    };
    return Ok(RawView::build(bytes.to_vec(), annotated));
}

fn empty_layout(bytes: &[u8]) -> AnnotatedLayout
{
    use crate::capabilities::save_layout::annotated::{ByteRange, Endian};
    return AnnotatedLayout {
        format: "raw".to_string(),
        endian: Endian::Little,
        file_size: bytes.len(),
        struct_size: None,
        package: None,
        anchors: Vec::new(),
        fields: Vec::new(),
        arrays: Vec::new(),
        regions: Vec::new(),
        checksum: None,
        unmapped_ranges: vec![ByteRange {
            from: 0,
            to: bytes.len(),
        }],
    };
}

/// Load the package layouts and annotate a save file when a format matches.
pub(crate) fn annotate_with_packages(path: &Path, bytes: &[u8]) -> Result<Option<AnnotatedLayout>, AppError>
{
    let file_name = path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let size = u64::try_from(bytes.len())
        .map_err(|_| AppError::Usage("save file is too large".to_string()))?;
    let roots = crate::capabilities::package_store::platform_package_roots()?;
    let packages = crate::capabilities::package_store::load_packages(&roots)?;
    for record in packages.records()
    {
        let crate::capabilities::package_store::PackageOutcome::Loaded(package) = &record.outcome else
        {
            continue;
        };
        let layout_path = record.directory.join("save-layout.toml");
        if !layout_path.is_file()
        {
            continue;
        }
        let text = fs::read_to_string(&layout_path)
            .map_err(|err| AppError::Usage(format!("read {}: {err}", layout_path.display())))?;
        let layout = crate::capabilities::save_layout::parse_save_layout(&text)
            .map_err(|err| AppError::Usage(format!("package `{}`: {err}", record.id)))?;
        let Some(save_format) = layout.match_file(&file_name, size) else
        {
            continue;
        };
        let mut annotated = save_format
            .interpret(bytes)
            .map_err(|err| AppError::Usage(format!("package `{}`: {err}", record.id)))?;
        annotated.package = Some(crate::capabilities::save_layout::UsedPackage {
            id: record.id.clone(),
            version: package.version.clone(),
            content_identity: package.content_identity.clone(),
        });
        return Ok(Some(annotated));
    }
    return Ok(None);
}

fn build_rows(bytes: &[u8]) -> Vec<RawRow>
{
    let mut rows = Vec::new();
    for (row_index, chunk) in bytes.chunks(ROW_BYTES).enumerate()
    {
        let offset = row_index.saturating_mul(ROW_BYTES);
        let ascii = chunk
            .iter()
            .map(|byte| match byte
            {
                0x20..=0x7E => char::from(*byte),
                _ => '.',
            })
            .collect();
        let utf16 = utf16_text(chunk);
        rows.push(RawRow {
            offset,
            bytes: chunk.to_vec(),
            ascii,
            utf16,
        });
    }
    return rows;
}

fn utf16_text(chunk: &[u8]) -> String
{
    let mut units = Vec::new();
    let (pairs, _) = chunk.as_chunks::<2>();
    for pair in pairs
    {
        units.push(u16::from_le_bytes(*pair));
    }
    let decoded = String::from_utf16_lossy(&units);
    return decoded
        .chars()
        .map(|character| if character.is_control() { '.' } else { character })
        .collect();
}
