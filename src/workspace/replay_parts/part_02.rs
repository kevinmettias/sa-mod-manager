
pub(crate) fn replay_report(
    trace: &ReplayTrace,
    output: Option<&Path>,
    simulated: Option<ReplayInputState>,
) -> ReplayReport
{
    let mut report = ReplayReport {
        path: trace.path.clone(),
        profile: trace.profile.clone(),
        events: trace.events.len(),
        duration_millis: trace.duration_millis,
        digest: trace.digest.clone(),
        output: output.map(|path| path.display().to_string()),
        simulated,
        ..Default::default()
    };
    for event in &trace.events
    {
        match &event.kind
        {
            ReplayEventKind::Arrival { .. } => report.arrivals += 1,
            ReplayEventKind::Stick { .. } => report.sticks += 1,
            ReplayEventKind::Trigger { .. } => report.triggers += 1,
            ReplayEventKind::Pointer { .. } => report.pointers += 1,
            ReplayEventKind::Click { .. } => report.clicks += 1,
        }
    }
    return report;
}

/// A consumer of the ordered stream. A test double, a JSONL writer or an
/// external runner can implement this without knowing the trace format.
pub(crate) trait ReplaySink
{
    fn apply(&mut self, event: &ReplayEvent) -> Result<(), AppError>;
}

pub(crate) fn replay_into(
    trace: &ReplayTrace,
    sink: &mut dyn ReplaySink,
) -> Result<(), AppError>
{
    for event in &trace.events
    {
        sink.apply(event)?;
    }
    return Ok(());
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
struct ReplaySimulation
{
    state: ReplayInputState,
}

impl ReplaySink for ReplaySimulation
{
    fn apply(&mut self, event: &ReplayEvent) -> Result<(), AppError>
    {
        self.state.apply(event);
        return Ok(());
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the replay under judgment is what these name.
    const SAMPLE_EVENT_COUNT: usize = 6;
    const SAMPLE_DURATION_MILLIS: u64 = 2500;
    const SAMPLE_STATE_EVENTS: usize = 8;
    const SAMPLE_HORIZONTAL: f64 = 0.5;
    const SAMPLE_VERTICAL: f64 = -0.25;
    const SAMPLE_TRIGGER: f64 = 0.8;
    const SAMPLE_POINT_X: f64 = 10.0;
    const SAMPLE_POINT_Y: f64 = 20.0;

    #[test]
    fn orders_interleaved_streams_and_produces_a_stable_digest()
    {
        let root = test_fixture("order");
        let trace = root.join("trace.json");
        fs::write(
            &trace,
            r#"{
                "profile": "pad",
                "arrivals": [
                    {"token": "start", "at": "0"},
                    {"token": "jump", "at": "2000000000"}
                ],
                "sticks": [{"side": "Left", "horizontal": 0.5, "vertical": -0.25, "at": "1000000000"}],
                "triggers": [{"trigger": "RightTrigger", "depth": 0.8, "at": "500000000"}],
                "pointers": [{"x": 10.0, "y": 20.0, "at": "1500000000"}],
                "clicks": [{"Left": {"at": "2500000000"}}]
            }"#,
        )
        .fixture("write trace");
        let replay = read_replay_trace(&trace).fixture("read replay");
        assert_eq!(replay.events.len(), SAMPLE_EVENT_COUNT);
        let labels: Vec<&str> = replay.events.iter().map(|event| event.kind.label()).collect();
        assert_eq!(
            labels,
            ["arrival", "trigger", "stick", "pointer", "arrival", "click"]
        );
        assert_eq!(replay.duration_millis, SAMPLE_DURATION_MILLIS);
        let again = read_replay_trace(&trace).fixture("read again");
        assert_eq!(replay.digest, again.digest);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_non_chronological_stream_is_refused()
    {
        let root = test_fixture("backwards");
        let trace = root.join("trace.json");
        fs::write(
            &trace,
            r#"{"profile":"pad","arrivals":[{"token":"a","at":"2"},{"token":"b","at":"1"}]}"#,
        )
        .fixture("write trace");
        let error = read_replay_trace(&trace).expect_err("backwards trace is refused");
        assert!(error.to_string().contains("backwards") || error.to_string().contains("chronological"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn simulation_applies_presses_releases_and_axes()
    {
        let root = test_fixture("simulate");
        let trace = root.join("trace.json");
        fs::write(
            &trace,
            r#"{
                "profile": "pad",
                "arrivals": [
                    {"token": {"Jump": {}, "phase": "pressed", "origin": "observed"}, "at": "0"},
                    {"token": {"Jump": {}, "phase": "released", "origin": "observed"}, "at": "10"},
                    {"token": {"Fire": {}, "phase": "pressed"}, "at": "20"},
                    {"token": "opaque", "at": "30"}
                ],
                "sticks": [{"side": "Left", "horizontal": 0.5, "vertical": -0.25, "at": "5"}],
                "triggers": [{"trigger": "RightTrigger", "depth": 0.8, "at": "6"}],
                "pointers": [{"x": 10.0, "y": 20.0, "at": "7"}],
                "clicks": [{"Left": {"at": "8"}}]
            }"#,
        )
        .fixture("write trace");
        let replay = read_replay_trace(&trace).fixture("read replay");

        let state = simulate_replay(&replay).fixture("simulate");

        assert_eq!(state.events, SAMPLE_STATE_EVENTS);
        assert!(!state.held.contains("Jump"), "a released button is not held");
        assert!(state.held.contains("Fire"), "a pressed button stays held");
        assert_eq!(
            state.sticks.get("Left"),
            Some(&ReplayStick {
                horizontal: SAMPLE_HORIZONTAL,
                vertical: SAMPLE_VERTICAL
            })
        );
        assert_eq!(state.triggers.get("RightTrigger"), Some(&SAMPLE_TRIGGER));
        assert_eq!(state.pointer, Some(ReplayPoint { x: SAMPLE_POINT_X, y: SAMPLE_POINT_Y }));
        assert_eq!(state.clicks, 1);
        assert_eq!(
            state.unresolved_arrivals, 1,
            "a token without a phase is counted, never guessed"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_sink_receives_every_event_in_order()
    {
        struct Collect(Vec<String>);
        impl ReplaySink for Collect
        {
            fn apply(&mut self, event: &ReplayEvent) -> Result<(), AppError>
            {
                self.0.push(event.kind.label().to_string());
                return Ok(());
            }
        }
        let root = test_fixture("sink");
        let trace = root.join("trace.json");
        fs::write(
            &trace,
            r#"{"profile":"pad","arrivals":[{"token":"a","at":"0"}],"pointers":[{"x":1.0,"y":2.0,"at":"1"}]}"#,
        )
        .fixture("write trace");
        let replay = read_replay_trace(&trace).fixture("read replay");
        let mut sink = Collect(Vec::new());
        replay_into(&replay, &mut sink).fixture("replay");
        assert_eq!(sink.0, ["arrival", "pointer"]);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn test_fixture(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-replay-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        if root.exists()
        {
            fs::remove_dir_all(&root).fixture("remove old fixture");
        }
        fs::create_dir_all(&root).fixture("create fixture");
        return root;
    }
}
