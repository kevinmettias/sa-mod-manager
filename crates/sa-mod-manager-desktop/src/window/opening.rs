//! The window until its game is read. That takes a moment when Windows still has the files
//! in memory, and seconds when it has not. The game is read while the graphics start, and
//! when it takes longer the window is there and says so.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread::JoinHandle;
use std::time::Duration;
use eframe::egui::{self, Align2, FontId, Rect, Vec2, pos2};
use super::ManagerWindow;
use crate::preferences::UiPreferences;
use crate::theme::{self, Colors};
use crate::views::paint_program_mark;

/// The window waits so long for the game before it shows itself without: a picture that is
/// gone at once only flickers.
const UNSAID: Duration = Duration::from_millis(400);

const MARK_SIDE: f32 = 64.0;
const SPINNER_SIDE: f32 = 18.0;
const LINE_SPACE: f32 = 26.0;

/// The most of the window that the line below its name takes.
const LINE_SHARE: f32 = 0.8;

/// What is to be done with the window before it is shown.
type Settle = Box<dyn FnOnce(&mut ManagerWindow)>;

/// A game that is read on a thread of its own.
pub(super) struct GameRead
{
    ready: Receiver<ManagerWindow>,
    reader: Option<JoinHandle<()>>,
}

impl GameRead
{
    pub(super) fn begin(game_root: PathBuf, preferences: UiPreferences) -> Self
    {
        let (sender, ready) = channel();
        let reader = std::thread::spawn(move || {
            // The window may have been closed meanwhile; then nobody wants it.
            let _ = sender.send(ManagerWindow::new(game_root, preferences));
        });
        return Self { ready, reader: Some(reader) };
    }

    /// The window with the game in it, as soon as there is one.
    fn wait(&mut self, longest: Duration) -> Option<ManagerWindow>
    {
        return match self.ready.recv_timeout(longest)
        {
            Ok(window) => Some(window),
            Err(RecvTimeoutError::Timeout) => None,
            // It broke off, and that ends the program as it would without a thread.
            Err(RecvTimeoutError::Disconnected) => match self.reader.take().map(JoinHandle::join)
            {
                Some(Err(reason)) => std::panic::resume_unwind(reason),
                _ => None,
            },
        };
    }
}

pub(super) enum OpeningWindow
{
    Reading { game: GameRead, settle: Option<Settle>, told: String, is_dark: bool },
    Open(Box<ManagerWindow>),
}

impl OpeningWindow
{
    pub(super) fn new(game: GameRead, game_root: &Path, is_dark: bool, settle: Settle) -> Self
    {
        // Its proper name is known once it was read. Until then the folder has to do.
        let name = game_root.file_name().map_or_else(|| return game_root.display().to_string(), |name| return name.to_string_lossy().into_owned());
        let mut opening = Self::Reading { game, settle: Some(settle), told: format!("Opening {name}"), is_dark };
        opening.follow(UNSAID);
        return opening;
    }

    /// Show the game once it was read.
    fn follow(&mut self, longest: Duration) -> Option<&mut ManagerWindow>
    {
        if let Self::Reading { game, settle, .. } = self
        {
            let mut window = game.wait(longest)?;
            if let Some(settle) = settle.take()
            {
                settle(&mut window);
            }
            *self = Self::Open(Box::new(window));
        }
        return self.open();
    }

    fn open(&mut self) -> Option<&mut ManagerWindow>
    {
        return if let Self::Open(window) = self { Some(window) } else { None };
    }
}

impl eframe::App for OpeningWindow
{
    fn raw_input_hook(&mut self, context: &egui::Context, input: &mut egui::RawInput)
    {
        if let Some(window) = self.open()
        {
            window.raw_input_hook(context, input);
        }
    }

    fn update(&mut self, context: &egui::Context, frame: &mut eframe::Frame)
    {
        if let Some(window) = self.follow(Duration::ZERO)
        {
            window.update(context, frame);
            return;
        }
        if let Self::Reading { told, is_dark, .. } = self
        {
            theme::apply(context, *is_dark);
            say_what_is_opened(context, told);
        }
    }

    fn on_exit(&mut self)
    {
        if let Some(window) = self.open()
        {
            window.on_exit();
        }
    }
}

/// The program's sign in the middle, with what it is busy with below it.
fn say_what_is_opened(context: &egui::Context, told: &str)
{
    let colors = Colors::of(&context.style().visuals);
    egui::CentralPanel::default().frame(egui::Frame::new().fill(colors.window)).show(context, |ui| {
        let room = ui.max_rect();
        let middle = pos2(room.center().x, room.center().y - 40.0);
        paint_program_mark(ui.painter(), Rect::from_center_size(middle, Vec2::splat(MARK_SIDE)), colors);
        let below = |step: f32| return pos2(middle.x, middle.y + MARK_SIDE * 0.5 + step);
        let painter = ui.painter();
        painter.text(below(30.0), Align2::CENTER_CENTER, "SA Mod Manager", theme::strong_font(ui.style(), theme::TITLE_SIZE), colors.text);
        let mut line = egui::text::LayoutJob::simple_singleline(told.to_string(), FontId::proportional(theme::BODY_SIZE), colors.muted);
        line.wrap = egui::text::TextWrapping::truncate_at_width(room.width() * LINE_SHARE);
        let line = ui.fonts(|fonts| return fonts.layout_job(line));
        let place = Align2::CENTER_CENTER.anchor_size(below(30.0 + LINE_SPACE), line.size());
        painter.galley(place.min, line, colors.muted);
        let spinner = Rect::from_center_size(below(36.0 + LINE_SPACE * 2.0), Vec2::splat(SPINNER_SIDE));
        egui::Spinner::new().color(colors.accent).paint_at(ui, spinner);
    });
}

#[cfg(test)]
mod tests
{
    use super::*;
    use std::time::Instant;

    fn frame_of(opening: &mut OpeningWindow, context: &egui::Context) -> String
    {
        let mut frame = eframe::Frame::_new_kittest();
        let output = context.run(egui::RawInput::default(), |context| eframe::App::update(opening, context, &mut frame));
        let texts = output.shapes.into_iter().filter_map(|shape| {
            return if let egui::Shape::Text(text) = shape.shape { Some(text.galley.text().to_string()) } else { None };
        });
        return texts.collect::<Vec<_>>().join("\n");
    }

    #[test]
    fn a_game_that_takes_long_is_named_until_it_was_read()
    {
        let root = crate::test_support::test_fixture_root("opening-window");
        std::fs::create_dir_all(&root).expect("create the game folder");
        let (sender, ready) = channel();
        let game = GameRead { ready, reader: None };
        let settle: Settle = Box::new(|window| window.status = "settled".to_string());
        let mut opening = OpeningWindow::new(game, Path::new("D:/Games/San Andreas"), true, settle);
        let context = egui::Context::default();
        theme::install(&context);
        let told = frame_of(&mut opening, &context);
        assert!(told.contains("SA Mod Manager") && told.contains("Opening San Andreas"), "{told}");
        assert!(opening.open().is_none());
        sender.send(ManagerWindow::new(root.clone(), UiPreferences::default())).expect("somebody waits for it");
        assert_eq!(opening.follow(Duration::ZERO).map(|window| return window.status.clone()).as_deref(), Some("settled"));
        std::fs::remove_dir_all(&root).expect("remove the game folder");
    }

    #[test]
    fn a_game_that_is_read_soon_is_there_from_the_first_picture()
    {
        let (sender, ready) = channel();
        let root = crate::test_support::test_fixture_root("opening-soon");
        std::fs::create_dir_all(&root).expect("create the game folder");
        sender.send(ManagerWindow::new(root.clone(), UiPreferences::default())).expect("somebody waits for it");
        let begun = Instant::now();
        let mut opening = OpeningWindow::new(GameRead { ready, reader: None }, &root, true, Box::new(|_| {}));
        assert!(opening.open().is_some() && begun.elapsed() < UNSAID);
        std::fs::remove_dir_all(&root).expect("remove the game folder");
    }
}
