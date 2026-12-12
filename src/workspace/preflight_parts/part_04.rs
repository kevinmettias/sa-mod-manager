
/// Whether a manual payload lives inside an option folder the package has not
/// selected. Such a step applies only if that option is chosen, so it does not
/// make an otherwise empty package deployable today.
fn payload_inside_unselected_option(config: &ModConfigJson, payload: &ManualPayload) -> bool
{
    let path = normalize_path(&payload.path).to_ascii_lowercase();
    let selected: BTreeSet<String> = config
        .included_options
        .iter()
        .map(|option| normalize_path(option).to_ascii_lowercase())
        .collect();
    return config.available_options.iter().any(|option| {
        let option = normalize_path(option).to_ascii_lowercase();
        !option.is_empty() && !selected.contains(&option) && path_matches_option(&path, &option)
    });
}

#[cfg(test)]
mod tests
{
    use super::*;
    include!("sections/part_01.rs");
    include!("sections/part_02.rs");
    include!("sections/part_03.rs");
    include!("sections/part_04.rs");
    include!("sections/part_05.rs");
    include!("sections/part_06.rs");
    include!("sections/part_07.rs");
    include!("sections/part_08.rs");
    include!("sections/part_09.rs");
    include!("sections/part_10.rs");
    include!("sections/part_11.rs");
    include!("sections/part_12.rs");
    include!("sections/part_13.rs");
    include!("sections/part_14.rs");
    include!("sections/part_15.rs");
    include!("sections/part_16.rs");
    include!("sections/part_17.rs");
    include!("sections/part_18.rs");
    include!("sections/part_19.rs");
    include!("sections/part_20.rs");
}

#[cfg(test)]
#[path = "../preflight_tests_extra.rs"]
mod tests_extra;
