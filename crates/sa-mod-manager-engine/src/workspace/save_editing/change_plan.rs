//! The one way every change of a save goes: it is worked out in memory, held
//! against the save, its game and what the package says of both, and only then
//! written. The save editor, the checklist, the map, the presets and the commands
//! all use it.

mod byte_check;
mod faults;

use crate::capabilities::progress::{
    AskedChanges, ChangeFinding, ChangedItem, EditedField, FindingLevel, ItemMark, check_changes,
};
use crate::capabilities::save_layout::annotated::{AnnotatedField, AnnotatedLayout};
use crate::capabilities::save_sheet::SaveSheet;
use crate::prelude::{AppError, Path, PathBuf};
use crate::workspace::plugin_saves::{SaveCodec, apply_codec_edits};
use crate::workspace::save_write::OpenedSave;
use self::byte_check::{BytePlace, stray_changes};
use super::beside::keep_beside;
use super::codec_edit::broken_limits;
use super::display::sheet_of_save;
use super::edit::{AppliedLayout, LayoutEditChange, LayoutEditReport, LayoutPatchOptions, apply_layout_edits, renamed_destination};
use super::route::SaveRoute;
use super::running_session::refuse_running_game;

#[cfg(test)]
mod tests;

/// What is to be changed in one save.
#[derive(Clone, Copy)]
pub struct ChangeRequest<'a>
{
    pub opened: OpenedSave<'a>,
    /// The package's layout of the save, which knows its checklist and its story.
    pub route: Option<&'a SaveRoute>,
    /// The game's own codec, when the fields are edited through it. Without one
    /// they are fields of the layout.
    pub codec: Option<&'a SaveCodec>,
    /// Fields to set, by address.
    pub edits: &'a [(String, String)],
    /// Checklist items to mark done or not done.
    pub marks: &'a [ItemMark],
}

/// A change worked out in memory, with everything there is to say about it.
#[derive(Debug, Default)]
pub struct ChangePlan
{
    /// Every field that changes, those that go along with others as well.
    pub fields: Vec<LayoutEditChange>,
    /// The items of the checklist that read differently afterwards.
    pub items: Vec<ChangedItem>,
    /// What stands against it, the worst first.
    pub findings: Vec<ChangeFinding>,
    pub notes: Vec<String>,
    /// The edited save; nothing when it cannot be made at all.
    edited: Option<AppliedLayout>,
}

/// The risky changes the user has agreed to, by their names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Consent
{
    names: Vec<String>,
}

impl Consent
{
    /// Each name is the id of a change, `category:item`, or a pattern of them.
    pub fn to(names: impl IntoIterator<Item = String>) -> Self
    {
        return Self { names: names.into_iter().collect() };
    }

    pub fn covers(&self, finding: &ChangeFinding) -> bool
    {
        return self.names.iter().any(|name| return finding.is_named(name));
    }
}

impl ChangePlan
{
    /// Work the change out. An edit that cannot be made is an error.
    pub fn of(request: &ChangeRequest<'_>) -> Result<Self, AppError>
    {
        if request.edits.is_empty() && request.marks.is_empty()
        {
            return Err(AppError::Usage("no edits were given".to_string()));
        }
        let edited = request.apply(request.edits, request.marks)?;
        let mut plan = Self { fields: edited.changes.clone(), items: Vec::new(), findings: Vec::new(), notes: edited.notes.clone(), edited: None };
        plan.check(request, &edited)?;
        plan.fields.retain(LayoutEditChange::is_another_value);
        plan.edited = Some(edited);
        return Ok(plan);
    }

    /// Refuse a change after which the save says what it said before: a backup and a
    /// new date of the file would be all that comes of it.
    pub fn require_a_change(&self) -> Result<(), AppError>
    {
        if self.edited.is_some() && self.fields.is_empty()
        {
            return Err(AppError::Usage("the save holds all of it already; nothing was written".to_string()));
        }
        return Ok(());
    }

    /// Work the change out for somebody to look at: what cannot be made is told as
    /// a finding, by the change that is at fault, and the rest is checked.
    pub fn for_review(request: &ChangeRequest<'_>) -> Result<Self, AppError>
    {
        let whole = match Self::of(request)
        {
            Ok(plan) => return Ok(plan),
            Err(error) => error,
        };
        return faults::plan_without_faults(request, &whole);
    }

    fn check(&mut self, request: &ChangeRequest<'_>, edited: &AppliedLayout) -> Result<(), AppError>
    {
        let Some(route) = request.route else
        {
            if edited.bytes.len() != request.opened.bytes.len()
            {
                self.findings.push(against_the_save("The edited save has another length.".to_string()));
            }
            return Ok(());
        };
        let (before, after) = (route.interpret(request.opened.bytes)?, route.interpret(&edited.bytes)?);
        self.findings.extend(after.doubt().map(not_whole));
        let (old, new) = (route.decode_bytes(request.opened.bytes)?, route.decode_bytes(&edited.bytes)?);
        let changed: Vec<&str> = edited.changes.iter().map(|change| return change.address.as_str()).collect();
        let places = request.places_of(&changed, &after)?;
        self.findings.extend(stray_changes(&old, (&new, &after), &places).into_iter().map(against_the_save));
        // The codec reads back what it wrote: saved once more without a change, the
        // save has to stay as it is.
        if after.has_codec_writing_along() && route.encode_bytes(new)? != edited.bytes
        {
            self.findings.push(against_the_save("The edited save does not come out the same when it is saved once more.".to_string()));
        }
        let sheet = sheet_of_save(route, &after);
        self.findings.extend(sheet.iter().flat_map(|sheet| return values_beyond_the_game(sheet, &edited.changes)));
        if let Some(progress) = route.progress_of(&before)?
        {
            let edits = request.edited_fields(&places, &after);
            let checked = check_changes(&progress, &before, &after, AskedChanges { marks: request.marks, edits: &edits });
            self.items = checked.items;
            self.findings.extend(checked.findings.into_iter().map(|finding| return by_its_name(finding, sheet.as_ref())));
        }
        return Ok(());
    }

    /// Whether something stops the change whatever the user says.
    pub fn is_stopped(&self) -> bool
    {
        return self.edited.is_none() || self.findings.iter().any(|finding| return finding.level == FindingLevel::Stops);
    }

    /// Write the change, unless something stops it, the user has not agreed to a
    /// risky part of it, or the game runs.
    pub fn write(self, request: &ChangeRequest<'_>, options: &LayoutPatchOptions) -> Result<LayoutEditReport, AppError>
    {
        require_agreement(&self.findings, &options.consent)?;
        self.require_a_change()?;
        let Self { fields, findings, notes, edited: Some(edited), .. } = self else
        {
            return Err(AppError::Usage("the change cannot be made, so nothing was written".to_string()));
        };
        let opened = request.opened;
        let package = request.route.map(|route| return route.package.id.as_str());
        if options.output.is_none()
        {
            refuse_running_game(options.game.as_deref(), package)?;
        }
        let base_destination = options.output.clone().unwrap_or_else(|| return opened.path.to_path_buf());
        let destination: PathBuf = renamed_destination(&base_destination, &edited.renames)?;
        let written = if options.output.is_some()
        {
            opened.write_derived(&destination, &edited.bytes, &edited.reason)?
        }
        else
        {
            opened.replace(&destination, &edited.bytes, options.backup_dir.as_deref(), &edited.reason)?
        };
        if let (None, Some(backup), Some(route)) = (&written.in_set, &written.backup, request.route)
        {
            let progress = route.progress_of(&route.interpret(opened.bytes)?)?;
            let names = progress.as_ref().map(|progress| return progress.companion_names()).unwrap_or_default();
            keep_beside(opened.path, Path::new(&backup.place), &names);
        }
        return Ok(LayoutEditReport {
            source: opened.place(),
            source_sha256: opened.sha256(),
            output_sha256: written.sha256(),
            output: written.place,
            backup: written.backup.as_ref().map(|backup| return backup.place.clone()),
            backup_sha256: written.backup.map(|backup| return backup.sha256),
            checksum_ok: true,
            changes: fields,
            findings,
            notes: edited.followed.into_iter().chain(notes).collect(),
            in_set: written.in_set,
        });
    }
}

/// The risky changes that `consent` does not name.
pub fn unagreed<'f>(findings: &'f [ChangeFinding], consent: &Consent) -> Vec<&'f ChangeFinding>
{
    let risky = findings.iter().filter(|finding| return finding.level == FindingLevel::Risky);
    return risky.filter(|finding| return !consent.covers(finding)).collect();
}

/// Refuse a change that something stops, or of which a risky part is not agreed to.
pub fn require_agreement(findings: &[ChangeFinding], consent: &Consent) -> Result<(), AppError>
{
    let told = |finding: &ChangeFinding| return format!("\n- {} [{}]: {}", finding.what, finding.id, finding.why.join(" "));
    let stops: String = findings.iter().filter(|finding| return finding.level == FindingLevel::Stops).map(told).collect();
    if !stops.is_empty()
    {
        return Err(AppError::Usage(format!("nothing was written, because this must not be done to the save:{stops}")));
    }
    let risks: String = unagreed(findings, consent).into_iter().map(told).collect();
    if risks.is_empty()
    {
        return Ok(());
    }
    return Err(AppError::Usage(format!(
        "nothing was written, because this can break the save or the game, and it was not agreed to by its name:{risks}"
    )));
}

/// What stands against a save that was edited as a whole, where no single change
/// is known.
pub fn check_edited_save(route: Option<&SaveRoute>, before: &[u8], after: &[u8]) -> Result<Vec<ChangeFinding>, AppError>
{
    let Some(route) = route else
    {
        return Ok(Vec::new());
    };
    let (before, after) = (route.interpret(before)?, route.interpret(after)?);
    let mut findings: Vec<ChangeFinding> = after.doubt().map(not_whole).into_iter().collect();
    if let Some(progress) = route.progress_of(&before)?
    {
        findings.extend(check_changes(&progress, &before, &after, AskedChanges::default()).findings);
    }
    return Ok(findings);
}

/// The new values that the save can hold and the game itself never gives, by the limits
/// the package names for what a player looks for.
fn values_beyond_the_game(sheet: &SaveSheet, changes: &[LayoutEditChange]) -> Vec<ChangeFinding>
{
    let beyond = |change: &LayoutEditChange| {
        let [least, most] = sheet.limits_of(&change.address)?;
        let value = change.new.parse::<f64>().ok()?;
        return (value < least || value > most).then(|| {
            return ChangeFinding {
                level: FindingLevel::Note,
                id: change.address.clone(),
                what: sheet.called(&change.address).unwrap_or_else(|| return change.address.clone()),
                why: vec![format!("The game itself keeps it from {least} to {most}, and may not keep {}.", change.new)],
            };
        });
    };
    return changes.iter().filter(|change| return change.is_another_value()).filter_map(beyond).collect();
}

/// The finding with the name of the value that it is about, where it had its address alone.
fn by_its_name(finding: ChangeFinding, sheet: Option<&SaveSheet>) -> ChangeFinding
{
    let name = sheet.filter(|_| return finding.what == finding.id).and_then(|sheet| return sheet.called(&finding.id));
    return match name
    {
        Some(what) => ChangeFinding { what, ..finding },
        None => finding,
    };
}

fn not_whole(doubt: &str) -> ChangeFinding
{
    return against_the_save(format!("The edited save does not read as whole: {doubt}."));
}

/// Something that is wrong with the edited save as such.
fn against_the_save(why: String) -> ChangeFinding
{
    return ChangeFinding { level: FindingLevel::Stops, id: "save".to_string(), what: "The save itself".to_string(), why: vec![why] };
}

impl ChangeRequest<'_>
{
    /// Make some of the changes in memory. The marks come after the edits, so that
    /// they find the save as it is then.
    fn apply(&self, edits: &[(String, String)], marks: &[ItemMark]) -> Result<AppliedLayout, AppError>
    {
        let route = || {
            return self.route.ok_or_else(|| return AppError::Usage(format!("no loaded package describes {}", self.opened.place())));
        };
        let Some(codec) = self.codec else
        {
            return apply_layout_edits(route()?, &self.opened, edits, marks);
        };
        if edits.is_empty()
        {
            return apply_layout_edits(route()?, &self.opened, edits, marks);
        }
        let mut edited = apply_codec_edits(codec, &self.opened, edits)?;
        if marks.is_empty()
        {
            return Ok(edited);
        }
        let route = route()?;
        let left = still_to_mark(route, &edited.bytes, marks)?;
        if left.is_empty()
        {
            return Ok(edited);
        }
        let between = OpenedSave { bytes: &edited.bytes, ..self.opened };
        let marked = apply_layout_edits(route, &between, &[], &left)?;
        edited.changes.extend(marked.changes);
        edited.notes.extend(marked.notes);
        edited.followed.extend(marked.followed);
        edited.renames.extend(marked.renames);
        edited.reason = format!("{}; {}", edited.reason, marked.reason);
        edited.bytes = marked.bytes;
        return Ok(edited);
    }

    /// The edits that the game's codec takes and the package does not, by address, and why
    /// each is refused.
    fn limits_broken(&self) -> Result<Vec<(String, AppError)>, AppError>
    {
        let Some((codec, route)) = self.codec.zip(self.route).filter(|_| return !self.edits.is_empty()) else
        {
            return Ok(Vec::new());
        };
        let edited = codec.edited(&self.opened, self.edits)?;
        let (before, after) = (route.interpret(self.opened.bytes)?, route.interpret(&edited)?);
        let mut broken = broken_limits(&before, &after).peekable();
        if broken.peek().is_none()
        {
            return Ok(Vec::new());
        }
        let asked: Vec<&str> = self.edits.iter().map(|(address, _)| return address.as_str()).collect();
        let edits = self.edited_fields(&self.places_of(&asked, &after)?, &after);
        let by_edit = |(field, error): (&str, AppError)| {
            let edit = edits.iter().find(|edit| return edit.fields.iter().any(|path| return path == field))?;
            return Some((edit.address.clone(), error));
        };
        return Ok(broken.filter_map(by_edit).collect());
    }

    /// Where the fields at some addresses lie in the decoded save.
    fn places_of(&self, addresses: &[&str], after: &AnnotatedLayout) -> Result<Vec<BytePlace>, AppError>
    {
        let own = |address: &str| {
            let field = after.fields.iter().find(|field| return field.path == address);
            return field.map(|field| return BytePlace::of_field(field, after.endian));
        };
        let mut places = Vec::new();
        let mut unknown = Vec::new();
        for address in addresses
        {
            match own(address)
            {
                Some(place) => places.push(place),
                None => unknown.push(*address),
            }
        }
        if let Some(codec) = self.codec.filter(|_| return !unknown.is_empty())
        {
            for (address, from, length) in codec.places(self.opened.bytes, &unknown)?
            {
                places.push(BytePlace::of_bytes(address, from, length));
            }
        }
        return Ok(places);
    }

    /// The edits with the fields of the layout they changed. What the save calls by two
    /// names, such as a reward and the flag that it was given, changes under both.
    fn edited_fields(&self, places: &[BytePlace], after: &AnnotatedLayout) -> Vec<EditedField>
    {
        let fields_in = |place: &BytePlace| -> Vec<String> {
            let is_in = |field: &&AnnotatedField| {
                return place.meets(field.offset, field.length) && place.shares_bits_with(&BytePlace::of_field(field, after.endian));
            };
            return after.fields.iter().filter(is_in).map(|field| return field.path.clone()).collect();
        };
        return self
            .edits
            .iter()
            .map(|(address, _)| {
                let place = places.iter().find(|place| return place.address == *address);
                let fields = place.map_or_else(|| return vec![address.clone()], fields_in);
                return EditedField { address: address.clone(), fields };
            })
            .collect();
    }
}

/// The marks that an edited save does not say already.
fn still_to_mark(route: &SaveRoute, bytes: &[u8], marks: &[ItemMark]) -> Result<Vec<ItemMark>, AppError>
{
    use crate::capabilities::progress::{ManualMarks, evaluate_progress};
    let annotated = route.interpret(bytes)?;
    let Some(progress) = route.progress_of(&annotated)? else
    {
        return Ok(marks.to_vec());
    };
    let report = evaluate_progress(&progress, &annotated, &ManualMarks::default());
    let says = |mark: &ItemMark| -> Option<bool> {
        let (category, states) =
            progress.categories.iter().zip(&report.categories).find(|(category, _)| return category.id == mark.category)?;
        let index = category.items.iter().position(|item| return item.id == mark.item)?;
        return states.item_states.get(index).copied().flatten();
    };
    return Ok(marks.iter().filter(|mark| return says(mark) != Some(mark.done)).cloned().collect());
}
