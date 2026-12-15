#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum UiTab
{
    Home,
    Profiles,
    Mods,
    Content,
    ModLoader,
    Import,
    Run,
    Telemetry,
    Health,
    Saves,
    Completion,
    Map,
    Game,
}

impl UiTab
{
    /// Stable identifier used when persisting the last-open tab between sessions.
    pub(crate) fn as_key(self) -> &'static str
    {
        return match self {
            UiTab::Home => "home",
            UiTab::Profiles => "profiles",
            UiTab::Mods => "mods",
            UiTab::Content => "content",
            UiTab::ModLoader => "modloader",
            UiTab::Import => "import",
            UiTab::Run => "run",
            UiTab::Telemetry => "telemetry",
            UiTab::Health => "health",
            UiTab::Saves => "saves",
            UiTab::Completion => "completion",
            UiTab::Map => "map",
            UiTab::Game => "game",
        };
    }

    /// Restore a tab from its persisted key, ignoring anything unrecognized.
    pub(crate) fn from_key(key: &str) -> Option<Self>
    {
        return match key {
            "home" => Some(UiTab::Home),
            "profiles" => Some(UiTab::Profiles),
            "mods" => Some(UiTab::Mods),
            "content" => Some(UiTab::Content),
            "modloader" => Some(UiTab::ModLoader),
            "import" => Some(UiTab::Import),
            "run" => Some(UiTab::Run),
            "telemetry" => Some(UiTab::Telemetry),
            "health" => Some(UiTab::Health),
            "saves" => Some(UiTab::Saves),
            "completion" => Some(UiTab::Completion),
            "map" => Some(UiTab::Map),
            "game" => Some(UiTab::Game),
            _ => None,
        };
    }
}
