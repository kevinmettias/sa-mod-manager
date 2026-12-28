#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UiTab
{
    Home,
    Profiles,
    Mods,
    Content,
    Loader,
    Import,
    Run,
    Telemetry,
    Health,
    Saves,
    Completion,
    Map,
    Steam,
    Game,
}

impl UiTab
{
    pub(crate) const ALL: [UiTab; 14] =
    [
        UiTab::Home,
        UiTab::Profiles,
        UiTab::Mods,
        UiTab::Content,
        UiTab::Loader,
        UiTab::Import,
        UiTab::Run,
        UiTab::Telemetry,
        UiTab::Health,
        UiTab::Saves,
        UiTab::Completion,
        UiTab::Map,
        UiTab::Steam,
        UiTab::Game,
    ];

    /// Whether the page is about the profile's mods, which then stand beside
    /// it. The other pages have the window to themselves.
    pub(crate) fn is_beside_mods(self) -> bool
    {
        return matches!(self, UiTab::Content | UiTab::Mods | UiTab::Loader | UiTab::Import);
    }

    /// Stable identifier used when persisting the last-open tab between sessions.
    pub fn as_key(self) -> &'static str
    {
        return match self {
            UiTab::Home => "home",
            UiTab::Profiles => "profiles",
            UiTab::Mods => "mods",
            UiTab::Content => "content",
            UiTab::Loader => "loader",
            UiTab::Import => "import",
            UiTab::Run => "run",
            UiTab::Telemetry => "telemetry",
            UiTab::Health => "health",
            UiTab::Saves => "saves",
            UiTab::Completion => "completion",
            UiTab::Map => "map",
            UiTab::Steam => "steam",
            UiTab::Game => "game",
        };
    }

    /// Restore a tab from its persisted key, ignoring anything unrecognized.
    pub fn from_key(key: &str) -> Option<Self>
    {
        return Self::ALL
            .into_iter()
            .find(|tab| return tab.as_key() == key);
    }
}
