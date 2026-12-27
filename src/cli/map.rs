//! `map`: the world map model, category counts and the `--marker` deep link.

use crate::capabilities::progress::{ItemStanding, ManualMarks};
use crate::capabilities::world_map::{
    MapMarker, MarkerState, WorldMapModel, load_world_map_model,
};
use crate::capabilities::world_map::route::{distance, stops_through, way_length};
use crate::prelude::{AppError, Path, PathBuf, fs};
use super::progress::{default_save, story_of};
use super::{default_game_root_path, print_json_report, usage_error};

#[derive(Debug)]
struct MapArguments
{
    save: Option<PathBuf>,
    marker: Option<String>,
    search: Option<String>,
    only_missing: bool,
    /// Only what can be done at this point of the story.
    now: bool,
    json: bool,
    open: bool,
    /// Only the markers of these categories; empty for all of them.
    categories: Vec<String>,
    /// List the missing markers as a way to go.
    route: bool,
    /// Where the way starts instead of where the player saved.
    from: Option<[f64; 2]>,
}

impl MapArguments
{
    /// What `--open` shows: the save and the marker this command names.
    fn window(&self) -> crate::ui::MapOpening
    {
        return crate::ui::MapOpening {
            save: self.save.clone().map(crate::reporting::absolute_path),
            marker: self.marker.clone(),
        };
    }
}

pub(super) fn handle_map_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let arguments = parse_map_arguments(arguments)?;
    let opening = arguments.window();
    let install_root = default_game_root_path();
    let (save, bytes, place) = match arguments.save
    {
        Some(save) =>
        {
            let bytes = fs::read(&save)
                .map_err(|err| AppError::Usage(format!("read save file {}: {err}", save.display())))?;
            let place = save.display().to_string();
            (save, bytes, place)
        }
        None =>
        {
            let save = default_save(&install_root)?;
            let place = save.place();
            (save.path, save.bytes, place)
        }
    };
    let codec_root = codec_game_root(&install_root);
    let marks = ManualMarks::default();
    let request = crate::capabilities::world_map::model::WorldMapLoadRequest {
        path: &save,
        game_root: &install_root,
        bytes: &bytes,
        install_root: &codec_root,
        marks: &marks,
        held_picture: None,
    };
    let Some(model) = load_world_map_model(&request)?
    else
    {
        return Err(AppError::Usage(format!(
            "no loaded package save layout matches {}",
            save.display()
        )));
    };
    if let Some(spec) = &arguments.marker
    {
        marker_for_link(&model, spec)?;
        if !arguments.open
        {
            return print_marker_link(&model, spec, arguments.json);
        }
    }
    if arguments.open
    {
        crate::ui::run_ui(Some(install_root), crate::ui::UiOpener::User, Some(opening))?;
        return Ok(());
    }
    for category in &arguments.categories
    {
        if !model.markers.iter().any(|marker| return marker.category == *category)
        {
            return Err(AppError::Usage(format!("this map has no category `{category}`")));
        }
    }
    let mut filtered = filtered_markers(&model, arguments.search.as_deref(), arguments.only_missing);
    if !arguments.categories.is_empty()
    {
        filtered.retain(|marker| return arguments.categories.contains(&marker.category));
    }
    if arguments.now
    {
        story_of(&model.progress)?;
        filtered.retain(|marker| return marker.can_be_done_now());
    }
    if arguments.route
    {
        return print_route(&model, &place, &filtered, arguments.from, arguments.json);
    }
    if arguments.json
    {
        let counts: Vec<serde_json::Value> = model
            .category_counts()
            .into_iter()
            .map(|(category, total, done, missing)| {
                serde_json::json!({
                    "category": category,
                    "total": total,
                    "done": done,
                    "missing": missing,
                    "placed": placed_markers(&model, category),
                })
            })
            .collect();
        let markers_json: Vec<&MapMarker> = filtered;
        let image = model.image.as_ref().map(|image| {
            serde_json::json!({
                "width": image.width,
                "height": image.height,
            })
        });
        print_json_report(&serde_json::json!({
            "package": model.package,
            "save": place,
            "calibrated": model.layout.transform.is_calibrated(),
            "uncalibrated_reason": model.layout.transform.uncalibrated_reason(),
            "image": image,
            "notes": model.notes(),
            "categories": counts,
            "markers": markers_json,
            "players": model.players,
        }))?;
        return Ok(());
    }
    println!("save: {place}");
    println!(
        "package: {} {} {}",
        model.package.id, model.package.version, model.package.content_identity
    );
    if let Some(image) = &model.image
    {
        println!("image: {}x{}", image.width, image.height);
    }
    if let Some(reason) = model.layout.transform.uncalibrated_reason()
    {
        println!("uncalibrated: {reason}");
    }
    for note in model.notes()
    {
        println!("note: {note}");
    }
    for player in &model.players
    {
        let [x, y] = player.world;
        println!(
            "{} {} [{x:.1}, {y:.1}]{}",
            player.name.as_deref().unwrap_or("player:"),
            if player.is_start { "goes on from" } else { "saved at" },
            in_area(player.area.as_deref())
        );
    }
    for (category, total, done, missing) in model.category_counts()
    {
        let placed = placed_markers(&model, category);
        println!(
            "{category}: {total} marker(s), {done} done, {missing} missing, {placed} with a position"
        );
    }
    for marker in filtered
    {
        let position = match marker.world
        {
            Some([x, y]) => format!(" [{x:.1}, {y:.1}]{}", in_area(marker.area.as_deref())),
            None => String::new(),
        };
        println!(
            "  {}:{}:{} {} ({}){}{}",
            marker.package,
            marker.category,
            marker.item_id,
            marker.item_name,
            if marker.is_perhaps_missing { "some are missing" } else { marker_state_name(marker.state) },
            position,
            when_in_words(marker)
        );
    }
    return Ok(());
}

/// When a marker's item can be done and what the package advises, to stand behind it.
fn when_in_words(marker: &MapMarker) -> String
{
    let hint = marker.standing.as_ref().and_then(ItemStanding::hint_and_advice);
    return hint.map_or_else(String::new, |hint| return format!(" — {hint}"));
}

/// The way through the missing markers among `shown`, stop by stop.
fn print_route(
    model: &WorldMapModel,
    save: &str,
    shown: &[&MapMarker],
    from: Option<[f64; 2]>,
    json: bool,
) -> Result<(), AppError>
{
    let saved_at = model.players.first().map(|player| return player.world);
    let start = from.or(saved_at).ok_or_else(|| {
        return usage_error("this save does not say where the player is; name the start with --from X,Y");
    })?;
    let stops = stops_through(start, shown.iter().copied());
    let length = way_length(start, stops.iter().map(|stop| return stop.world));
    if json
    {
        let mut here = start;
        let rows: Vec<serde_json::Value> = stops
            .iter()
            .map(|stop| {
                let leg = distance(here, stop.world);
                here = stop.world;
                return serde_json::json!({ "world": stop.world, "distance": leg, "markers": stop.markers });
            })
            .collect();
        return print_json_report(&serde_json::json!({
            "package": model.package,
            "save": save,
            "start": start,
            "length": length,
            "stops": rows,
        }));
    }
    println!("save: {save}");
    let without = shown.iter().filter(|marker| return marker.is_open() && !marker.is_shut() && marker.world.is_none()).count();
    if without > 0
    {
        println!("{without} more can be done now and have no place on the map");
    }
    if stops.is_empty()
    {
        println!("nothing with a position is missing and can be done now");
        return Ok(());
    }
    println!("{} stop(s), {length:.0} from one to the next in straight lines", stops.len());
    let mut here = start;
    for (index, stop) in stops.iter().enumerate()
    {
        let [x, y] = stop.world;
        let names: Vec<String> = stop
            .markers
            .iter()
            .map(|marker| return format!("{} ({}:{})", marker.item_name, marker.category, marker.item_id))
            .collect();
        let area = stop.markers.first().and_then(|marker| return marker.area.as_deref());
        println!(
            "{:>4}. {:>6.0}  [{x:.1}, {y:.1}]{}  {}",
            index.saturating_add(1),
            distance(here, stop.world),
            in_area(area),
            names.join(", ")
        );
        here = stop.world;
    }
    return Ok(());
}

/// A place as `X,Y`.
fn place_from(text: &str) -> Result<[f64; 2], AppError>
{
    let number = |part: &str| return part.trim().parse::<f64>().ok().filter(|number| return number.is_finite());
    return text
        .split_once(',')
        .and_then(|(x, y)| return Some([number(x)?, number(y)?]))
        .ok_or_else(|| return AppError::Usage(format!("--from needs a place as X,Y, not `{text}`")));
}

/// How many markers of a category have a world position.
fn placed_markers(model: &WorldMapModel, category: &str) -> usize
{
    return model
        .markers
        .iter()
        .filter(|marker| marker.category == category && marker.world.is_some())
        .count();
}

fn parse_map_arguments(arguments: Vec<String>) -> Result<MapArguments, AppError>
{
    let mut save: Option<PathBuf> = None;
    let mut marker: Option<String> = None;
    let mut search: Option<String> = None;
    let mut only_missing = false;
    let mut now = false;
    let mut json = false;
    let mut open = false;
    let mut categories: Vec<String> = Vec::new();
    let mut route = false;
    let mut from: Option<[f64; 2]> = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--only-missing" => only_missing = true,
            "--now" => now = true,
            "--open" => open = true,
            "--marker" =>
            {
                let Some(value) = iter.next() else
                {
                    return Err(usage_error("--marker requires <package>:<category>:<item>"));
                };
                marker_spec_parts(&value)?;
                marker = Some(value);
            }
            "--route" => route = true,
            "--from" =>
            {
                let Some(value) = iter.next() else
                {
                    return Err(usage_error("--from requires a place as X,Y"));
                };
                from = Some(place_from(&value)?);
            }
            "--category" =>
            {
                let Some(value) = iter.next() else
                {
                    return Err(usage_error("--category requires a category id"));
                };
                categories.push(value);
            }
            "--search" =>
            {
                let Some(value) = iter.next() else
                {
                    return Err(usage_error("--search requires text"));
                };
                search = Some(value);
            }
            "--save" =>
            {
                let Some(value) = iter.next() else
                {
                    return Err(usage_error("--save requires a save file"));
                };
                if save.is_some()
                {
                    return Err(usage_error("map takes at most one save file"));
                }
                save = Some(PathBuf::from(value));
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if save.is_some()
                {
                    return Err(usage_error("map takes at most one save file"));
                }
                save = Some(PathBuf::from(other));
            }
        }
    }
    if from.is_some() && !route
    {
        return Err(usage_error("--from belongs to --route"));
    }
    if open && (only_missing || now || search.is_some() || !categories.is_empty())
    {
        return Err(usage_error("--open shows the map in the window; --search, --category, --only-missing and --now filter the list here"));
    }
    if route && (open || marker.is_some())
    {
        return Err(usage_error("--route lists the way here; it goes with neither --open nor --marker"));
    }
    return Ok(MapArguments {
        save,
        marker,
        search,
        only_missing,
        now,
        json,
        open,
        categories,
        route,
        from,
    });
}

fn in_area(area: Option<&str>) -> String
{
    return area.map_or_else(String::new, |area| return format!(" in {area}"));
}

fn filtered_markers<'a>(
    model: &'a WorldMapModel,
    search: Option<&str>,
    only_missing: bool,
) -> Vec<&'a MapMarker>
{
    let words = search.unwrap_or_default();
    return model
        .markers
        .iter()
        .filter(|marker| {
            return !marker.is_left_out && (marker.is_open() || !only_missing) && model.fits_search(marker, words);
        })
        .collect();
}

fn marker_spec_parts(spec: &str) -> Result<(&str, &str, &str), AppError>
{
    let mut parts = spec.split(':');
    let (Some(package), Some(category), Some(item), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else
    {
        return Err(usage_error("--marker requires <package>:<category>:<item>"));
    };
    if package.is_empty() || category.is_empty() || item.is_empty()
    {
        return Err(usage_error("--marker requires <package>:<category>:<item>"));
    }
    return Ok((package, category, item));
}

fn marker_for_link<'a>(
    model: &'a WorldMapModel,
    spec: &str,
) -> Result<&'a MapMarker, AppError>
{
    let (package, category, item) = marker_spec_parts(spec)?;
    return model.find_marker(package, category, item).ok_or_else(|| {
        return AppError::Usage(format!(
            "marker `{spec}` was not found in package `{}`",
            model.package.id
        ));
    });
}

fn print_marker_link(model: &WorldMapModel, spec: &str, json: bool) -> Result<(), AppError>
{
    let marker = marker_for_link(model, spec)?;
    if json
    {
        print_json_report(marker)?;
        return Ok(());
    }
    println!("marker: {}:{}:{}", marker.package, marker.category, marker.item_id);
    println!("name: {}", marker.item_name);
    println!("state: {}", marker_state_name(marker.state));
    match marker.world
    {
        Some([x, y]) => println!("world: {x:.3}, {y:.3}{}", in_area(marker.area.as_deref())),
        None => println!("world: (position unavailable)"),
    }
    return Ok(());
}

fn marker_state_name(state: MarkerState) -> &'static str
{
    return match state
    {
        MarkerState::Done => "done",
        MarkerState::Missing => "missing",
        MarkerState::Unknown => "unknown",
    };
}

fn codec_game_root(install_root: &Path) -> PathBuf
{
    if crate::settings::default_game_root_source() == "cli-install"
    {
        return install_root.to_path_buf();
    }
    return crate::workspace::active_environment_root(install_root);
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn args(parts: &[&str]) -> Vec<String>
    {
        return parts.iter().map(|part| return (*part).to_owned()).collect();
    }

    #[test]
    fn map_arguments_parse_deep_link_and_filters()
    {
        let parsed = parse_map_arguments(args(&[
            "--marker",
            "gta-sa:tags:tag-001",
            "--search",
            "Ganton",
            "--only-missing",
            "--json",
            "save.b",
        ]))
        .expect("map arguments parse");
        assert_eq!(parsed.marker.as_deref(), Some("gta-sa:tags:tag-001"));
        assert_eq!(parsed.search.as_deref(), Some("Ganton"));
        assert!(parsed.only_missing);
        assert!(parsed.json);
        assert!(!parsed.open);
        assert_eq!(parsed.save.as_deref(), Some(Path::new("save.b")));
    }

    #[test]
    fn a_route_takes_its_start_and_its_categories()
    {
        let parsed = parse_map_arguments(args(&[
            "--route", "--from", "-10.5, 20", "--category", "tags", "--category", "oysters", "save.b",
        ]))
        .expect("map arguments parse");
        assert!(parsed.route);
        assert_eq!(parsed.from, Some([-10.5, 20.0]));
        assert_eq!(parsed.categories, ["tags", "oysters"]);
        for wrong in [
            &["--route", "--from", "12"][..],
            &["--route", "--from", "a,b"],
            &["--from", "1,2"],
            &["--route", "--open"],
            &["--open", "--category", "tags"],
        ]
        {
            assert!(parse_map_arguments(args(wrong)).is_err(), "{wrong:?}");
        }
    }

    #[test]
    fn the_window_opens_on_the_save_and_the_marker_the_command_names()
    {
        let parsed = parse_map_arguments(args(&["save.b", "--marker", "gta-sa:tags:tag-001", "--open"]))
            .expect("map arguments parse");
        let opening = parsed.window();
        let save = opening.save.expect("the save goes to the window");
        assert!(save.is_absolute() && save.ends_with("save.b"), "{}", save.display());
        assert_eq!(opening.marker.as_deref(), Some("gta-sa:tags:tag-001"));

        let newest = parse_map_arguments(args(&["--open"])).expect("map arguments parse");
        assert_eq!(newest.window(), crate::ui::MapOpening::default());
    }

    fn sample_map_model() -> WorldMapModel
    {
        let layout = crate::capabilities::world_map::schema::parse_world_map(
            r#"
[image]
source = { owner_file = true }

[transform]
world_min = [-100.0, -100.0]
world_max = [100.0, 100.0]
image_y_down = true

[[layer]]
category = "tags"
position = { codec = "demo.positions" }
"#,
        )
        .expect("sample map layout parses");
        return WorldMapModel {
            package: crate::capabilities::save_layout::UsedPackage {
                id: "gta-sa".to_string(),
                version: "0.1.0".to_string(),
                content_identity: "identity".to_string(),
            },
            layout,
            progress: crate::capabilities::progress::ProgressReport {
                package: None,
                game_percent: None,
                true_percent_by_item: 0.0,
                true_percent_by_category: 0.0,
                categories: Vec::new(),
                story: None,
            },
            markers: vec![MapMarker {
                package: "gta-sa".to_string(),
                category: "tags".to_string(),
                item_id: "tag-001".to_string(),
                item_name: "Tag 1".to_string(),
                state: MarkerState::Missing,
                world: Some([10.0, 20.0]),
                area: Some("Harbour".to_string()),
                standing: None,
                is_left_out: false,
                is_perhaps_missing: false,
            }],
            players: Vec::new(),
            unmarkable: Default::default(),
            landmarks: Default::default(),
            image: None,
            image_source_identity: None,
        };
    }

    #[test]
    fn map_marker_link_resolves_markers_and_reports_missing_ones()
    {
        let model = sample_map_model();
        let marker = marker_for_link(&model, "gta-sa:tags:tag-001").expect("marker resolves");
        assert_eq!(marker.item_name, "Tag 1");
        let error = marker_for_link(&model, "gta-sa:tags:tag-999")
            .expect_err("missing marker is refused");
        assert!(
            error.to_string().contains("was not found"),
            "missing marker error names the marker: {error}"
        );
    }

    #[test]
    fn map_arguments_refuse_malformed_marker_specs()
    {
        for spec in ["only-two:parts", "a:b:c:d", ":b:c", "a::c", "a:b:"]
        {
            let error = parse_map_arguments(args(&["--marker", spec]))
                .expect_err("malformed marker spec is refused");
            assert!(
                error.to_string().contains("<package>:<category>:<item>"),
                "{spec}: {error}"
            );
        }
        assert_eq!(
            marker_spec_parts("pkg:cat:item").expect("valid marker spec"),
            ("pkg", "cat", "item")
        );
        assert!(
            parse_map_arguments(args(&["--save", "one.b", "two.b"])).is_err(),
            "only one save may be supplied"
        );
        assert!(
            parse_map_arguments(args(&["--save", "one.b", "--save", "two.b"])).is_err(),
            "only one --save may be supplied"
        );
    }
}
