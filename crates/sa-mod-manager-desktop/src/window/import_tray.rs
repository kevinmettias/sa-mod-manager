//! The packages that were brought to the Import page: what each would put into the
//! game, and how far it has come.

use super::file_tree::{FileWish, ListedFiles};
use super::panel_load::PanelLoad;
use super::readme_proposal::ReadmeProposal;
use crate::prelude::{ContentCategory, ContentEntry, ContentIndex, DownloadedPackage, PackageOption, PackageOutline, entries_of_newcomer, humanize_mod_name};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

/// How long the list of the downloads is kept while its page is looked at. A
/// download that has just ended is there without anybody asking for it.
const DOWNLOADS_KEPT: Duration = Duration::from_secs(4);

/// How far a package has come.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum TrayStep
{
    /// It is still to be read.
    #[default]
    Waiting,
    Reading,
    /// What it brings is known.
    Ready,
    /// Why it cannot be imported.
    Refused(String),
    /// Its import was asked for, and waits until the one before it has ended.
    Asked { switch_on: bool },
    Importing { switch_on: bool },
    /// The library has it, with this id.
    Done(String),
}

/// How a package is to be read. What is known of it is about this.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ReadWish
{
    /// Kept in memory alone, and never written down.
    pub(crate) password: String,
    /// The parts that were chosen. `None` as long as nobody has chosen: then those
    /// that the package names, or that were chosen for the mod earlier.
    pub(crate) options: Option<BTreeSet<String>>,
}

/// What is shown of a package.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum PackageSide
{
    #[default]
    Files,
    LeftOut,
    Texts,
    Advice,
    Steps,
}

/// The mods that are on, as far as a change of them changes the comparison.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Present
{
    order: Vec<String>,
    files: usize,
    /// How many files a rule of the profile decides.
    claimed: usize,
}

/// The files of a package beside those of the mods that are on.
pub(crate) struct Comparison
{
    /// What it was compared with.
    subject: Present,
    pub(crate) entries: Vec<ContentEntry>,
    pub(crate) names: BTreeMap<String, String>,
    pub(crate) listed: ListedFiles,
    /// The mods that bring some of the same files, and how many of them.
    pub(crate) shared: Vec<(String, usize)>,
    /// What kinds of files these are, the largest number first.
    pub(crate) kinds: Vec<(ContentCategory, usize)>,
}

/// A package that was read.
pub(crate) struct KnownPackage
{
    pub(crate) outline: PackageOutline,
    /// What its texts say about where to put files.
    pub(crate) proposals: Vec<ReadmeProposal>,
    pub(crate) comparison: Option<Comparison>,
}

impl KnownPackage
{
    pub(crate) fn new(outline: PackageOutline, proposals: Vec<ReadmeProposal>) -> Self
    {
        return Self { outline, proposals, comparison: None };
    }

    /// Compare its files with those of the mods that are on, unless that is done.
    /// `order` has the mods of the profile, and `mods` the names of all by their ids.
    pub(crate) fn compare(&mut self, order: &[String], index: Option<&ContentIndex>, mods: &BTreeMap<String, String>)
    {
        let entries = index.map_or(&[][..], |index| return index.entries.as_slice());
        let subject = Present {
            order: order.to_vec(),
            files: entries.len(),
            claimed: entries.iter().filter(|entry| return !entry.claims.is_empty()).count(),
        };
        if self.comparison.as_ref().is_some_and(|known| return known.subject == subject)
        {
            return;
        }
        let id = &self.outline.mod_id;
        let entries = entries_of_newcomer(index, id, &self.outline.files, order);
        let mut names = mods.clone();
        names.insert(id.clone(), self.outline.display.title.clone());
        let loader = index.map(|index| return index.categories.loader_folders());
        let listed = ListedFiles::of(FileWish::default(), &entries, &names, &[], loader);
        self.comparison = Some(Comparison { subject, shared: shared_with(&entries, id), kinds: kinds_of(&entries), entries, names, listed });
    }

    /// Whether nothing of it gets into the game until one of its parts is chosen.
    pub(crate) fn needs_choice(&self) -> bool
    {
        return !self.outline.options.is_empty() && self.outline.files.iter().all(|file| return file.target.is_none());
    }

    /// The files that stay in the library, as texts and parts that were left out do.
    pub(crate) fn left_out(&self) -> usize
    {
        return self.outline.files.iter().filter(|file| return file.target.is_none()).count();
    }

    pub(crate) fn bytes(&self) -> u64
    {
        return self.outline.files.iter().map(|file| return file.bytes).fold(0, u64::saturating_add);
    }
}

fn shared_with(entries: &[ContentEntry], id: &str) -> Vec<(String, usize)>
{
    let mut counts: BTreeMap<&String, usize> = BTreeMap::new();
    for other in entries.iter().flat_map(|entry| return &entry.providers).filter(|other| return other.as_str() != id)
    {
        let count = counts.entry(other).or_default();
        *count = count.saturating_add(1);
    }
    return most_first(counts.into_iter().map(|(other, count)| return (other.clone(), count)).collect());
}

fn kinds_of(entries: &[ContentEntry]) -> Vec<(ContentCategory, usize)>
{
    let mut kinds: Vec<(ContentCategory, usize)> = Vec::new();
    for entry in entries
    {
        match kinds.iter_mut().find(|(kind, _)| return *kind == entry.category)
        {
            Some((_, count)) => *count = count.saturating_add(1),
            None => kinds.push((entry.category.clone(), 1)),
        }
    }
    return most_first(kinds);
}

fn most_first<Item>(mut counted: Vec<(Item, usize)>) -> Vec<(Item, usize)>
{
    counted.sort_by_key(|(_, count)| return std::cmp::Reverse(*count));
    return counted;
}

/// A package on the page.
#[derive(Default)]
pub(crate) struct TrayPackage
{
    pub(crate) path: PathBuf,
    pub(crate) wish: ReadWish,
    pub(crate) step: TrayStep,
    /// What was read of it last. It stays while it is read again.
    pub(crate) known: Option<Box<KnownPackage>>,
    pub(crate) side: PackageSide,
    /// The folders of its files that somebody opened or closed.
    pub(crate) folds: BTreeMap<String, bool>,
}

impl TrayPackage
{
    /// Its name: that of the file, until the package says it.
    pub(crate) fn title(&self) -> String
    {
        if let Some(known) = &self.known
        {
            return known.outline.display.title.clone();
        }
        let is_folder = self.path.is_dir();
        let name = if is_folder { self.path.file_name() } else { self.path.file_stem() };
        return humanize_mod_name(&name.unwrap_or_default().to_string_lossy());
    }

    /// It cannot be imported. The reason need not repeat where the package lies.
    pub(crate) fn refuse(&mut self, reason: &str)
    {
        let path = self.path.display().to_string();
        let name = self.path.file_name().map_or_else(|| return path.clone(), |name| return name.to_string_lossy().to_string());
        let own = [path.replace('/', "\\"), path.replace('\\', "/"), path];
        let reason = own.iter().filter(|own| return !own.is_empty()).fold(reason.to_string(), |reason, own| return reason.replace(own, &name));
        self.step = TrayStep::Refused(reason);
    }

    /// Whether an import of it can be asked for.
    pub(crate) fn is_ready(&self) -> bool
    {
        return self.step == TrayStep::Ready;
    }

    /// Whether nothing is left to decide before its import.
    pub(crate) fn is_settled(&self) -> bool
    {
        return self.is_ready() && !self.known.as_ref().is_some_and(|known| return known.needs_choice());
    }

    /// Read it again, because it is to be read in another way.
    pub(crate) fn read_again(&mut self, wish: ReadWish)
    {
        self.wish = wish;
        self.step = TrayStep::Waiting;
    }

    /// Whether a part of it is chosen. While it is read again the last choice counts.
    pub(crate) fn is_chosen(&self, option: &PackageOption) -> bool
    {
        return self.wish.options.as_ref().map_or(option.is_taken, |chosen| return chosen.contains(&option.source));
    }

    /// Take a part of it, or leave it out. The others stay as they are now, but for
    /// those that bring the same files.
    pub(crate) fn choose_option(&mut self, source: &str, is_taken: bool)
    {
        let Some(known) = &self.known else
        {
            return;
        };
        let is_wanted = |option: &&PackageOption| {
            if option.source == source
            {
                return is_taken;
            }
            let is_replaced = is_taken && option.alternatives.iter().any(|other| return other == source);
            return self.is_chosen(option) && !is_replaced;
        };
        let options = known.outline.options.iter().filter(is_wanted).map(|option| return option.source.clone()).collect();
        self.read_again(ReadWish { options: Some(options), ..self.wish.clone() });
    }
}

/// A package that is read now.
pub(crate) struct RunningRead
{
    pub(crate) path: PathBuf,
    pub(crate) wish: ReadWish,
    pub(crate) receiver: Receiver<Result<PackageOutline, String>>,
}

/// The packages in the folder that a browser saves into.
#[derive(Default)]
pub(crate) struct DownloadList
{
    /// Another folder than the one of Windows.
    pub(crate) folder: Option<PathBuf>,
    pub(crate) search: String,
    /// Where the packages are, and the newest first. `None` until they were read.
    pub(crate) packages: Option<(PathBuf, Vec<DownloadedPackage>)>,
    /// Why the folder could not be read.
    pub(crate) failure: Option<String>,
    pub(crate) load: PanelLoad<(PathBuf, Vec<DownloadedPackage>)>,
    pub(crate) revision: u64,
    read_at: Option<Instant>,
}

impl DownloadList
{
    /// How long until the folder is to be read again; nothing left when it is now.
    pub(crate) fn rest(&self) -> Duration
    {
        return self.read_at.map_or(Duration::ZERO, |read_at| return DOWNLOADS_KEPT.saturating_sub(read_at.elapsed()));
    }

    /// Read the folder again now.
    pub(crate) fn renew(&mut self)
    {
        self.read_at = None;
    }

    pub(crate) fn begin(&mut self)
    {
        self.read_at = Some(Instant::now());
        self.revision = self.revision.wrapping_add(1);
    }
}

#[derive(Default)]
pub(crate) struct ImportTray
{
    pub(crate) packages: Vec<TrayPackage>,
    /// The one that is looked at.
    pub(crate) picked: Option<PathBuf>,
    pub(crate) reading: Option<RunningRead>,
    /// The game folder that the packages were read for.
    pub(crate) game: PathBuf,
    pub(crate) downloads: DownloadList,
}

impl ImportTray
{
    /// An empty page that lists the packages of this folder, or those of the usual one.
    pub(crate) fn with_downloads_in(folder: Option<PathBuf>) -> Self
    {
        return Self { downloads: DownloadList { folder, ..DownloadList::default() }, ..Self::default() };
    }

    /// Put a package on the page, and look at it. One that is there already is only looked at.
    pub(crate) fn bring(&mut self, path: PathBuf)
    {
        if self.package(&path).is_none()
        {
            self.packages.push(TrayPackage { path: path.clone(), ..TrayPackage::default() });
        }
        self.picked = Some(path);
    }

    /// Take a package off the page. Nothing happens to its file.
    pub(crate) fn put_away(&mut self, path: &Path)
    {
        let place = self.packages.iter().position(|package| return is_same(&package.path, path));
        self.packages.retain(|package| return !is_same(&package.path, path));
        if self.picked.as_ref().is_some_and(|picked| return is_same(picked, path))
        {
            let next = place.unwrap_or(0).min(self.packages.len().saturating_sub(1));
            self.picked = self.packages.get(next).map(|package| return package.path.clone());
        }
    }

    /// Take the packages that are in the library, or that cannot be imported, off the page.
    pub(crate) fn put_done_away(&mut self)
    {
        let done: Vec<PathBuf> = self
            .packages
            .iter()
            .filter(|package| return matches!(package.step, TrayStep::Done(_) | TrayStep::Refused(_)))
            .map(|package| return package.path.clone())
            .collect();
        for path in done
        {
            self.put_away(&path);
        }
    }

    pub(crate) fn package(&self, path: &Path) -> Option<&TrayPackage>
    {
        return self.packages.iter().find(|package| return is_same(&package.path, path));
    }

    pub(crate) fn package_mut(&mut self, path: &Path) -> Option<&mut TrayPackage>
    {
        return self.packages.iter_mut().find(|package| return is_same(&package.path, path));
    }

    pub(crate) fn picked_package(&self) -> Option<&TrayPackage>
    {
        return self.picked.as_ref().and_then(|path| return self.package(path));
    }

    /// The packages that were read and wait for a decision.
    pub(crate) fn undecided(&self) -> usize
    {
        return self.packages.iter().filter(|package| return package.is_ready()).count();
    }

    /// The packages that can go in as they are.
    pub(crate) fn settled(&self) -> usize
    {
        return self.packages.iter().filter(|package| return package.is_settled()).count();
    }

    /// Whether a package or the folder of the downloads is read now, or is about to be.
    pub(crate) fn is_working(&self) -> bool
    {
        let has_folder = self.downloads.folder.is_some() && self.downloads.packages.is_none() && self.downloads.failure.is_none();
        return self.reading.is_some() || self.next_to_read().is_some() || has_folder;
    }

    /// Whether one of them is on its way into the library.
    pub(crate) fn is_importing(&self) -> bool
    {
        return self.packages.iter().any(|package| return matches!(package.step, TrayStep::Importing { .. }));
    }

    /// The next one to be read: the one that is looked at comes first.
    pub(crate) fn next_to_read(&self) -> Option<&TrayPackage>
    {
        let is_waiting = |package: &&TrayPackage| return package.step == TrayStep::Waiting;
        return self.picked_package().filter(is_waiting).or_else(|| return self.packages.iter().find(is_waiting));
    }

    /// The next one to be imported, and whether the profile is to have it on.
    pub(crate) fn next_to_import(&self) -> Option<(PathBuf, bool)>
    {
        return self.packages.iter().find_map(|package| {
            let TrayStep::Asked { switch_on } = package.step else
            {
                return None;
            };
            return Some((package.path.clone(), switch_on));
        });
    }

    /// Take what a read has found, once it has ended. What was read in a way that
    /// nobody wants any more is dropped; the package waits for its next turn.
    pub(crate) fn take_read(&mut self, prepare: impl FnOnce(PackageOutline) -> KnownPackage)
    {
        let Some(reading) = &self.reading else
        {
            return;
        };
        let result = match reading.receiver.try_recv()
        {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("The package could not be read; the log has the details.".to_string()),
        };
        let Some(RunningRead { path, wish, .. }) = self.reading.take() else
        {
            return;
        };
        let Some(package) = self.package_mut(&path).filter(|package| return package.wish == wish && package.step == TrayStep::Reading) else
        {
            return;
        };
        match result
        {
            Err(reason) => package.refuse(&reason),
            Ok(outline) =>
            {
                package.known = Some(Box::new(prepare(outline)));
                package.step = TrayStep::Ready;
            }
        }
    }

    /// Another game was opened: what the packages bring is another thing there.
    pub(crate) fn follow_game(&mut self, game: PathBuf)
    {
        if self.game == game
        {
            return;
        }
        self.game = game;
        self.packages.retain(|package| return !matches!(package.step, TrayStep::Done(_)));
        for package in &mut self.packages
        {
            package.known = None;
            package.read_again(ReadWish { options: None, ..package.wish.clone() });
        }
        if self.picked_package().is_none()
        {
            self.picked = self.packages.first().map(|package| return package.path.clone());
        }
        self.downloads.renew();
    }
}

/// Windows takes two spellings of a path for one.
fn is_same(one: &Path, other: &Path) -> bool
{
    let folded = |path: &Path| return path.to_string_lossy().replace('/', "\\").to_lowercase();
    return one == other || folded(one) == folded(other);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::EffectiveDisplay;

    fn outline(title: &str, options: &[(&str, bool)]) -> PackageOutline
    {
        let options = options.iter().map(|(source, is_taken)| {
            // Those with one letter in front stand for each other.
            let is_same = |other: &str| return other != *source && [other, *source].iter().all(|name| return name.get(1..2) == Some("-"));
            let alternatives = options.iter().map(|(other, _)| return *other).filter(|other| return is_same(other)).map(str::to_string).collect();
            return PackageOption { source: (*source).to_string(), files: 1, is_taken: *is_taken, alternatives };
        });
        return PackageOutline {
            mod_id: title.to_lowercase(),
            display: EffectiveDisplay { title: title.to_string(), ..EffectiveDisplay::default() },
            files: Vec::new(),
            options: options.collect(),
            texts: Vec::new(),
            steps: Vec::new(),
            instructions: Vec::new(),
            insights: Vec::new(),
            warnings: Vec::new(),
            notes: Vec::new(),
            needs_review: false,
            is_known: false,
        };
    }

    /// Lets the tray take a read that has ended.
    fn read(tray: &mut ImportTray, result: Result<PackageOutline, String>)
    {
        let (path, wish) = tray.next_to_read().map(|package| return (package.path.clone(), package.wish.clone())).expect("one waits");
        let (sender, receiver) = std::sync::mpsc::channel();
        tray.package_mut(&path).expect("it is there").step = TrayStep::Reading;
        tray.reading = Some(RunningRead { path, wish, receiver });
        sender.send(result).expect("somebody listens");
        tray.take_read(|outline| return KnownPackage::new(outline, Vec::new()));
    }

    #[test]
    fn a_package_stands_on_the_page_once_and_the_one_looked_at_is_read_first()
    {
        let mut tray = ImportTray::default();
        tray.bring(PathBuf::from("D:/mods/Roads.zip"));
        tray.bring(PathBuf::from("D:/mods/cars.zip"));
        tray.bring(PathBuf::from("d:\\mods\\roads.zip"));
        assert_eq!(tray.packages.len(), 2);
        assert_eq!(tray.next_to_read().expect("one waits").title(), "Roads");
        read(&mut tray, Ok(outline("Wet Roads", &[])));
        assert_eq!((tray.undecided(), tray.picked_package().expect("picked").title()), (1, "Wet Roads".to_string()));
        read(&mut tray, Err("no mod in it".to_string()));
        assert_eq!(tray.packages.last().expect("two").step, TrayStep::Refused("no mod in it".to_string()));
        tray.put_away(Path::new("D:/mods/roads.zip"));
        assert_eq!(tray.picked.as_deref(), Some(Path::new("D:/mods/cars.zip")), "the next one is looked at");
        tray.put_away(Path::new("D:/mods/cars.zip"));
        assert_eq!((tray.picked.clone(), tray.packages.len()), (None, 0));
    }

    #[test]
    fn another_choice_of_parts_is_read_again_and_an_old_answer_does_not_count()
    {
        let mut tray = ImportTray::default();
        tray.bring(PathBuf::from("roads.zip"));
        read(&mut tray, Ok(outline("Roads", &[("Rain", true), ("Snow", false)])));
        let path = PathBuf::from("roads.zip");
        tray.package_mut(&path).expect("there").choose_option("Snow", true);
        let wish = tray.next_to_read().expect("it is read again").wish.clone();
        assert_eq!(wish.options, Some(BTreeSet::from(["Rain".to_string(), "Snow".to_string()])));

        // While that is read, somebody leaves the first part out.
        let (sender, receiver) = std::sync::mpsc::channel();
        tray.package_mut(&path).expect("there").step = TrayStep::Reading;
        tray.reading = Some(RunningRead { path: path.clone(), wish, receiver });
        tray.package_mut(&path).expect("there").choose_option("Rain", false);
        sender.send(Ok(outline("Roads", &[("Rain", true), ("Snow", true)]))).expect("somebody listens");
        tray.take_read(|outline| return KnownPackage::new(outline, Vec::new()));
        assert!(tray.reading.is_none());
        assert_eq!(tray.package(&path).expect("there").step, TrayStep::Waiting, "it waits for its next turn");
    }

    #[test]
    fn a_part_that_brings_the_same_files_takes_the_place_of_the_other()
    {
        let mut tray = ImportTray::default();
        tray.bring(PathBuf::from("roads.zip"));
        read(&mut tray, Ok(outline("Roads", &[("2-low", true), ("4-high", false), ("Snow", true)])));
        let package = tray.package_mut(Path::new("roads.zip")).expect("there");
        package.choose_option("4-high", true);
        assert_eq!(package.wish.options, Some(BTreeSet::from(["4-high", "Snow"].map(str::to_string))));
        package.choose_option("4-high", false);
        assert_eq!(package.wish.options, Some(BTreeSet::from(["Snow".to_string()])), "neither has to be taken");
    }

    #[test]
    fn a_refusal_names_the_file_and_not_where_it_lies()
    {
        let mut package = TrayPackage { path: PathBuf::from("D:/mods/roads.zip"), ..TrayPackage::default() };
        package.refuse("D:\\mods\\roads.zip is damaged");
        assert_eq!(package.step, TrayStep::Refused("roads.zip is damaged".to_string()));
    }

    #[test]
    fn another_game_reads_the_packages_again_and_forgets_what_is_done()
    {
        let mut tray = ImportTray::default();
        tray.follow_game(PathBuf::from("one"));
        tray.bring(PathBuf::from("done.zip"));
        tray.bring(PathBuf::from("roads.zip"));
        tray.package_mut(Path::new("done.zip")).expect("there").step = TrayStep::Done("done".to_string());
        tray.package_mut(Path::new("roads.zip")).expect("there").step = TrayStep::Asked { switch_on: true };
        assert_eq!(tray.next_to_import(), Some((PathBuf::from("roads.zip"), true)));
        tray.follow_game(PathBuf::from("one"));
        assert_eq!(tray.packages.len(), 2);
        tray.follow_game(PathBuf::from("another"));
        let left: Vec<(&Path, &TrayStep)> = tray.packages.iter().map(|package| return (package.path.as_path(), &package.step)).collect();
        assert_eq!(left, [(Path::new("roads.zip"), &TrayStep::Waiting)]);
    }
}
