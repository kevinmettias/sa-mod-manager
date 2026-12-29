//! The last step before a save is written: every change that is staged for it,
//! from the save editor, the checklist and the map alike, with what stands
//! against each. Only what is agreed to here is written.

use super::{ManagerWindow, SaveEditorLoaded};
use super::save_marks::WrittenMarks;
use super::save_source::{SaveLabel, SavePlace};
use crate::capabilities::progress::{ChangeFinding, ChangedItem, FindingLevel, ItemMark, ProgressLayout};
use crate::capabilities::save_sheet::SheetField;
use crate::prelude::{AppError, SaveCodec};
use crate::workspace::save_editing::change_plan::{ChangePlan, ChangeRequest, Consent};
use crate::workspace::save_editing::edit::{LayoutEditReport, LayoutPatchOptions};
use crate::workspace::save_editing::route::{SaveRoute, load_route};
use crate::workspace::save_editing::running_session::{refuse_running_save, running_game};
use crate::workspace::save_editing::taking_back::last_edit;
use crate::workspace::save_write::{OpenedSave, backup_folder_of};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How often it is looked whether the game was started or closed meanwhile.
const RUNNING_CHECK: Duration = Duration::from_secs(2);

/// One staged change as people know it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ReviewRow
{
    /// What it belongs to: a group of values, or a category of the checklist.
    pub(crate) group: String,
    pub(crate) name: String,
    pub(crate) old: String,
    pub(crate) new: String,
    pub(crate) change: ReviewedChange,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ReviewedChange
{
    /// The fields that go along with each other and have one name.
    Fields(Vec<String>),
    Mark { category: String, item: String },
}

/// Whether two findings differ only in the change they are about.
fn says_the_same(one: &ChangeFinding, other: &ChangeFinding) -> bool
{
    return one.level == other.level && one.why == other.why;
}

impl ReviewRow
{
    /// Whether what is found under this id is about this change.
    pub(crate) fn is_about(&self, id: &str) -> bool
    {
        return match &self.change
        {
            ReviewedChange::Fields(addresses) => addresses.iter().any(|address| return address == id),
            ReviewedChange::Mark { category, item } => id.strip_prefix(category.as_str()).and_then(|rest| return rest.strip_prefix('/')) == Some(item),
        };
    }
}

/// Who asked for the review, which is who hears of it afterwards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReviewFrom
{
    Editor,
    Marks,
}

/// The save under review, as it is now, with what is to become of it.
pub(crate) struct ApplyReview
{
    from: ReviewFrom,
    place: SavePlace,
    pub(crate) path: PathBuf,
    /// The game that is open, whose session can be running on the save.
    open_game: PathBuf,
    /// The same when the save belongs to it.
    game: Option<PathBuf>,
    /// The file that a changed copy goes to. Without it the save itself changes.
    pub(crate) output: Option<PathBuf>,
    bytes: Vec<u8>,
    route: Option<SaveRoute>,
    codec: Option<SaveCodec>,
    edits: Vec<(String, String)>,
    marks: Vec<ItemMark>,
    pub(crate) rows: Vec<ReviewRow>,
    plan: Option<ChangePlan>,
    /// Why nothing can be written at all.
    pub(crate) refusal: Option<String>,
    /// Why the last attempt to write did not work out.
    pub(crate) error: Option<String>,
    /// The risky changes that were ticked, by the id of what was found.
    pub(crate) agreed: BTreeSet<String>,
    pub(crate) running: Option<PathBuf>,
    looked: Instant,
}

impl ApplyReview
{
    fn opened(&self) -> OpenedSave<'_>
    {
        let in_set = match &self.place
        {
            SavePlace::File(_) => None,
            SavePlace::InSet(stored) => Some(stored),
        };
        return OpenedSave { path: &self.path, bytes: &self.bytes, in_set };
    }

    fn request(&self) -> ChangeRequest<'_>
    {
        return ChangeRequest {
            opened: self.opened(),
            route: self.route.as_ref(),
            codec: self.codec.as_ref(),
            edits: &self.edits,
            marks: &self.marks,
        };
    }

    /// Work out what the changes do to the save.
    fn work_out(&mut self)
    {
        match ChangePlan::for_review(&self.request())
        {
            Ok(plan) => self.plan = Some(plan),
            Err(error) =>
            {
                self.plan = None;
                self.refusal = Some(error.to_string());
            }
        }
    }

    pub(crate) fn findings(&self) -> &[ChangeFinding]
    {
        return self.plan.as_ref().map(|plan| return plan.findings.as_slice()).unwrap_or_default();
    }

    /// What stands against one change.
    pub(crate) fn findings_of<'r>(&'r self, row: &'r ReviewRow) -> impl Iterator<Item = &'r ChangeFinding>
    {
        return self.findings().iter().filter(|finding| return row.is_about(&finding.id));
    }

    /// The one note that every change of a group has, where there are several of them.
    pub(crate) fn note_of_all(&self, group: &str) -> Option<&ChangeFinding>
    {
        let mut rows = self.rows.iter().filter(|row| return row.group == group);
        let shared = self.findings_of(rows.next()?).find(|finding| return finding.level == FindingLevel::Note)?;
        let mut others = rows.peekable();
        others.peek()?;
        let is_shared = others.all(|row| return self.findings_of(row).any(|finding| return says_the_same(finding, shared)));
        return is_shared.then_some(shared);
    }

    /// What stands against one change, without what is said of its whole group.
    pub(crate) fn own_findings_of<'r>(&'r self, row: &'r ReviewRow) -> impl Iterator<Item = &'r ChangeFinding>
    {
        let said = self.note_of_all(&row.group);
        return self.findings_of(row).filter(move |finding| return !said.is_some_and(|note| return says_the_same(note, finding)));
    }

    /// What stands against the save as a whole, or against something that follows
    /// from the changes.
    pub(crate) fn findings_beside(&self) -> impl Iterator<Item = &ChangeFinding>
    {
        return self.findings().iter().filter(|finding| return !self.rows.iter().any(|row| return row.is_about(&finding.id)));
    }

    /// The items of the checklist that change without being asked for.
    pub(crate) fn items_that_follow(&self) -> impl Iterator<Item = &ChangedItem>
    {
        let items = self.plan.as_ref().map(|plan| return plan.items.as_slice()).unwrap_or_default();
        return items.iter().filter(|item| {
            return !self.marks.iter().any(|mark| return mark.category == item.category_id && mark.item == item.id);
        });
    }

    /// The fields that are written along with the changes, as `address: old -> new`.
    pub(crate) fn fields_that_follow(&self) -> Vec<String>
    {
        let fields = self.plan.as_ref().map(|plan| return plan.fields.as_slice()).unwrap_or_default();
        return fields
            .iter()
            .filter(|field| return !self.edits.iter().any(|(address, _)| return *address == field.address))
            .map(|field| return format!("{}: {} \u{2192} {}", field.address, field.old, field.new))
            .collect();
    }

    pub(crate) fn notes(&self) -> &[String]
    {
        return self.plan.as_ref().map(|plan| return plan.notes.as_slice()).unwrap_or_default();
    }

    pub(crate) fn risky(&self) -> impl Iterator<Item = &ChangeFinding>
    {
        return self.findings().iter().filter(|finding| return finding.level == FindingLevel::Risky);
    }

    /// The risky changes that are not ticked yet.
    pub(crate) fn open_risks(&self) -> usize
    {
        return self.risky().filter(|finding| return !self.agreed.contains(&finding.id)).count();
    }

    pub(crate) fn stopped(&self) -> usize
    {
        return self.findings().iter().filter(|finding| return finding.level == FindingLevel::Stops).count();
    }

    /// The changes that cannot be made whatever the user says.
    fn stopped_rows(&self) -> Vec<ReviewRow>
    {
        let is_stopped = |row: &&ReviewRow| return self.findings_of(row).any(|finding| return finding.level == FindingLevel::Stops);
        return self.rows.iter().filter(is_stopped).cloned().collect();
    }

    /// Whether leaving some changes out would let the others be written.
    pub(crate) fn can_leave_out_stopped(&self) -> bool
    {
        let count = self.stopped_rows().len();
        return count > 0 && count < self.rows.len();
    }

    /// Why the button that writes is off; `None` when it can be pressed.
    pub(crate) fn why_not(&self) -> Option<String>
    {
        if self.refusal.is_some()
        {
            return Some("This cannot be written, for the reason above".to_string());
        }
        if self.running.is_some()
        {
            return Some("Close the game first".to_string());
        }
        if self.stopped() > 0 || self.plan.as_ref().is_none_or(ChangePlan::is_stopped)
        {
            return Some("Something here must not be written. Leave it out with the cross beside it".to_string());
        }
        return match self.open_risks()
        {
            0 => None,
            1 => Some("Tick the risky change first, or leave it out".to_string()),
            count => Some(format!("Tick the {count} risky changes first, or leave them out")),
        };
    }

    /// Where the save from before the change is kept, in words.
    pub(crate) fn backup_words(&self) -> String
    {
        return match (&self.output, &self.place)
        {
            (Some(_), _) => "The save that is open stays as it is".to_string(),
            (None, SavePlace::InSet(stored)) => format!("The save as it is now stays in the history of the save set {}", stored.set),
            (None, SavePlace::File(_)) => format!("A copy of the save as it is now goes to {}", backup_folder_of(&self.path).display()),
        };
    }

    /// Which file is written, in words.
    pub(crate) fn target_words(&self) -> String
    {
        return match (&self.output, &self.place)
        {
            (Some(output), _) => format!("{} (a new file)", output.display()),
            (None, SavePlace::InSet(stored)) => format!("a new revision of the save set {}, which the next launch plays", stored.set),
            (None, SavePlace::File(path)) => path.display().to_string(),
        };
    }

    /// Look now and then whether the game runs. A copy can be written beside it.
    pub(crate) fn watch_the_game(&mut self)
    {
        if self.output.is_none() && self.looked.elapsed() >= RUNNING_CHECK
        {
            self.look_for_the_game();
        }
    }

    fn look_for_the_game(&mut self)
    {
        self.looked = Instant::now();
        let package = self.route.as_ref().map(|route| return route.package.id.as_str());
        self.running = if self.output.is_some() { None } else { running_game(self.game.as_deref(), package) };
    }

    fn write(&mut self) -> Result<LayoutEditReport, AppError>
    {
        let Some(plan) = self.plan.take() else
        {
            return Err(AppError::Usage("the change was not worked out, so nothing was written".to_string()));
        };
        let options = LayoutPatchOptions {
            output: self.output.clone(),
            backup_dir: None,
            game: self.game.clone(),
            consent: Consent::to(self.agreed.iter().cloned()),
        };
        let target = self.output.as_deref().unwrap_or(&self.path);
        // A save set refuses by itself while it is played.
        let is_free = match (&self.place, &self.output)
        {
            (SavePlace::InSet(_), None) => Ok(()),
            _ => refuse_running_save(&self.open_game, target),
        };
        return is_free.and_then(|()| return plan.write(&self.request(), &options));
    }
}

/// What a review is made of, read before anything is worked out.
struct Staged
{
    place: SavePlace,
    path: PathBuf,
    game_root: PathBuf,
    /// The save as the user sees it; read now when nobody holds it.
    bytes: Option<Vec<u8>>,
    is_builtin: bool,
    edits: Vec<(String, String)>,
    marks: Vec<ItemMark>,
    rows: Vec<ReviewRow>,
    refusal: Option<String>,
}

impl ManagerWindow
{
    /// Show what is staged for a save, before it is written: into the save itself,
    /// or into the new file `output`.
    pub(crate) fn review_staged(&mut self, from: ReviewFrom, output: Option<PathBuf>)
    {
        self.editor_follows_its_save();
        let agreed = BTreeSet::new();
        match self.reviewed(from, output, agreed)
        {
            Ok(review) => self.apply_review = Some(review),
            Err(error) => self.tell_review_error(from, error.to_string()),
        }
    }

    fn tell_review_error(&mut self, from: ReviewFrom, error: String)
    {
        match from
        {
            ReviewFrom::Editor =>
            {
                self.save_editor.error = Some(error);
                self.save_editor.message = None;
            }
            ReviewFrom::Marks => self.record_error(AppError::Usage(error)),
        }
    }

    fn reviewed(&self, from: ReviewFrom, output: Option<PathBuf>, agreed: BTreeSet<String>) -> Result<ApplyReview, AppError>
    {
        let Staged { place, path, game_root, bytes, is_builtin, edits, marks, mut rows, mut refusal } = self.staged_for(from, output.is_some())?;
        let now = place.read()?;
        let bytes = bytes.unwrap_or_else(|| return now.clone());
        if bytes != now
        {
            refusal = Some("The save changed after it was opened here. Open it again and repeat the changes".to_string());
        }
        // A save of the open game is read with that game's files, any other one
        // with those of the default folder.
        let own = load_route(&path, &bytes, Some(&game_root))?;
        let game = own.is_some().then(|| return game_root.clone());
        let route = own.map_or_else(|| return load_route(&path, &bytes, None), |route| return Ok(Some(route)))?;
        let codec = if is_builtin && !edits.is_empty() { Some(SaveCodec::for_save(&path, game.as_deref())?) } else { None };
        if let Some(route) = route.as_ref().filter(|_| return !marks.is_empty())
        {
            let progress = route.progress_of(&route.interpret(&bytes)?)?;
            rows.extend(marks.iter().map(|mark| return marked_row(mark, progress.as_ref())));
        }
        let mut review = ApplyReview {
            from,
            place,
            path,
            open_game: game_root,
            game,
            output,
            bytes,
            route,
            codec,
            edits,
            marks,
            rows,
            plan: None,
            refusal,
            error: None,
            agreed,
            running: None,
            looked: Instant::now(),
        };
        review.look_for_the_game();
        review.work_out();
        return Ok(review);
    }

    /// Everything that is staged for the save of the editor or of the marks. A copy
    /// takes what the editor shows alone.
    fn staged_for(&self, from: ReviewFrom, is_copy: bool) -> Result<Staged, AppError>
    {
        let nothing = || return AppError::Usage("no changes are staged".to_string());
        let marks = &self.completion.save_marks;
        let marked = marks.save().filter(|_| return marks.count() > 0);
        let loaded = self.save_editor.loaded.as_ref().filter(|_| return !self.save_editor.edits.is_empty());
        let place = match from
        {
            ReviewFrom::Editor => &loaded.ok_or_else(nothing)?.place,
            ReviewFrom::Marks => &marked.ok_or_else(nothing)?.place,
        };
        let marked = marked.filter(|save| return !is_copy && save.place == *place);
        let loaded = loaded.filter(|loaded| return loaded.place == *place);
        let mut staged = match (loaded, marked)
        {
            (Some(loaded), _) => self.staged_edits(loaded),
            (None, Some(SaveLabel { place, path, .. })) => Staged {
                place: place.clone(),
                path: path.clone(),
                game_root: self.game_root(),
                bytes: None,
                is_builtin: false,
                edits: Vec::new(),
                marks: Vec::new(),
                rows: Vec::new(),
                refusal: None,
            },
            (None, None) => return Err(nothing()),
        };
        if let Some(save) = marked
        {
            staged.marks = marks.as_marks();
            staged.refusal = self.marks_refused(save).map(|reason| return format!("Nothing can be marked in {}: {reason}", save.file_name()));
        }
        return Ok(staged);
    }

    fn staged_edits(&self, loaded: &SaveEditorLoaded) -> Staged
    {
        let edits: Vec<(String, String)> =
            self.save_editor.edits.iter().map(|(address, value)| return (address.to_string(), value.to_string())).collect();
        return Staged {
            place: loaded.place.clone(),
            path: loaded.path.clone(),
            game_root: loaded.game_root.clone(),
            bytes: loaded.bytes().map(<[u8]>::to_vec),
            is_builtin: loaded.package.is_none(),
            rows: edited_rows(loaded, &edits),
            edits,
            marks: Vec::new(),
            refusal: None,
        };
    }

    /// Work the review out again when its save was written meanwhile. What the
    /// user agreed to was said of the save before.
    pub(super) fn review_follows_its_save(&mut self)
    {
        let Some(review) = &self.apply_review else
        {
            return;
        };
        if review.place.read().is_ok_and(|now| return now != review.bytes)
        {
            self.apply_review = self.reviewed(review.from, review.output.clone(), BTreeSet::new()).ok();
        }
    }

    /// Take one change of the review back, and look at the rest again.
    pub(crate) fn leave_out(&mut self, row: &ReviewRow)
    {
        self.leave_all_out(std::slice::from_ref(row));
    }

    /// Take back what cannot be written.
    pub(crate) fn leave_out_stopped(&mut self)
    {
        let stopped = self.apply_review.as_ref().map(ApplyReview::stopped_rows).unwrap_or_default();
        self.leave_all_out(&stopped);
    }

    fn leave_all_out(&mut self, rows: &[ReviewRow])
    {
        for row in rows
        {
            match &row.change
            {
                ReviewedChange::Mark { category, item } => self.completion.save_marks.drop_wish(category, item),
                ReviewedChange::Fields(addresses) =>
                {
                    let label = format!("leaving out {}", row.name);
                    let _ = self.save_editor.edits.change_all(&label, addresses.iter().map(|address| return (address.clone(), None)));
                }
            }
        }
        let Some(ApplyReview { from, output, agreed, .. }) = self.apply_review.take() else
        {
            return;
        };
        // The one who asked may have nothing left, where the other still has.
        let other = if from == ReviewFrom::Editor { ReviewFrom::Marks } else { ReviewFrom::Editor };
        let has_own = match from
        {
            ReviewFrom::Editor => !self.save_editor.edits.is_empty(),
            ReviewFrom::Marks => self.completion.save_marks.count() > 0,
        };
        let from = if has_own { from } else { other };
        self.apply_review = self.reviewed(from, output, agreed).ok();
    }

    /// Write what the review shows. It stays open with the reason when that does
    /// not work out.
    pub(crate) fn apply_reviewed(&mut self)
    {
        let Some(mut review) = self.apply_review.take() else
        {
            return;
        };
        if review.why_not().is_some()
        {
            self.apply_review = Some(review);
            return;
        }
        match review.write()
        {
            Ok(report) => self.after_apply(&review, report),
            Err(error) =>
            {
                review.error = Some(error.to_string());
                review.look_for_the_game();
                review.work_out();
                self.apply_review = Some(review);
            }
        }
    }

    /// Everything that shows the save goes on with it as it is now.
    fn after_apply(&mut self, review: &ApplyReview, report: LayoutEditReport)
    {
        self.last_error = None;
        let place = report.in_set.clone().map_or_else(|| return PathBuf::from(&report.output).into(), SavePlace::InSet);
        if review.output.is_none()
        {
            self.protection.written(&review.place, &place);
            self.go_on_with_save(&review.place, place.clone());
        }
        if !review.marks.is_empty()
        {
            self.completion.save_marks.clear();
            let edit = last_edit(&place).ok().and_then(|(_, edit)| return edit);
            let name = file_name(&review.path);
            self.completion.save_marks.written =
                edit.map(|edit| return WrittenMarks { place: place.clone(), name, count: review.rows.len(), edit });
        }
        self.status = applied_in_words(review.rows.len(), &report);
        let is_shown = self.save_editor.loaded.as_ref().is_some_and(|loaded| return loaded.place == review.place);
        if is_shown || review.from == ReviewFrom::Editor
        {
            self.save_editor_written(review.output.is_some(), &review.path, report, place);
        }
        self.save_source.read_again();
        self.refresh_save_files();
        self.leave_after_apply();
    }

    /// Tick every risky change, for a picture of the review.
    pub(super) fn agree_to_all_risks(&mut self)
    {
        if let Some(review) = &mut self.apply_review
        {
            review.agreed = review.risky().map(|finding| return finding.id.clone()).collect();
        }
    }

    /// Agree to everything and write it, as somebody does who reads the review.
    #[cfg(test)]
    pub(crate) fn apply_everything(&mut self, from: ReviewFrom, output: Option<PathBuf>)
    {
        self.review_staged(from, output);
        self.agree_to_all_risks();
        self.apply_reviewed();
        let Some(review) = self.apply_review.take() else
        {
            return;
        };
        let stops = review.findings().iter().filter(|finding| return finding.level == FindingLevel::Stops);
        let told: Vec<String> = stops.map(|finding| return finding.why.join(" ")).collect();
        let running = review.running.as_ref().map(|_| return "the game is running".to_string());
        let error = review.error.or(review.refusal).or(running).unwrap_or_else(|| return told.join("; "));
        self.tell_review_error(from, error);
    }
}

fn file_name(path: &Path) -> String
{
    return path.file_name().map_or_else(|| return path.display().to_string(), |name| return name.to_string_lossy().into_owned());
}

fn applied_in_words(count: usize, report: &LayoutEditReport) -> String
{
    let changes = if count == 1 { "1 change".to_string() } else { format!("{count} changes") };
    let kept = match (&report.in_set, &report.backup)
    {
        (Some(_), _) => "; the next launch of this profile plays it".to_string(),
        (None, Some(backup)) => format!("; the save as it was is kept as {backup}"),
        (None, None) => String::new(),
    };
    let notes = report.notes.iter().map(|note| return format!("; {note}")).collect::<String>();
    return format!("wrote {changes} to {}{kept}{notes}", report.output);
}

/// The staged edits by the names people know, fields that go along with each other
/// as one, in the order of the page they are on.
pub(crate) fn edited_rows(loaded: &SaveEditorLoaded, edits: &[(String, String)]) -> Vec<ReviewRow>
{
    let mut rows: Vec<ReviewRow> = Vec::new();
    for (address, value) in edits
    {
        let name = loaded.called(address);
        let group = group_of(loaded, address);
        let along = rows.iter_mut().find(|row| return row.name == name && row.group == group && name != *address);
        if let Some(ReviewRow { change: ReviewedChange::Fields(addresses), .. }) = along
        {
            addresses.push(address.clone());
            continue;
        }
        let old = loaded.row(address).map(|row| return row.value.clone()).unwrap_or_default();
        let worded = |value: &str| return value_in_words(loaded, address, value);
        rows.push(ReviewRow { group, name, old: worded(&old), new: worded(value), change: ReviewedChange::Fields(vec![address.clone()]) });
    }
    let place = |group: &str| return loaded.sheet.groups.iter().position(|known| return known.name == group).unwrap_or(usize::MAX);
    rows.sort_by_key(|row| return place(&row.group));
    return rows;
}

/// The heading a field stands under in the editor.
fn group_of(loaded: &SaveEditorLoaded, address: &str) -> String
{
    let is_it = |known: &str| return known == address;
    let on_sheet = loaded.sheet.groups.iter().find(|group| {
        let mut fields = group.values.iter().flat_map(|value| return value.present());
        return fields.any(|field| return is_it(&field.address) || field.also.iter().any(|also| return is_it(also)));
    });
    if let Some(group) = on_sheet
    {
        return group.name.clone();
    }
    let block = loaded.row(address).map(|row| return row.block);
    let named = loaded.groups.iter().find(|(number, _)| return Some(*number) == block);
    return named.map_or_else(|| return "Other fields".to_string(), |(_, name)| return name.trim().to_string());
}

/// A value as its field tells it: a name, yes or no, or the number itself.
fn value_in_words(loaded: &SaveEditorLoaded, address: &str, value: &str) -> String
{
    if value.is_empty()
    {
        return "(empty)".to_string();
    }
    let is_it = |field: &&SheetField| return field.address == address || field.also.iter().any(|also| return also == address);
    let mut named = loaded.sheet.groups.iter().flat_map(|group| return &group.values);
    let told = named.find_map(|known| return Some(known.in_words(known.present().find(is_it)?, value)));
    return told.unwrap_or_else(|| return value.to_string());
}

fn marked_row(mark: &ItemMark, progress: Option<&ProgressLayout>) -> ReviewRow
{
    let category = progress.and_then(|progress| return progress.categories.iter().find(|category| return category.id == mark.category));
    let item = category.and_then(|category| return category.items.iter().find(|item| return item.id == mark.item));
    let told = |done: bool| return if done { "done" } else { "not done" }.to_string();
    return ReviewRow {
        group: category.map_or_else(|| return mark.category.clone(), |category| return category.name.clone()),
        name: item.map_or_else(|| return mark.item.clone(), |item| return item.name.clone()),
        old: told(!mark.done),
        new: told(mark.done),
        change: ReviewedChange::Mark { category: mark.category.clone(), item: mark.item.clone() },
    };
}
