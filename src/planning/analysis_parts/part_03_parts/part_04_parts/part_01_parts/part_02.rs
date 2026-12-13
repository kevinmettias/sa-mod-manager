
/// Whether the sentence explicitly quotes the folder it names. Prose that
/// describes choices ("options (Waxed or Pubic Hair)") can also resolve to one
/// source at high confidence; only an explicit, quoted folder instruction is
/// strong enough to override the alternative grouping.
fn has_quoted_source_name(instruction: &ReadmeInstruction) -> bool
{
    let Some(source) = instruction.source.as_deref() else {
        return false;
    };
    // A quoted name is the source's last component; a quoted path
    // ("Speedo/Extras") its last components.
    let wanted = path_component_words(source);
    return quoted_spans_in_text(&instruction.text).iter().any(|quoted| {
        let named = path_component_words(quoted);
        return !named.is_empty() && wanted.ends_with(&named);
    });
}

/// Within one install target, a candidate whose files overlap another's but
/// that ships fewer files is an overlay (an alternate texture beside the base
/// pack). Operations apply in candidate order, so an overlay must run after
/// the pack it overlays; otherwise the base overwrites the chosen overlay's
/// file.
fn order_overlay_candidates(candidates: &mut [InstallCandidate])
{
    let mut overlays: BTreeSet<String> = BTreeSet::new();
    for (index, candidate) in candidates.iter().enumerate()
    {
        for other in candidates.iter().skip(index + 1)
        {
            if candidate.target_strategy != other.target_strategy
            {
                continue;
            }
            if shared_relative_files(candidate, other) == 0
            {
                continue;
            }
            let smaller = match candidate.file_count.cmp(&other.file_count)
            {
                std::cmp::Ordering::Less => candidate,
                std::cmp::Ordering::Greater => other,
                std::cmp::Ordering::Equal => continue,
            };
            overlays.insert(smaller.source_root.to_ascii_lowercase());
        }
    }
    if overlays.is_empty()
    {
        return;
    }
    candidates.sort_by(|left, right| {
        let left_overlay = overlays.contains(&left.source_root.to_ascii_lowercase());
        let right_overlay = overlays.contains(&right.source_root.to_ascii_lowercase());
        return left_overlay.cmp(&right_overlay);
    });
}

fn shared_relative_files(left: &InstallCandidate, right: &InstallCandidate) -> usize
{
    let left_files: BTreeSet<String> = left
        .file_paths
        .iter()
        .map(|path| relative_to_source(path, &left.source_root))
        .collect();
    return right
        .file_paths
        .iter()
        .filter(|path| {
            let relative = relative_to_source(path, &right.source_root);
            left_files.contains(&relative)
        })
        .count();
}

fn relative_to_source(path: &str, source: &str) -> String
{
    let path = normalize_path(path);
    let source = normalize_path(source);
    let relative = path
        .strip_prefix(&(source.clone() + "/"))
        .unwrap_or(&path);
    return relative.to_ascii_lowercase();
}

struct GameTreeMirror
{
    source: String,
    strategy: String,
    component: Option<Component>,
}

/// A path below a variant root that mirrors the game tree
/// ("(settings)/2- Medium/CLEO/Urbanize/Urbanize.ini"): the copy source is the
/// tree's own folder so `Urbanize/…` stays under CLEO. A tree folder at the
/// package root is not a mirror (index 0).
fn game_tree_mirror(path: &str) -> Option<GameTreeMirror>
{
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    for (index, part) in parts.iter().enumerate()
    {
        if index == 0
        {
            continue;
        }
        let lower = part.to_ascii_lowercase();
        let (strategy, component, include_segment) = match lower.as_str()
        {
            "cleo" => ("cleo", Some(Component::Cleo), true),
            "modloader" => ("modloader", None, true),
            "data" | "models" | "text" | "anim" | "audio" => (".", None, false),
            _ => continue,
        };
        let source = if include_segment
        {
            parts[..=index].join("/")
        }
        else
        {
            parts[..index].join("/")
        };
        return Some(GameTreeMirror {
            source,
            strategy: strategy.to_string(),
            component,
        });
    }
    return None;
}
