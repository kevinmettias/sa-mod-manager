//! Bringing packages in: reading what each would bring, importing them one after
//! another, the list of the downloads, and Vortex downloads.

use eframe::egui;
use super::super::super::window::{ImportEnd, KnownPackage, ManagerWindow, ReadWish, RunningRead, TaskResult, TrayStep};
use super::{
    AppError, BTreeSet, CommandOptions, OptionSelection, Path, PathBuf, RootRefresh, VortexImportOptions, acquire_run_lock,
    clear_archive_password, import_package_with_options, import_vortex_downloads, readme_proposals_from, set_archive_password,
    set_mod_config_review,
};
use crate::prelude::{PackageOutline, ProfileModActivation, downloads_folder, import_chosen_options, outline_package, packages_in_folder};

/// The options of an import with the parts that were chosen, and how they count.
fn options_for(game_root: PathBuf, profile: String, wish: &ReadWish) -> (CommandOptions, OptionSelection)
{
    let selection = if wish.options.is_some() { OptionSelection::Exactly } else { OptionSelection::DeclaredOnly };
    let options = CommandOptions {
        game_root,
        profile,
        includes: wish.options.clone().unwrap_or_default(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    return (options, selection);
}

/// Hand the password to the unpacker, for this process only. It is never written down.
fn use_password(password: &str)
{
    if password.is_empty()
    {
        clear_archive_password();
    }
    else
    {
        set_archive_password(password.to_string());
    }
}

impl ManagerWindow
{
    /// Go on with what the Import page waits for: a read that has ended, the next
    /// import whose turn it is, or the next package to be read. One thing at a time,
    /// since the unpacker knows one password.
    pub(crate) fn advance_imports(&mut self, context: &egui::Context)
    {
        self.import.follow_game(self.game_root());
        self.import.take_read(|outline| {
            let proposals = readme_proposals_from(&outline.instructions);
            return KnownPackage::new(outline, proposals);
        });
        if self.import.reading.is_some() || self.import.is_importing()
        {
            return;
        }
        if let Some((path, switch_on)) = self.import.next_to_import()
        {
            // Another task may take as long as somebody plays.
            if !self.is_busy()
            {
                self.start_import(context, path, switch_on);
            }
            return;
        }
        let next = self.import.next_to_read().map(|package| return (package.path.clone(), package.wish.clone()));
        if let Some((path, wish)) = next
        {
            self.start_read(context, path, wish);
        }
    }

    fn start_read(&mut self, context: &egui::Context, path: PathBuf, wish: ReadWish)
    {
        let (options, selection) = options_for(self.game_root(), self.selected_profile.clone(), &wish);
        let (sender, receiver) = std::sync::mpsc::channel();
        let (package, password, context) = (path.clone(), wish.password.clone(), context.clone());
        std::thread::spawn(move || {
            use_password(&password);
            let read: Result<PackageOutline, String> = outline_package(&package, &options, selection).map_err(|err| return err.to_string());
            // The window may have been closed meanwhile; then nobody wants it.
            let _ = sender.send(read);
            context.request_repaint();
        });
        if let Some(package) = self.import.package_mut(&path)
        {
            package.step = TrayStep::Reading;
        }
        self.import.reading = Some(RunningRead { path, wish, receiver });
    }

    fn start_import(&mut self, context: &egui::Context, path: PathBuf, switch_on: bool)
    {
        let (game_root, profile) = (self.game_root(), self.selected_profile.clone());
        let Some(package) = self.import.package_mut(&path) else
        {
            return;
        };
        package.step = TrayStep::Importing { switch_on };
        let title = package.title();
        let password = package.wish.password.clone();
        let (options, selection) = options_for(game_root, profile, &package.wish);
        self.spawn_task(context, &format!("importing {title}"), move || {
            use_password(&password);
            // Serialize with runs and cleanup, so an import cannot race a materialize.
            let result = acquire_run_lock(&options.game_root).and_then(|_lock| {
                return match selection
                {
                    OptionSelection::Exactly => import_chosen_options(&path, &options),
                    _ => import_package_with_options(&path, &options, selection, RootRefresh::Keep),
                };
            });
            return TaskResult::Import(ImportEnd { package: path, result });
        });
    }

    /// Ask for the import of a package. It begins when the ones before it have ended.
    pub(crate) fn ask_for_import(&mut self, path: &Path, switch_on: bool)
    {
        if let Some(package) = self.import.package_mut(path).filter(|package| return package.is_ready())
        {
            package.step = TrayStep::Asked { switch_on };
        }
    }

    /// Ask for every package that can go in as it is, in the order they stand in.
    pub(crate) fn ask_for_every_import(&mut self, switch_on: bool)
    {
        let ready: Vec<PathBuf> =
            self.import.packages.iter().filter(|package| return package.is_settled()).map(|package| return package.path.clone()).collect();
        for path in ready
        {
            self.ask_for_import(&path, switch_on);
        }
    }

    pub(crate) fn finish_import(&mut self, end: ImportEnd)
    {
        let ImportEnd { package: path, result } = end;
        // Another game may have been opened meanwhile, which has its own list.
        let imported = self.import.package(&path).and_then(|package| {
            let TrayStep::Importing { switch_on } = package.step else
            {
                return None;
            };
            return package.known.as_ref().map(|known| return (known.outline.mod_id.clone(), package.title(), switch_on));
        });
        self.import.downloads.renew();
        if let Err(err) = result
        {
            if let Some(package) = self.import.package_mut(&path)
            {
                package.refuse(&err.to_string());
            }
            self.record_error(err);
            return;
        }
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
            return;
        }
        let Some((id, title, switch_on)) = imported else
        {
            self.status = "imported a package".to_string();
            return;
        };
        if let Some(package) = self.import.package_mut(&path)
        {
            package.step = TrayStep::Done(id.clone());
        }
        self.status = format!("imported {title}");
        if switch_on
        {
            self.switch_mod_on(&id);
        }
    }

    /// Let the profile have the mod on, whether or not it knew it.
    pub(crate) fn switch_mod_on(&mut self, id: &str)
    {
        match self.is_mod_on(id)
        {
            Some(true) =>
            {}
            Some(false) => self.set_mod_activation(id, ProfileModActivation::Enabled),
            None => self.add_mod_to_profile(id),
        }
    }

    /// Whether the mod is on in the open profile, or `None` when it is not part of it.
    pub(crate) fn is_mod_on(&self, id: &str) -> Option<bool>
    {
        let profile = self.state.selected_profile.as_ref()?;
        return profile.mods.iter().find(|entry| return entry.id.eq_ignore_ascii_case(id)).map(|entry| return entry.enabled);
    }

    /// Let a mod run whose kind of package somebody has to look at first.
    pub(crate) fn approve_mod(&mut self, id: &str)
    {
        let id = id.to_string();
        self.run_action("the mod may run now", |game_root| {
            return set_mod_config_review(game_root, &id, crate::model::ReviewState::Approved).map(|_| ());
        });
    }

    /// Keep the list of the downloads up to date while its page is looked at.
    pub(crate) fn watch_downloads(&mut self, context: &egui::Context)
    {
        match self.import.downloads.load.take_finished()
        {
            Some(Ok(packages)) =>
            {
                self.import.downloads.packages = Some(packages);
                self.import.downloads.failure = None;
            }
            Some(Err(reason)) => self.import.downloads.failure = Some(reason),
            None =>
            {}
        }
        let rest = self.import.downloads.rest();
        if !rest.is_zero()
        {
            context.request_repaint_after(rest);
            return;
        }
        if self.import.downloads.load.is_running()
        {
            return;
        }
        let Some(folder) = self.import.downloads.folder.clone().or_else(|| return self.usual_downloads()) else
        {
            return;
        };
        let game_root = self.game_root();
        self.import.downloads.begin();
        let revision = self.import.downloads.revision;
        self.import.downloads.load.start_if_behind(context, revision, move || {
            let packages = packages_in_folder(&game_root, &folder).map_err(|err| return err.to_string())?;
            return Ok((folder, packages));
        });
    }

    /// The folder that Windows saves into. A picture of the window and a test do not
    /// look into it: what lies there is the user's own.
    fn usual_downloads(&self) -> Option<PathBuf>
    {
        return if self.is_picture() || cfg!(test) { None } else { downloads_folder() };
    }

    /// Import this game's Vortex downloads in the background. The game bucket
    /// is mapped from the adapter; archives stay in Vortex's downloads folder.
    pub(crate) fn import_vortex_downloads_now(&mut self, ctx: &egui::Context)
    {
        let game_root = self.game_root();
        self.spawn_task(ctx, "importing Vortex downloads", move || {
            let import_vortex_downloads_value: Result<_, AppError> = import_vortex_downloads(
                &game_root,
                &VortexImportOptions::default(),
            );
            TaskResult::VortexImported(import_vortex_downloads_value)
        });
    }
}
