/// The deferred separator effects one rendered slot can request.
struct SeparatorOutcomeSinks<'a>
{
    collapse: &'a mut Option<String>,
    start_edit: &'a mut Option<String>,
    rename: &'a mut Option<(String, String)>,
    remove: &'a mut Option<String>,
    movement: &'a mut Option<(String, usize)>,
}

/// Fold one slot's outcome into the effects applied after the list is drawn.
fn apply_separator_outcome(outcome: SeparatorOutcome, sinks: SeparatorOutcomeSinks<'_>)
{
    if let Some(value) = outcome.collapse
    {
        *sinks.collapse = Some(value);
    }
    if let Some(value) = outcome.start_edit
    {
        *sinks.start_edit = Some(value);
    }
    if let Some(value) = outcome.rename
    {
        *sinks.rename = Some(value);
    }
    if let Some(value) = outcome.remove
    {
        *sinks.remove = Some(value);
    }
    if let Some(value) = outcome.movement
    {
        *sinks.movement = Some(value);
    }
}
