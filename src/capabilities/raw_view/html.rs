//! Self-contained HTML rendering for the raw view: colours, field tree,
//! search and diff markup with inline CSS and JavaScript and no network.

use std::fmt::Write as _;
use crate::capabilities::save_layout::annotated::AnnotatedField;
use super::diff::RawDiff;
use super::search::stored_value_texts;
use super::style::{RawByteStyle, category_color, css_color, path_depth, shade_color};
use super::tree::RawFieldNode;
use super::{RawRow, RawView};

const STYLE_SHEET: &str = r"
:root { color-scheme: light; }
body { font-family: ui-monospace, Consolas, monospace; margin: 16px; background: #f6f6f4; color: #181818; }
h1 { font-size: 18px; }
h2 { font-size: 14px; margin: 12px 0 6px; }
#summary { margin-bottom: 10px; }
#controls { margin: 8px 0; display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
#controls input { min-width: 280px; padding: 4px 6px; }
button { padding: 3px 8px; cursor: pointer; }
.layout { display: flex; gap: 16px; align-items: flex-start; flex-wrap: wrap; }
#fields-panel { flex: 0 0 360px; max-height: 80vh; overflow: auto; background: #ffffff; border: 1px solid #d8d8d4; padding: 8px; }
#raw-panel { flex: 1 1 640px; max-height: 80vh; overflow: auto; background: #ffffff; border: 1px solid #d8d8d4; padding: 8px; }
ul.tree { list-style: none; padding-left: 14px; margin: 2px 0; }
ul.tree li { margin: 1px 0; }
.fh { padding: 1px 4px; border-radius: 2px; cursor: pointer; display: inline-block; }
.fh:hover { outline: 2px solid #333; }
.fh.selected { outline: 3px solid #111; }
.meta { color: #555; font-size: 11px; margin-left: 6px; }
.node { color: #333; font-weight: 600; }
.row { white-space: nowrap; line-height: 1.55; }
.off { color: #777; display: inline-block; width: 72px; }
.b { display: inline-block; width: 18px; text-align: center; border-radius: 2px; cursor: pointer; }
.b.u { background: #dddddd; color: #444; }
.b.c { box-shadow: inset 0 0 0 2px #b00020; }
.b.v { box-shadow: inset 0 -2px 0 #7a5c00; }
.b.d { outline: 1px dashed #c00000; }
.b.sel { outline: 2px solid #111; }
.hex { display: inline-block; width: 330px; }
.txt { display: inline-block; white-space: pre; color: #333; width: 150px; border-left: 1px solid #ddd; padding-left: 8px; }
body.text-utf16 .ascii { display: none; }
body:not(.text-utf16) .utf16 { display: none; }
#diff { background: #fff8e1; border: 1px solid #e0c070; padding: 8px; margin: 8px 0; }
.diff-field, .diff-unmapped, .diff-range { display: block; margin: 1px 0; }
#tooltip { position: fixed; pointer-events: none; background: #111; color: #fff; padding: 6px 8px; border-radius: 4px; max-width: 460px; font-size: 12px; z-index: 10; white-space: pre-wrap; }
#inspector { background: #ffffff; border: 1px solid #d8d8d4; padding: 6px; margin-top: 8px; font-size: 12px; white-space: pre-wrap; }
#search-results { font-size: 12px; }
.hit { cursor: pointer; text-decoration: underline; margin-right: 8px; }
";

const SCRIPT: &str = r#"
(function () {
  var data = JSON.parse(document.getElementById('raw-data').textContent);
  var bytes = new Uint8Array(data.bytes_hex.length / 2);
  for (var i = 0; i < bytes.length; i++) {
    bytes[i] = parseInt(data.bytes_hex.substr(i * 2, 2), 16);
  }
  var tooltip = document.getElementById('tooltip');
  var inspector = document.getElementById('inspector');
  function fieldAt(offset) {
    var best = null;
    for (var i = 0; i < data.fields.length; i++) {
      var f = data.fields[i];
      if (offset >= f.offset && offset < f.offset + f.length) {
        if (!best || f.depth > best.depth) { best = f; }
      }
    }
    return best;
  }
  function showInspector(offset) {
    if (offset < 0 || offset >= bytes.length) { inspector.textContent = ''; return; }
    var view = new DataView(bytes.buffer);
    var parts = ['offset ' + offset.toString(16)];
    parts.push('u8=' + bytes[offset]);
    parts.push('i8=' + view.getInt8(offset));
    if (offset + 2 <= bytes.length) {
      parts.push('u16le=' + view.getUint16(offset, true) + ' i16le=' + view.getInt16(offset, true));
      parts.push('u16be=' + view.getUint16(offset, false) + ' i16be=' + view.getInt16(offset, false));
    }
    if (offset + 4 <= bytes.length) {
      parts.push('u32le=' + view.getUint32(offset, true) + ' i32le=' + view.getInt32(offset, true) + ' f32le=' + view.getFloat32(offset, true));
      parts.push('u32be=' + view.getUint32(offset, false) + ' i32be=' + view.getInt32(offset, false) + ' f32be=' + view.getFloat32(offset, false));
    }
    inspector.textContent = parts.join('\n');
  }
  function byteOffset(target) {
    var row = target.closest('.row');
    if (!row) { return -1; }
    var cells = Array.prototype.slice.call(row.querySelectorAll('.hex .b'));
    var index = cells.indexOf(target);
    if (index < 0) { return -1; }
    return parseInt(row.getAttribute('data-offset'), 10) + index;
  }
  function selectField(path) {
    var spans = document.querySelectorAll('[data-field]');
    for (var i = 0; i < spans.length; i++) {
      spans[i].classList.toggle('selected', spans[i].getAttribute('data-field') === path);
    }
    var cells = document.querySelectorAll('.b.sel');
    for (var j = 0; j < cells.length; j++) { cells[j].classList.remove('sel'); }
    if (!path) { return; }
    var field = null;
    for (var k = 0; k < data.fields.length; k++) {
      if (data.fields[k].path === path) { field = data.fields[k]; break; }
    }
    if (!field) { return; }
    var rows = document.querySelectorAll('.row');
    for (var r = 0; r < rows.length; r++) {
      var base = parseInt(rows[r].getAttribute('data-offset'), 10);
      var rowCells = rows[r].querySelectorAll('.hex .b');
      for (var c = 0; c < rowCells.length; c++) {
        var offset = base + c;
        if (offset >= field.offset && offset < field.offset + field.length) {
          rowCells[c].classList.add('sel');
        }
      }
    }
  }
  document.addEventListener('mousemove', function (event) {
    var target = event.target;
    if (!target.classList || !target.classList.contains('b')) {
      tooltip.hidden = true;
      return;
    }
    var offset = byteOffset(target);
    var field = fieldAt(offset);
    showInspector(offset);
    if (!field) {
      tooltip.textContent = 'offset ' + offset.toString(16) + '\nunmapped';
    } else {
      tooltip.textContent = field.path + '\noffset ' + field.offset.toString(16) + ' length ' + field.length +
        '\ntype ' + field.type + '\nvalue ' + field.value + '\ndescription ' + field.description + '\nconfidence ' + field.confidence;
    }
    tooltip.style.left = (event.clientX + 14) + 'px';
    tooltip.style.top = (event.clientY + 14) + 'px';
    tooltip.hidden = false;
  });
  document.addEventListener('click', function (event) {
    var target = event.target;
    if (!target.classList) { return; }
    if (target.classList.contains('b')) {
      var offset = byteOffset(target);
      var field = fieldAt(offset);
      selectField(field ? field.path : null);
      showInspector(offset);
      return;
    }
    if (target.classList.contains('fh')) {
      selectField(target.getAttribute('data-field'));
      var field = fieldAt(parseInt(target.getAttribute('data-offset'), 10));
      if (field) { showInspector(field.offset); }
    }
  });
  var asciiButton = document.getElementById('ascii-button');
  var utf16Button = document.getElementById('utf16-button');
  if (asciiButton) { asciiButton.addEventListener('click', function () { document.body.classList.remove('text-utf16'); }); }
  if (utf16Button) { utf16Button.addEventListener('click', function () { document.body.classList.add('text-utf16'); }); }
  function hexPattern(query) {
    var compact = query.replace(/\s+/g, '');
    if (compact.indexOf('0x') === 0) { compact = compact.substr(2); }
    if (compact.length < 2 || compact.length % 2 !== 0 || !/^[0-9a-fA-F]+$/.test(compact)) { return null; }
    var out = [];
    for (var i = 0; i < compact.length; i += 2) { out.push(parseInt(compact.substr(i, 2), 16)); }
    return out;
  }
  var searchInput = document.getElementById('search');
  var results = document.getElementById('search-results');
  if (searchInput) {
    searchInput.addEventListener('input', function () {
      var query = searchInput.value.trim().toLowerCase();
      results.textContent = '';
      if (!query) { return; }
      function addHit(label, offset) {
        var item = document.createElement('span');
        item.className = 'hit';
        item.textContent = label;
        item.addEventListener('click', function () {
          var row = document.querySelector('.row[data-offset="' + (Math.floor(offset / 16) * 16) + '"]');
          if (row) { row.scrollIntoView({ block: 'center' }); }
        });
        results.appendChild(item);
      }
      for (var i = 0; i < data.fields.length; i++) {
        var field = data.fields[i];
        if (field.path.toLowerCase().indexOf(query) >= 0) {
          addHit('path ' + field.path, field.offset);
        } else if (String(field.value).toLowerCase().indexOf(query) >= 0 || String(field.stored).toLowerCase().indexOf(query) >= 0) {
          addHit('value ' + field.path, field.offset);
        }
      }
      var pattern = hexPattern(searchInput.value.trim());
      if (pattern && pattern.length > 0) {
        for (var start = 0; start + pattern.length <= bytes.length; start++) {
          var matched = true;
          for (var j = 0; j < pattern.length; j++) {
            if (bytes[start + j] !== pattern[j]) { matched = false; break; }
          }
          if (matched) { addHit('bytes@' + start.toString(16), start); }
        }
      }
    });
  }
})();
"#;

/// Text that a page shows as it is, inside an element or an attribute.
pub(crate) fn escape_html(text: &str) -> String
{
    let mut out = String::with_capacity(text.len());
    for character in text.chars()
    {
        match character
        {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    return out;
}

fn hex_color(color: (u8, u8, u8)) -> String
{
    return format!("#{:02x}{:02x}{:02x}", color.0, color.1, color.2);
}

fn display_value(value: &serde_json::Value) -> String
{
    return match value
    {
        serde_json::Value::String(text) => text.clone(),
        other => other.to_string(),
    };
}

fn rule_title(field: &AnnotatedField) -> String
{
    return format!(
        "{} | type {} | value {} | {} | confidence {:?}",
        field.path,
        field.kind.name(),
        display_value(&field.value),
        field.description,
        field.confidence
    );
}

/// Render one self-contained HTML page for this raw view.
pub(crate) fn render_html(view: &RawView, title: &str) -> String
{
    let mut out = String::new();
    let _ = writeln!(out, "<!doctype html>");
    let _ = writeln!(out, "<html lang=\"en\"><head><meta charset=\"utf-8\">");
    let _ = writeln!(out, "<title>{}</title>", escape_html(title));
    let _ = writeln!(out, "<style>{STYLE_SHEET}</style></head><body>");
    let _ = writeln!(out, "<h1>{}</h1>", escape_html(title));
    render_summary(view, &mut out);
    let _ = writeln!(
        out,
        "<div id=\"controls\"><input id=\"search\" placeholder=\"search path, stored value or hex bytes\"> <button id=\"ascii-button\">ASCII</button> <button id=\"utf16-button\">UTF-16</button><div id=\"search-results\"></div></div>"
    );
    if let Some(diff) = &view.diff
    {
        render_diff(diff, &mut out);
    }
    let tree = view.field_tree();
    let _ = writeln!(out, "<div class=\"layout\"><div id=\"fields-panel\"><h2>Fields</h2>");
    render_tree(&tree, &view.annotated.fields, &mut out);
    let _ = writeln!(out, "</div><div id=\"raw-panel\"><h2>Raw bytes</h2><div id=\"hex\">");
    for row in &view.rows
    {
        render_row(view, row, &mut out);
    }
    let _ = writeln!(out, "</div></div></div>");
    let _ = writeln!(out, "<div id=\"tooltip\" hidden></div><div id=\"inspector\"></div>");
    render_data_script(view, &mut out);
    let _ = writeln!(out, "<script>{SCRIPT}</script></body></html>");
    return out;
}

fn render_summary(view: &RawView, out: &mut String)
{
    let _ = write!(
        out,
        "<div id=\"summary\">format {}; {} byte(s); endian {:?}",
        escape_html(&view.annotated.format),
        view.bytes.len(),
        view.annotated.endian
    );
    if let Some(package) = &view.annotated.package
    {
        let _ = write!(
            out,
            "; package {} {} {}",
            escape_html(&package.id),
            escape_html(&package.version),
            escape_html(&package.content_identity)
        );
    }
    if let Some(checksum) = &view.annotated.checksum
    {
        let _ = write!(
            out,
            "; checksum {} {:#010x} ({}) covers {:#x}..{:#x} store {:#x}..{:#x}",
            escape_html(&checksum.algorithm),
            checksum.stored,
            if checksum.verified { "ok" } else { "mismatch" },
            checksum.covers.from,
            checksum.covers.to,
            checksum.store.from,
            checksum.store.to
        );
    }
    let _ = writeln!(out, "</div>");
}

fn render_diff(diff: &RawDiff, out: &mut String)
{
    let _ = writeln!(out, "<div id=\"diff\"><h2>Diff</h2>");
    let _ = writeln!(
        out,
        "<div>left {} byte(s), right {} byte(s)</div>",
        diff.left_len, diff.right_len
    );
    for range in &diff.changed_ranges
    {
        let _ = writeln!(
            out,
            "<span class=\"diff-range\">{:#x}..{:#x}</span>",
            range.from, range.to
        );
    }
    if diff.changed_fields.is_empty()
    {
        let _ = writeln!(out, "<div class=\"diff-field\">no field changed</div>");
    }
    for field in &diff.changed_fields
    {
        let left = field.left.as_ref().map_or_else(|| "(absent)".to_string(), display_value);
        let right = field.right.as_ref().map_or_else(|| "(absent)".to_string(), display_value);
        let _ = writeln!(
            out,
            "<span class=\"diff-field\" data-category=\"{}\">{:#x}..{:#x} {}: {} -> {}</span>",
            escape_html(&field.category),
            field.offset,
            field.offset.saturating_add(field.length),
            escape_html(&field.path),
            escape_html(&left),
            escape_html(&right)
        );
    }
    if diff.changed_unmapped_ranges.is_empty()
    {
        let _ = writeln!(out, "<div class=\"diff-unmapped\">no changed unmapped range</div>");
    }
    for range in &diff.changed_unmapped_ranges
    {
        let _ = writeln!(
            out,
            "<span class=\"diff-unmapped\">changed unmapped {:#x}..{:#x}</span>",
            range.from, range.to
        );
    }
    let _ = writeln!(out, "</div>");
}

fn render_tree(nodes: &[RawFieldNode], fields: &[AnnotatedField], out: &mut String)
{
    let _ = writeln!(out, "<ul class=\"tree\">");
    for node in nodes
    {
        let _ = write!(out, "<li>");
        if let Some(index) = node.field_index
        {
            if let Some(field) = fields.get(index)
            {
                let depth = path_depth(&field.path);
                let base = category_color(&field.category);
                let color = shade_color(base, depth);
                let _ = write!(
                    out,
                    "<span class=\"fh\" data-field=\"{}\" data-offset=\"{}\" data-length=\"{}\" data-category=\"{}\" style=\"border-left:4px solid {};background:{};\" title=\"{}\">{}</span> <span class=\"meta\">{} = {}</span>",
                    escape_html(&field.path),
                    field.offset,
                    field.length,
                    escape_html(&field.category),
                    css_color(color),
                    css_color(base),
                    escape_html(&rule_title(field)),
                    escape_html(&field.path),
                    field.kind.name(),
                    escape_html(&display_value(&field.value))
                );
            }
        }
        else
        {
            let _ = write!(out, "<span class=\"node\">{}</span>", escape_html(&node.label));
        }
        if !node.children.is_empty()
        {
            render_tree(&node.children, fields, out);
        }
        let _ = writeln!(out, "</li>");
    }
    let _ = writeln!(out, "</ul>");
}

fn style_classes(style: &RawByteStyle) -> String
{
    let mut classes = String::from("b");
    if !style.mapped
    {
        classes.push_str(" u");
    }
    if style.checksum.store
    {
        classes.push_str(" c");
    }
    if style.checksum.covered
    {
        classes.push_str(" v");
    }
    if style.changed
    {
        classes.push_str(" d");
    }
    return classes;
}

fn render_row(view: &RawView, row: &RawRow, out: &mut String)
{
    let _ = write!(
        out,
        "<div class=\"row\" data-offset=\"{}\"><span class=\"off\">{:08x}</span><span class=\"hex\">",
        row.offset, row.offset
    );
    for (index, byte) in row.bytes.iter().enumerate()
    {
        let offset = row.offset.saturating_add(index);
        let style = view.style_at(offset);
        let background = hex_color(style.color);
        let _ = write!(
            out,
            "<span class=\"{}\" style=\"background:{background}\">{byte:02x}</span>",
            style_classes(&style)
        );
    }
    let _ = write!(
        out,
        "</span><span class=\"txt ascii\">{}</span><span class=\"txt utf16\">{}</span></div>",
        escape_html(&row.ascii),
        escape_html(&row.utf16)
    );
}

fn render_data_script(view: &RawView, out: &mut String)
{
    let mut fields = Vec::with_capacity(view.annotated.fields.len());
    for field in &view.annotated.fields
    {
        let depth = path_depth(&field.path);
        let color = shade_color(category_color(&field.category), depth);
        let stored = stored_value_texts(field, view.annotated.endian).join(" | ");
        fields.push(serde_json::json!({
            "path": field.path,
            "offset": field.offset,
            "length": field.length,
            "type": field.kind.name(),
            "value": display_value(&field.value),
            "category": field.category,
            "description": field.description,
            "confidence": format!("{:?}", field.confidence).to_lowercase(),
            "depth": depth,
            "color": css_color(color),
            "stored": stored,
        }));
    }
    let mut bytes_hex = String::with_capacity(view.bytes.len().saturating_mul(2));
    for byte in &view.bytes
    {
        let _ = write!(&mut bytes_hex, "{byte:02x}");
    }
    let diff = view.diff.as_ref().map(|diff| {
        serde_json::json!({
            "changed_ranges": diff.changed_ranges.iter().map(|range| serde_json::json!({"from": range.from, "to": range.to})).collect::<Vec<_>>(),
            "changed_fields": diff.changed_fields.iter().map(|field| field.path.clone()).collect::<Vec<_>>(),
            "changed_unmapped_ranges": diff.changed_unmapped_ranges.iter().map(|range| serde_json::json!({"from": range.from, "to": range.to})).collect::<Vec<_>>(),
        })
    });
    let data = serde_json::json!({
        "bytes_hex": bytes_hex,
        "fields": fields,
        "diff": diff,
    });
    let text = data.to_string().replace('<', "\\u003c");
    let _ = writeln!(
        out,
        "<script type=\"application/json\" id=\"raw-data\">{text}</script>"
    );
}

