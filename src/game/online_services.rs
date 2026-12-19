//! Whether a game has official online services and which launch arguments verifiably start it offline.

#[cfg(test)]
use super::GameAdapterId;

impl GameAdapterId
{
    /// Whether the game ships an official online component the manager must
    /// keep a single-player profile away from. Vanilla San Andreas is
    /// single-player only; the other in-scope games have official online modes.
    pub(crate) fn has_online_services(self) -> bool
    {
        return !matches!(self, GameAdapterId::GtaSa);
    }

    /// Launch arguments the game's own documentation verifies as offline mode.
    /// An empty list means "not verified": a single-player managed launch is
    /// refused instead of guessing. GTA V's `-scofflineonly` is documented by
    /// Rockstar support ("Launching Grand Theft Auto V on PC in offline mode",
    /// and the full command-line parameter list); the other games have no
    /// verified offline switch.
    pub(crate) fn verified_offline_launch_arguments(self) -> &'static [&'static str]
    {
        return match self
        {
            GameAdapterId::GtaV => &["-scofflineonly"],
            _ => &[],
        };
    }
}
