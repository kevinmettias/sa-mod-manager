//! The look of the window in one place: its colours, its type and its spacing.
//! A view asks for a colour by what it is for, and never writes one down.

use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Shadow, Stroke, TextStyle};
use std::path::PathBuf;
use std::sync::{Arc, LazyLock};

/// The corners of a card, of a control and of a small mark.
pub(crate) const CARD_CORNER: u8 = 10;
pub(crate) const CONTROL_CORNER: u8 = 7;

/// The sizes of text, from a figure that is read first to a note.
pub(crate) const DISPLAY_SIZE: f32 = 30.0;
pub(crate) const TITLE_SIZE: f32 = 20.0;
pub(crate) const SUBTITLE_SIZE: f32 = 15.5;
pub(crate) const BODY_SIZE: f32 = 14.0;
pub(crate) const SMALL_SIZE: f32 = 12.5;
pub(crate) const TINY_SIZE: f32 = 11.0;

/// The style that holds the heavier face. It is missing where no heavier face
/// was found, and the body's own face stands in.
static STRONG_FACE: LazyLock<TextStyle> = LazyLock::new(|| return TextStyle::Name("strong-face".into()));

const STRONG_FAMILY: &str = "strong";

/// What the window's colours are for.
pub(crate) struct Colors
{
    /// Behind everything.
    pub(crate) window: Color32,
    /// The bars and panels at the edges.
    pub(crate) surface: Color32,
    /// Cards and controls on them.
    pub(crate) raised: Color32,
    pub(crate) hovered: Color32,
    pub(crate) pressed: Color32,
    /// A field that is typed into, and the empty part of a bar.
    pub(crate) sunken: Color32,
    pub(crate) line: Color32,
    pub(crate) text: Color32,
    pub(crate) muted: Color32,
    pub(crate) faint: Color32,
    pub(crate) accent: Color32,
    /// Text on the accent.
    pub(crate) on_accent: Color32,
    /// The accent as the ground of something that is chosen.
    pub(crate) chosen: Color32,
    pub(crate) done: Color32,
    pub(crate) warning: Color32,
    pub(crate) danger: Color32,
}

const DARK: Colors = Colors {
    window: Color32::from_rgb(13, 16, 21),
    surface: Color32::from_rgb(19, 23, 30),
    raised: Color32::from_rgb(27, 33, 42),
    hovered: Color32::from_rgb(37, 45, 57),
    pressed: Color32::from_rgb(46, 56, 71),
    sunken: Color32::from_rgb(10, 13, 17),
    line: Color32::from_rgb(40, 48, 60),
    text: Color32::from_rgb(230, 235, 242),
    muted: Color32::from_rgb(160, 172, 188),
    faint: Color32::from_rgb(120, 132, 149),
    accent: Color32::from_rgb(90, 169, 255),
    on_accent: Color32::from_rgb(8, 20, 36),
    chosen: Color32::from_rgb(27, 54, 87),
    done: Color32::from_rgb(66, 196, 133),
    warning: Color32::from_rgb(245, 185, 80),
    danger: Color32::from_rgb(242, 109, 109),
};

const LIGHT: Colors = Colors {
    window: Color32::from_rgb(241, 244, 248),
    surface: Color32::from_rgb(252, 253, 254),
    raised: Color32::from_rgb(255, 255, 255),
    hovered: Color32::from_rgb(232, 239, 247),
    pressed: Color32::from_rgb(218, 229, 242),
    sunken: Color32::from_rgb(231, 235, 241),
    line: Color32::from_rgb(214, 221, 230),
    text: Color32::from_rgb(24, 32, 43),
    muted: Color32::from_rgb(76, 90, 108),
    faint: Color32::from_rgb(103, 117, 135),
    accent: Color32::from_rgb(20, 98, 194),
    on_accent: Color32::from_rgb(255, 255, 255),
    chosen: Color32::from_rgb(212, 229, 250),
    done: Color32::from_rgb(22, 128, 78),
    warning: Color32::from_rgb(160, 98, 0),
    danger: Color32::from_rgb(190, 45, 45),
};

impl Colors
{
    pub(crate) fn of(visuals: &egui::Visuals) -> &'static Self
    {
        return Self::of_theme(visuals.dark_mode);
    }

    fn of_theme(is_dark: bool) -> &'static Self
    {
        return if is_dark { &DARK } else { &LIGHT };
    }
}

/// The colours of the theme `ui` is drawn in.
pub(crate) fn colors(ui: &egui::Ui) -> &'static Colors
{
    return Colors::of(ui.visuals());
}

/// The heavier face at a size.
pub(crate) fn strong_font(style: &egui::Style, size: f32) -> FontId
{
    let family = style.text_styles.get(&STRONG_FACE).map_or(FontFamily::Proportional, |font| return font.family.clone());
    return FontId::new(size, family);
}

/// Text in the heavier face and the strongest colour.
pub(crate) fn strong(ui: &egui::Ui, text: impl Into<String>, size: f32) -> egui::RichText
{
    return egui::RichText::new(text).font(strong_font(ui.style(), size)).color(colors(ui).text);
}

pub(crate) fn muted(ui: &egui::Ui, text: impl Into<String>) -> egui::RichText
{
    return egui::RichText::new(text).size(SMALL_SIZE).color(colors(ui).muted);
}

/// Load the faces into a new window. The system's own faces are read from its
/// fonts folder; where they are not there, those of the toolkit stay.
pub(crate) fn install(context: &egui::Context)
{
    let mut fonts = FontDefinitions::default();
    let mut add = |name: &str, file: &str| -> bool {
        let Some(bytes) = system_font(file) else
        {
            return false;
        };
        fonts.font_data.insert(name.to_string(), Arc::new(FontData::from_owned(bytes)));
        return true;
    };
    let has_text = add("system-text", "segoeui.ttf");
    let has_strong = add("system-strong", "seguisb.ttf");
    let has_signs = add("system-signs", "seguisym.ttf");
    for family in [FontFamily::Proportional, FontFamily::Monospace]
    {
        let faces = fonts.families.entry(family.clone()).or_default();
        if has_text && family == FontFamily::Proportional
        {
            faces.insert(0, "system-text".to_string());
        }
        // Signs that no other face has, such as arrows and dots.
        if has_signs
        {
            faces.push("system-signs".to_string());
        }
    }
    let mut strong = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    if has_strong
    {
        strong.insert(0, "system-strong".to_string());
    }
    fonts.families.insert(FontFamily::Name(STRONG_FAMILY.into()), strong);
    context.set_fonts(fonts);
    context.data_mut(|data| data.insert_temp(faces_id(), true));
}

fn faces_id() -> egui::Id
{
    return egui::Id::new("theme_faces");
}

/// One face of the system; `None` on a system without it.
fn system_font(file: &str) -> Option<Vec<u8>>
{
    let system: PathBuf = std::env::var_os("SystemRoot")?.into();
    return std::fs::read(system.join("Fonts").join(file)).ok();
}

/// Give the window its colours, type and spacing. Cheap while nothing changed,
/// so it is asked for on every frame.
pub(crate) fn apply(context: &egui::Context, is_dark: bool)
{
    let applied_id = egui::Id::new("theme_applied");
    if context.data(|data| return data.get_temp::<bool>(applied_id)) == Some(is_dark)
    {
        return;
    }
    let has_faces = context.data(|data| return data.get_temp::<bool>(faces_id())).unwrap_or(false);
    let theme = if is_dark { egui::Theme::Dark } else { egui::Theme::Light };
    context.set_theme(theme);
    context.set_style_of(theme, style(is_dark, has_faces));
    context.data_mut(|data| data.insert_temp(applied_id, is_dark));
}

fn style(is_dark: bool, has_faces: bool) -> egui::Style
{
    let mut style = egui::Style { visuals: visuals(is_dark), ..Default::default() };
    let strong = if has_faces { FontFamily::Name(STRONG_FAMILY.into()) } else { FontFamily::Proportional };
    style.text_styles = [
        (TextStyle::Heading, FontId::new(TITLE_SIZE, strong.clone())),
        (TextStyle::Body, FontId::proportional(BODY_SIZE)),
        (TextStyle::Button, FontId::proportional(BODY_SIZE)),
        (TextStyle::Small, FontId::proportional(SMALL_SIZE)),
        (TextStyle::Monospace, FontId::monospace(SMALL_SIZE)),
        (STRONG_FACE.clone(), FontId::new(BODY_SIZE, strong)),
    ]
    .into();
    let spacing = &mut style.spacing;
    spacing.item_spacing = egui::vec2(8.0, 6.0);
    spacing.button_padding = egui::vec2(10.0, 4.0);
    spacing.interact_size = egui::vec2(36.0, 26.0);
    spacing.icon_width = 17.0;
    spacing.icon_width_inner = 10.0;
    spacing.menu_margin = Margin::same(8);
    spacing.window_margin = Margin::same(14);
    spacing.tooltip_width = 420.0;
    spacing.combo_height = 420.0;
    spacing.scroll = egui::style::ScrollStyle { bar_width: 9.0, floating_allocated_width: 9.0, ..egui::style::ScrollStyle::floating() };
    style.animation_time = 0.12;
    return style;
}

fn visuals(is_dark: bool) -> egui::Visuals
{
    let colors = Colors::of_theme(is_dark);
    let mut visuals = if is_dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    let corner = CornerRadius::same(CONTROL_CORNER);
    let widget = |fill: Color32, edge: Color32, text: Color32| {
        return egui::style::WidgetVisuals {
            bg_fill: fill,
            weak_bg_fill: fill,
            bg_stroke: Stroke::new(1.0_f32, edge),
            corner_radius: corner,
            fg_stroke: Stroke::new(1.2_f32, text),
            expansion: 0.0,
        };
    };
    visuals.widgets.noninteractive = widget(colors.surface, colors.line, colors.text);
    visuals.widgets.inactive = widget(colors.raised, colors.line, colors.text);
    visuals.widgets.hovered = widget(colors.hovered, colors.faint, colors.text);
    visuals.widgets.active = widget(colors.pressed, colors.accent, colors.text);
    visuals.widgets.open = widget(colors.hovered, colors.line, colors.text);
    // Weak text, and everything on a control that is off, is halfway to this.
    visuals.widgets.noninteractive.weak_bg_fill = if is_dark { Color32::from_rgb(48, 57, 70) } else { Color32::from_rgb(196, 205, 216) };
    visuals.selection.bg_fill = colors.chosen;
    visuals.selection.stroke = Stroke::new(1.0_f32, colors.accent);
    visuals.hyperlink_color = colors.accent;
    visuals.faint_bg_color = colors.raised;
    visuals.extreme_bg_color = colors.sunken;
    visuals.code_bg_color = colors.sunken;
    visuals.warn_fg_color = colors.warning;
    visuals.error_fg_color = colors.danger;
    visuals.window_fill = colors.surface;
    visuals.window_stroke = Stroke::new(1.0_f32, colors.line);
    visuals.window_corner_radius = CornerRadius::same(CARD_CORNER);
    visuals.menu_corner_radius = CornerRadius::same(CARD_CORNER);
    visuals.panel_fill = colors.window;
    let shade = Color32::from_black_alpha(if is_dark { 110 } else { 40 });
    visuals.window_shadow = Shadow { offset: [0, 8], blur: 28, spread: 0, color: shade };
    visuals.popup_shadow = Shadow { offset: [0, 4], blur: 16, spread: 0, color: shade };
    visuals.striped = false;
    visuals.slider_trailing_fill = true;
    return visuals;
}

/// The colour of a mark as the colour of words: as it is on the dark ground, and
/// deeper on the light one, where a bright mark is seen and bright words are
/// not read.
pub(crate) fn ink(ui: &egui::Ui, mark: Color32) -> Color32
{
    return if ui.visuals().dark_mode { mark } else { deepened(mark) };
}

/// The contrast that the rules of the web ask of words.
const READABLE: f32 = 4.5;

/// As deep as words have to be on the light grounds, and no deeper: a blue stays
/// a blue.
fn deepened(mark: Color32) -> Color32
{
    let steps = [0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8].map(|part| return mixed(mark, LIGHT.text, part));
    return steps.into_iter().find(|ink| return contrast(*ink, LIGHT.window) >= READABLE).unwrap_or(LIGHT.text);
}

/// How bright a colour looks, as the contrast rules of the web measure it.
fn luminance(color: Color32) -> f32
{
    let linear = egui::Rgba::from(color);
    return 0.2126 * linear.r() + 0.7152 * linear.g() + 0.0722 * linear.b();
}

fn contrast(one: Color32, other: Color32) -> f32
{
    let (one, other) = (luminance(one) + 0.05, luminance(other) + 0.05);
    return one.max(other) / one.min(other);
}

/// `part` of the way from one colour to another.
pub(crate) fn mixed(from: Color32, to: Color32, part: f32) -> Color32
{
    return from.lerp_to_gamma(to, part);
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn text_can_be_read_on_every_ground_in_both_themes()
    {
        for colors in [&DARK, &LIGHT]
        {
            for ground in [colors.window, colors.surface, colors.raised, colors.hovered]
            {
                assert!(contrast(colors.text, ground) >= 7.0, "text on {ground:?}");
                assert!(contrast(colors.muted, ground) >= 4.5, "muted text on {ground:?}");
            }
            assert!(contrast(colors.faint, colors.surface) >= 4.5, "faint text");
            assert!(contrast(colors.on_accent, colors.accent) >= 4.5, "text on the accent");
            assert!(contrast(colors.text, colors.chosen) >= 7.0, "text on what is chosen");
        }
    }

    #[test]
    fn bright_marks_become_words_that_can_be_read()
    {
        for mark in [Color32::from_rgb(255, 204, 64), Color32::from_rgb(196, 168, 108), Color32::from_rgb(222, 98, 108)]
        {
            assert!(contrast(mark, DARK.surface) >= 4.5, "{mark:?} in the dark");
            assert!(contrast(deepened(mark), LIGHT.window) >= READABLE, "{mark:?} in the light");
        }
        assert_eq!(deepened(LIGHT.accent), LIGHT.accent, "what can be read keeps its colour");
        assert!(contrast(LIGHT.accent, LIGHT.chosen) >= READABLE, "a hit of the search on the chosen line");
    }

    #[test]
    fn a_window_without_faces_of_its_own_still_draws_strong_text()
    {
        let context = egui::Context::default();
        apply(&context, true);
        let _ = context.run(egui::RawInput::default(), |context| {
            egui::CentralPanel::default().show(context, |ui| {
                ui.label(strong(ui, "Strong", TITLE_SIZE));
                ui.heading("Heading");
            });
        });
        assert!(context.style().visuals.dark_mode);
    }
}
