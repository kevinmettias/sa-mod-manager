#[derive(Clone, Copy, PartialEq, Eq)]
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
    Game,
}

impl UiTab
{
    pub(crate) const ALL: [UiTab; 13] =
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
        UiTab::Game,
    ];

    /// Whether the tab takes the whole window instead of the right pane.
    pub(crate) fn fills_window(self) -> bool
    {
        return matches!(self, UiTab::Completion | UiTab::Map);
    }

    /// Stable identifier used when persisting the last-open tab between sessions.
    pub(crate) fn as_key(self) -> &'static str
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
            UiTab::Game => "game",
        };
    }

    /// Restore a tab from its persisted key, ignoring anything unrecognized.
    pub(crate) fn from_key(key: &str) -> Option<Self>
    {
        return Self::ALL
            .into_iter()
            .find(|tab| return tab.as_key() == key);
    }
}
