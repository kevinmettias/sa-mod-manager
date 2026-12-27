//! The checklist as one page that needs nothing else: it reads well on a phone,
//! and its boxes can be ticked there. The page keeps the ticks in its own local
//! storage; no save is changed.

use std::fmt::Write as _;
use crate::raw_view::escape_html;
use super::{ExportedChecklist, ExportedGroup};

/// Nothing is loaded from anywhere, whatever a name holds.
const CONTENT_POLICY: &str = "default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'";

const STYLE_SHEET: &str = r"
:root { color-scheme: light dark; --line: #8884; --quiet: #777; --bar: #2e9d4f; }
* { box-sizing: border-box; }
body { font: 16px/1.4 system-ui, sans-serif; max-width: 860px; margin: 0 auto; padding: 12px 14px 60px; }
h1 { font-size: 1.35rem; margin: 6px 0; }
ul { list-style: none; margin: 0; padding: 0; }
.notes { color: var(--quiet); font-size: .9rem; }
#controls { position: sticky; top: 0; z-index: 1; background: Canvas; padding: 10px 0; border-bottom: 1px solid var(--line);
  display: flex; flex-wrap: wrap; gap: 8px 14px; align-items: center; }
#search { flex: 1 1 200px; min-width: 0; font: inherit; padding: 8px 10px; }
#controls label { display: flex; gap: 6px; align-items: center; padding: 6px 0; }
#total { font-weight: 600; }
#clear { font: inherit; padding: 6px 10px; }
#kept { color: #b4531a; font-size: .9rem; }
details { border-bottom: 1px solid var(--line); }
summary { cursor: pointer; padding: 11px 2px; font-weight: 600; }
summary .count { color: var(--quiet); font-weight: 400; margin-left: 6px; }
li label { display: flex; gap: 12px; align-items: flex-start; padding: 9px 4px; }
li label:active { background: var(--line); }
input[type=checkbox] { width: 22px; height: 22px; margin: 0; flex: none; accent-color: var(--bar); }
.name { overflow-wrap: anywhere; }
.about { color: var(--quiet); font-size: .85rem; display: block; }
li:has(input:checked) .name { color: var(--quiet); text-decoration: line-through; }
[hidden] { display: none !important; }
";

const SCRIPT: &str = r#"
(function () {
  "use strict";
  var key = "sa-mod-manager-checklist:" + document.body.dataset.checklist;
  var boxes = Array.prototype.slice.call(document.querySelectorAll("input[data-item]"));
  var groups = Array.prototype.slice.call(document.querySelectorAll("details"));
  var search = document.getElementById("search");
  var hideTicked = document.getElementById("hide-ticked");
  var clear = document.getElementById("clear");
  var own = Object.create(null);
  function ownTicks() {
    try {
      var kept = JSON.parse(localStorage.getItem(key)) || {};
      Object.keys(kept).forEach(function (item) { own[item] = kept[item] === true; });
    } catch (error) { document.getElementById("kept").hidden = false; }
  }
  function keep() {
    try {
      if (Object.keys(own).length) { localStorage.setItem(key, JSON.stringify(own)); }
      else { localStorage.removeItem(key); }
    }
    catch (error) { document.getElementById("kept").hidden = false; }
  }
  function show() {
    var text = search.value.trim().toLowerCase();
    var ticked = 0;
    groups.forEach(function (group) {
      var mine = group.querySelectorAll("input[data-item]");
      var found = 0, done = 0;
      Array.prototype.forEach.call(mine, function (box) {
        var line = box.closest("li");
        var fits = (group.dataset.name + " " + line.textContent).toLowerCase().indexOf(text) >= 0;
        line.hidden = !fits || (hideTicked.checked && box.checked);
        if (!line.hidden) { found += 1; }
        if (box.checked) { done += 1; }
      });
      ticked += done;
      group.querySelector(".count").textContent = done + " of " + mine.length + " ticked";
      group.hidden = found === 0;
      if (text) { group.open = found > 0; }
    });
    document.getElementById("total").textContent = ticked + " of " + boxes.length + " ticked";
    clear.hidden = Object.keys(own).length === 0;
  }
  ownTicks();
  boxes.forEach(function (box) {
    var item = box.dataset.item;
    if (item in own) { box.checked = own[item]; }
    box.addEventListener("change", function () {
      if (box.checked === box.defaultChecked) { delete own[item]; } else { own[item] = box.checked; }
      keep();
      show();
    });
  });
  clear.addEventListener("click", function () {
    if (!window.confirm("Show the boxes as they are in the save again? Your own ticks for this game are removed.")) { return; }
    own = Object.create(null);
    boxes.forEach(function (box) { box.checked = box.defaultChecked; });
    keep();
    show();
  });
  search.addEventListener("input", show);
  hideTicked.addEventListener("change", show);
  document.getElementById("controls").hidden = false;
  show();
})();
"#;

pub(super) fn render(checklist: &ExportedChecklist) -> String
{
    let title = escape_html(&checklist.title);
    let mut out = format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <meta http-equiv=\"Content-Security-Policy\" content=\"{CONTENT_POLICY}\">\n\
         <title>{title}</title>\n<style>{STYLE_SHEET}</style>\n</head>\n<body data-checklist=\"{}\">\n<h1>{title}</h1>\n",
        escape_html(&checklist.package)
    );
    out.push_str("<ul class=\"notes\">\n");
    for note in checklist.notes_to_read()
    {
        let _ = writeln!(out, "<li>{}</li>", escape_html(note));
    }
    out.push_str(
        "<li>Boxes you tick here are kept by this browser. They change no save.</li>\n</ul>\n\
         <div id=\"controls\" hidden>\n<input id=\"search\" type=\"search\" placeholder=\"Search\" aria-label=\"Search\">\n\
         <label><input id=\"hide-ticked\" type=\"checkbox\"> Hide ticked</label>\n<span id=\"total\" role=\"status\"></span>\n\
         <button id=\"clear\" type=\"button\" hidden>Clear my ticks</button>\n\
         <span id=\"kept\" hidden>This browser does not keep your ticks for this page.</span>\n</div>\n",
    );
    let is_short = checklist.groups.len() == 1;
    for group in checklist.groups.iter().filter(|group| return !group.items.is_empty())
    {
        push_group(&mut out, group, is_short);
    }
    let _ = write!(out, "<script>{SCRIPT}</script>\n</body>\n</html>\n");
    return out;
}

fn push_group(out: &mut String, group: &ExportedGroup, is_open: bool)
{
    let _ = writeln!(
        out,
        "<details data-name=\"{name}\"{open}>\n<summary>{name}<span class=\"count\">{} of {} done</span></summary>\n<ul>",
        group.done,
        group.total,
        name = escape_html(&group.name),
        open = if is_open { " open" } else { "" },
    );
    for item in &group.items
    {
        let _ = write!(
            out,
            "<li><label><input type=\"checkbox\" data-item=\"{}:{}\"{}><span><span class=\"name\">{}</span>",
            escape_html(&item.category_id),
            escape_html(&item.id),
            if item.is_done == Some(true) { " checked" } else { "" },
            escape_html(&item.name),
        );
        let remarks = item.remarks(&group.name);
        if !remarks.is_empty()
        {
            let _ = write!(out, " <span class=\"about\">{}</span>", escape_html(&remarks.join(", ")));
        }
        if let Some(advice) = item.advice()
        {
            let _ = write!(out, "<br><span class=\"about\">{}</span>", escape_html(&advice));
        }
        out.push_str("</span></label></li>\n");
    }
    out.push_str("</ul>\n</details>\n");
}
