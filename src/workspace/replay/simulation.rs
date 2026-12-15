//! The input-state model a replay leaves behind and the sink that builds it.

use super::{Serialize, BTreeSet, BTreeMap, ReplayEvent, ReplayEventKind, ReplayTrace, AppError, replay_into, ReplaySink};

/// One stick's latest position.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub(crate) struct ReplayStick
{
    pub(crate) horizontal: f64,
    pub(crate) vertical: f64,
}

/// The latest pointer position.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub(crate) struct ReplayPoint
{
    pub(crate) x: f64,
    pub(crate) y: f64,
}

/// The input state a replay leaves behind.
///
/// This is the manager's whole execution model: no game receives the events,
/// but every event is applied to one deterministic state, so a caller can see
/// what the trace would have held down and where its axes ended. An arrival
/// whose token does not say whether it was pressed or released stays visible
/// as an unresolved count rather than being guessed.
#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct ReplayInputState
{
    pub(crate) events: usize,
    pub(crate) held: BTreeSet<String>,
    pub(crate) sticks: BTreeMap<String, ReplayStick>,
    pub(crate) triggers: BTreeMap<String, f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) pointer: Option<ReplayPoint>,
    pub(crate) clicks: u64,
    pub(crate) unresolved_arrivals: u64,
}

impl ReplayInputState
{
    pub(super) fn apply(&mut self, event: &ReplayEvent)
    {
        self.events = self.events.saturating_add(1);
        match &event.kind
        {
            ReplayEventKind::Arrival { token } => self.apply_arrival(token),
            ReplayEventKind::Stick {
                side,
                horizontal,
                vertical,
            } =>
            {
                self.sticks.insert(
                    side.clone(),
                    ReplayStick {
                        horizontal: *horizontal,
                        vertical: *vertical,
                    },
                );
            }
            ReplayEventKind::Trigger { trigger, depth } =>
            {
                self.triggers.insert(trigger.clone(), *depth);
            }
            ReplayEventKind::Pointer { x, y } =>
            {
                self.pointer = Some(ReplayPoint { x: *x, y: *y });
            }
            ReplayEventKind::Click { .. } => self.clicks = self.clicks.saturating_add(1),
        }
    }

    /// Apply a canonical arrival token. A token the shape does not resolve to a
    /// press or a release is counted, never guessed.
    pub(super) fn apply_arrival(&mut self, token: &str)
    {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(token)
        else
        {
            self.unresolved_arrivals = self.unresolved_arrivals.saturating_add(1);
            return;
        };
        let Some(object) = value.as_object()
        else
        {
            self.unresolved_arrivals = self.unresolved_arrivals.saturating_add(1);
            return;
        };
        let phase = object
            .get("phase")
            .and_then(serde_json::Value::as_str)
            .map(str::to_ascii_lowercase);
        let name = object
            .keys()
            .find(|key| return key.as_str() != "phase" && key.as_str() != "origin");
        match (phase.as_deref(), name)
        {
            (Some("pressed"), Some(name)) =>
            {
                self.held.insert(name.clone());
            }
            (Some("released"), Some(name)) =>
            {
                self.held.remove(name);
            }
            _ => self.unresolved_arrivals = self.unresolved_arrivals.saturating_add(1),
        }
    }
}

/// Apply every event to the manager's input-state model and return the state
/// the trace leaves behind.
pub(crate) fn simulate_replay(trace: &ReplayTrace) -> Result<ReplayInputState, AppError>
{
    let mut simulation = ReplaySimulation::default();
    replay_into(trace, &mut simulation)?;
    return Ok(simulation.state);
}

#[derive(Default)]
pub(super) struct ReplaySimulation
{
    pub(super) state: ReplayInputState,
}

impl ReplaySink for ReplaySimulation
{
    fn apply(&mut self, event: &ReplayEvent) -> Result<(), AppError>
    {
        self.state.apply(event);
        return Ok(());
    }
}
