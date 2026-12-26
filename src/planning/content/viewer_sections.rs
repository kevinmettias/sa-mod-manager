//! Sorting a category's entries into the sections its viewer describes, with
//! each row's companion files.

use super::{BTreeMap, BTreeSet, ContentEntry};
use crate::model::{ContentViewer, ViewerSection};

/// One table row: a file, and the files that belong to it.
pub(crate) struct ViewerRow<'a>
{
    pub(crate) entry: &'a ContentEntry,
    pub(crate) companions: Vec<&'a ContentEntry>,
}

impl<'a> ViewerRow<'a>
{
    pub(crate) fn alone(entry: &'a ContentEntry) -> Self
    {
        return Self { entry, companions: Vec::new() };
    }
}

/// The rows of one section, in display order.
pub(crate) struct SectionRows<'a>
{
    /// `None` for files the viewer describes no section for.
    pub(crate) section: Option<&'a ViewerSection>,
    pub(crate) rows: Vec<ViewerRow<'a>>,
}

/// The folder and base name that pair a file with its companions
/// (`cleo/speedo.cs` with `cleo/speedo.ini`).
type CompanionKey<'a> = (&'a str, &'a str);

/// Split entries into the viewer's sections. The first section that matches a
/// file lists it. A file no section matches joins the row of a matching file
/// with the same folder and base name, where that section takes companions;
/// what is left goes to the viewer's last section, or to a section of its own.
pub(crate) fn viewer_sections<'a>(
    viewer: &'a ContentViewer,
    entries: &[&'a ContentEntry],
) -> Vec<SectionRows<'a>>
{
    if viewer.sections.is_empty()
    {
        let rows = entries.iter().map(|entry| return ViewerRow::alone(entry)).collect();
        return vec![SectionRows { section: None, rows }];
    }
    let mut listed: Vec<Vec<&'a ContentEntry>> = viewer.sections.iter().map(|_| return Vec::new()).collect();
    let mut unmatched: BTreeMap<CompanionKey<'a>, Vec<&'a ContentEntry>> = BTreeMap::new();
    for &entry in entries
    {
        let lower = entry.target.to_ascii_lowercase();
        let position = viewer.sections.iter().position(|section| return section.matches(&lower));
        match position.and_then(|index| return listed.get_mut(index))
        {
            Some(files) => files.push(entry),
            None => unmatched.entry(companion_key(&entry.target)).or_default().push(entry),
        }
    }
    let mut joined: BTreeSet<&'a str> = BTreeSet::new();
    let mut sections: Vec<SectionRows<'a>> = Vec::with_capacity(viewer.sections.len());
    for (section, mut files) in viewer.sections.iter().zip(listed)
    {
        files.sort_by(|left, right| return left.target.cmp(&right.target));
        let rows = files
            .into_iter()
            .map(|entry| {
                let companions = companions_of(section, entry, &unmatched);
                joined.extend(companions.iter().map(|companion| return companion.target.as_str()));
                return ViewerRow { entry, companions };
            })
            .collect();
        sections.push(SectionRows { section: Some(section), rows });
    }
    let mut remainder: Vec<&'a ContentEntry> = unmatched
        .into_values()
        .flatten()
        .filter(|entry| return !joined.contains(entry.target.as_str()))
        .collect();
    let pairs_companions = viewer
        .sections
        .iter()
        .any(|section| return section.companions != crate::model::CompanionFiles::None);
    if !pairs_companions
    {
        remainder.sort_by(|left, right| return left.target.cmp(&right.target));
    }
    let rows: Vec<ViewerRow<'a>> = remainder.into_iter().map(ViewerRow::alone).collect();
    let own_section = sections
        .last_mut()
        .filter(|last| return last.section.is_some_and(ViewerSection::is_remainder));
    match own_section
    {
        Some(last) => last.rows = rows,
        None if rows.is_empty() => {}
        None => sections.push(SectionRows { section: None, rows }),
    }
    return sections;
}

fn companions_of<'a>(
    section: &ViewerSection,
    entry: &'a ContentEntry,
    unmatched: &BTreeMap<CompanionKey<'a>, Vec<&'a ContentEntry>>,
) -> Vec<&'a ContentEntry>
{
    let mut companions: Vec<&'a ContentEntry> = unmatched
        .get(&companion_key(&entry.target))
        .into_iter()
        .flatten()
        .copied()
        .filter(|file| return section.companions.accepts(&file.target.to_ascii_lowercase()))
        .collect();
    companions.sort_by(|left, right| return left.target.cmp(&right.target));
    return companions;
}

fn companion_key(target: &str) -> CompanionKey<'_>
{
    let (folder, name) = target.rsplit_once('/').unwrap_or(("", target));
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| return stem);
    return (folder, stem);
}
