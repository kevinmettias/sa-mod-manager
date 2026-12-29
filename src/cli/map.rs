//! `map`: the world map model, category counts and the `--marker` deep link.

use std::collections::BTreeSet;
use crate::capabilities::progress::{ItemStanding, ManualMarks, SaveToCheck};
use crate::capabilities::world_map::{
    MapMarker, MarkerState, WorldMapModel, load_world_map_model,
};
use crate::capabilities::search_words::SearchWords;
use crate::capabilities::world_map::route::{StopOrder, Travel};
use crate::prelude::{AppError, Path, PathBuf};
use crate::workspace::other_installs_with;
use super::asked_save::AskedSave;
use super::progress::story_of;
use super::{GAME_FLAG, default_game_root_path, game_flag_value, print_json_report, usage_error};

mod picture;
mod places;
mod regions;
mod route;

#[derive(Debug)]
struct MapArguments
{
    save: Option<PathBuf>,
    /// The game to look at, instead of the one last used.
    game: Option<PathBuf>,
    marker: Option<String>,
    search: Option<String>,
    only_missing: bool,
    /// Only what can be done at this point of the story.
    now: bool,
    json: bool,
    open: bool,
    /// Only the markers of these categories; empty for all of them.
    categories: Vec<String>,
    /// Only the markers in this city or county.
    region: Option<String>,
    /// Say how much is done in each region.
    regions: bool,
    /// List the places that are no items of the checklist.
    places: bool,
    /// List the missing markers as a way to go.
    route: bool,
    /// Where the way starts instead of where the player saved.
    from: Option<[f64; 2]>,
    /// By land or by air; the fastest way over the roads when it is not said.
    travel: Option<Travel>,
    /// Which stop comes after which; mixed when it is not said.
    order: Option<StopOrder>,
    /// Go through the closed areas as well.
    through_closed: bool,
    /// Write the map to a picture file.
    picture: Option<self::picture::PictureRequest>,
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
    let install_root = arguments.game.clone().unwrap_or_else(default_game_root_path);
    let save = AskedSave::read(arguments.save.as_deref(), &install_root)?;
    let beside = |name: &str| return save.beside(name);
    let codec_root = codec_game_root(&install_root);
    let marks = ManualMarks::default();
    let request = crate::capabilities::world_map::model::WorldMapLoadRequest {
        save: SaveToCheck { path: &save.path, bytes: &save.bytes, beside: &beside },
        game_root: &install_root,
        other_installs: &|file| return other_installs_with(&install_root, file),
        install_root: &codec_root,
        marks: &marks,
        held_picture: None,
        counts: None,
    };
    let Some(model) = load_world_map_model(&request)?
    else
    {
        return Err(crate::workspace::save_editing::route::unread_save_error(&save.path, save.bytes.len(), None));
    };
    let doubt = model.progress.save_doubt.map(|doubt| return format!(" ({doubt})")).unwrap_or_default();
    let place = format!("{}{doubt}", save.place_in_words());
    if let Some(spec) = &arguments.marker
    {
        marker_for_link(&model, spec)?;
        if !arguments.open
        {
            return print_marker_link(&model, spec, arguments.json);
        }
    }
    if let Some(picture) = &arguments.picture
    {
        let folders = self::picture::GameFolders { game_root: &install_root, files_root: &codec_root };
        return self::picture::write_picture(&model, &folders, picture, arguments.json);
    }
    if arguments.places
    {
        let asked = self::places::PlacesAsked { search: arguments.search.as_deref(), region: arguments.region.as_deref() };
        return self::places::print_places(&model, &asked, arguments.json);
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
            let known: BTreeSet<&str> = model.markers.iter().map(|marker| return marker.category.as_str()).collect();
            let instead = match crate::capabilities::package_store::misspelled_name(category, known.iter().copied())
            {
                Some(meant) => format!("did you mean `{meant}`?"),
                None => format!("it has {}", known.into_iter().collect::<Vec<_>>().join(", ")),
            };
            return Err(AppError::Usage(format!("this map has no category `{category}`; {instead}")));
        }
    }
    let mut filtered = filtered_markers(&model, arguments.search.as_deref(), arguments.only_missing);
    if !arguments.categories.is_empty()
    {
        filtered.retain(|marker| return arguments.categories.contains(&marker.category));
    }
    if let Some(region) = &arguments.region
    {
        let part = self::regions::part_named(&model, region)?;
        filtered.retain(|marker| return part.holds(marker));
    }
    if arguments.now
    {
        story_of(&model.progress)?;
        filtered.retain(|marker| return marker.can_be_done_now());
    }
    if arguments.regions
    {
        return self::regions::print_regions(&model, &place, arguments.json);
    }
    if arguments.route
    {
        return self::route::print_route(&model, &place, &filtered, &arguments);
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
            "territories": model.territories,
            "explored": model.explored,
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
            match (player.is_start, player.is_home, player.is_played)
            {
                (true, ..) => "goes on from",
                (false, true, _) => "lives at",
                (false, false, true) => "saved at",
                (false, false, false) => "was last at",
            },
            in_area(player.area.as_deref())
        );
    }
    for name in model.unplaced_players()
    {
        println!("{name}: the save has no place for this character");
    }
    if let Some(territories) = &model.territories
    {
        let counts = territories.counts();
        let counts: Vec<String> = counts.iter().map(|(gang, count)| return format!("{} {count}", gang.name)).collect();
        println!("territories: {}", counts.join(", "));
    }
    if let Some(explored) = &model.explored
    {
        let names = explored.names_left().map_or(String::new(), |names| return format!(": {names}"));
        match explored.left_in_words()
        {
            Some(left) => println!("not explored yet: {left}{names}"),
            None => println!("explored: everything"),
        }
    }
    for (category, total, done, missing) in model.category_counts()
    {
        let placed = placed_markers(&model, category);
        println!(
            "{category}: {total} marker(s), {done} done, {missing} missing, {placed} with a position"
        );
    }
    if filtered.is_empty()
    {
        println!("no marker fits what was asked for");
    }
    for marker in filtered
    {
        let position = match marker.world
        {
            Some([x, y]) => format!(" [{x:.1}, {y:.1}]{}", in_district(marker)),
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

/// A place as `X,Y`.
fn place_from(text: &str) -> Result<[f64; 2], AppError>
{
    let number = |part: &str| return part.trim().parse::<f64>().ok().filter(|number| return number.is_finite());
    return text
        .split_once(',')
        .and_then(|(x, y)| return Some([number(x)?, number(y)?]))
        .ok_or_else(|| return AppError::CommandLine(format!("--from needs a place as X,Y, not `{text}`")));
}

/// How many markers of a category have a world position, of those that count.
fn placed_markers(model: &WorldMapModel, category: &str) -> usize
{
    return model
        .markers
        .iter()
        .filter(|marker| marker.category == category && marker.world.is_some() && !marker.is_left_out)
        .count();
}

fn parse_map_arguments(arguments: Vec<String>) -> Result<MapArguments, AppError>
{
    let mut save: Option<PathBuf> = None;
    let mut game = None;
    let mut marker: Option<String> = None;
    let mut search: Option<String> = None;
    let mut only_missing = false;
    let mut now = false;
    let mut json = false;
    let mut open = false;
    let mut categories: Vec<String> = Vec::new();
    let mut region = None;
    let mut regions = false;
    let mut places = false;
    let mut route = false;
    let mut from: Option<[f64; 2]> = None;
    let mut travel = None;
    let mut order = None;
    let mut through_closed = false;
    let mut picture = None;
    let mut side = None;
    let mut satellite = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--only-missing" => only_missing = true,
            "--now" => now = true,
            "--open" => open = true,
            GAME_FLAG => game = Some(game_flag_value(iter.next())?),
            "--marker" =>
            {
                let Some(value) = iter.next() else
                {
                    return Err(usage_error("--marker requires <package>:<category>:<item>"));
                };
                marker_spec_parts(&value)?;
                marker = Some(value);
            }
            "--region" =>
            {
                region = Some(iter.next().ok_or_else(|| return usage_error("--region requires the name of a city, region or district"))?);
            }
            "--regions" => regions = true,
            "--places" => places = true,
            "--route" => route = true,
            "--through-closed" => through_closed = true,
            "--by" =>
            {
                let Some(value) = iter.next() else
                {
                    return Err(usage_error("--by requires fastest, shortest or air"));
                };
                travel = Some(self::route::travel_from(&value)?);
            }
            "--order" =>
            {
                let Some(value) = iter.next() else
                {
                    return Err(usage_error("--order requires mixed or by-kind"));
                };
                order = Some(self::route::order_from(&value)?);
            }
            "--from" =>
            {
                let Some(value) = iter.next() else
                {
                    return Err(usage_error("--from requires a place as X,Y"));
                };
                from = Some(place_from(&value)?);
            }
            "--picture" =>
            {
                picture = Some(PathBuf::from(iter.next().ok_or_else(|| return usage_error("--picture requires a new .png or .jpg file"))?));
            }
            "--satellite" => satellite = true,
            "--side" =>
            {
                let Some(value) = iter.next() else
                {
                    return Err(usage_error("--side requires a number of pixels, 4k, 8k or 16k"));
                };
                side = Some(self::picture::side_from(&value)?);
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
                return Err(AppError::CommandLine(format!(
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
    if (from.is_some() || travel.is_some() || order.is_some() || through_closed) && !route
    {
        return Err(usage_error("--from, --by, --order and --through-closed belong to --route"));
    }
    if open && (only_missing || now || search.is_some() || region.is_some() || !categories.is_empty())
    {
        return Err(usage_error(
            "--open shows the map in the window; --search, --category, --region, --only-missing and --now filter the list here",
        ));
    }
    let is_filtered = only_missing || now || search.is_some() || region.is_some() || !categories.is_empty();
    if regions && (is_filtered || route || open || marker.is_some())
    {
        return Err(usage_error("--regions counts every marker of the save; it goes with --json alone"));
    }
    if places && (only_missing || now || !categories.is_empty() || regions || route || open || marker.is_some())
    {
        return Err(usage_error("--places lists what is no item of the checklist; it goes with --search, --region and --json alone"));
    }
    if side.is_some() && picture.is_none()
    {
        return Err(usage_error("--side belongs to --picture"));
    }
    if satellite && picture.is_none()
    {
        return Err(usage_error("--satellite belongs to --picture"));
    }
    if picture.is_some() && (is_filtered || regions || places || route || open || marker.is_some())
    {
        return Err(usage_error("--picture writes the map as the game has it, without markers; it goes with --satellite, --side, --save and --json alone"));
    }
    if route && (open || marker.is_some())
    {
        return Err(usage_error("--route lists the way here; it goes with neither --open nor --marker"));
    }
    return Ok(MapArguments {
        game,
        save,
        marker,
        search,
        only_missing,
        now,
        json,
        open,
        categories,
        region,
        regions,
        places,
        route,
        from,
        travel,
        order,
        through_closed,
        picture: picture.map(|output| return self::picture::PictureRequest::new(output, side, satellite)),
    });
}

/// ` in Union Square`, or ` near Union Square` for what lies beside it.
fn in_district(marker: &MapMarker) -> String
{
    let beside = marker.beside.as_ref().map(|name| return format!(" near {name}"));
    return beside.unwrap_or_else(|| return in_area(marker.area.as_deref()));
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
    let words = SearchWords::new(search.unwrap_or_default());
    return model
        .markers
        .iter()
        .filter(|marker| {
            return !marker.is_left_out && (marker.is_open() || !only_missing) && model.fits_search(marker, &words);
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
        Some([x, y]) => println!("world: {x:.3}, {y:.3}{}", in_district(marker)),
        None => println!("world: (position unavailable)"),
    }
    for other in &marker.others
    {
        let [x, y] = other.world;
        let end = other.end.map(|[x, y]| return format!(", ends at {x:.3}, {y:.3}")).unwrap_or_default();
        println!("or at: {x:.3}, {y:.3}{}{end}", in_area(other.area.as_deref()));
    }
    if let Some([x, y]) = marker.end
    {
        println!("ends at: {x:.3}, {y:.3}");
    }
    let serving = model.landmarks.useful_places.iter().map(|useful| return (useful, useful.of(marker).count()));
    for (useful, count) in serving.filter(|(_, count)| return *count > 0)
    {
        let places = if count == 1 { "place" } else { "places" };
        let note = useful.spec.note.as_ref().map(|note| return format!(" {note}")).unwrap_or_default();
        println!("{}: {count} {places}.{note}", useful.spec.name);
    }
    if !marker.characters.is_empty()
    {
        println!("can be done by: {}", marker.characters.join(", "));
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
            "--route", "--from", "-10.5, 20", "--category", "tags", "--category", "oysters", "--by", "air", "--order",
            "by-kind", "save.b",
        ]))
        .expect("map arguments parse");
        assert!(parsed.route);
        assert_eq!(parsed.from, Some([-10.5, 20.0]));
        assert_eq!(parsed.categories, ["tags", "oysters"]);
        assert_eq!(parsed.travel, Some(Travel::Air));
        assert_eq!(parsed.order, Some(StopOrder::KindByKind));
        for wrong in [
            &["--route", "--from", "12"][..],
            &["--route", "--from", "a,b"],
            &["--from", "1,2"],
            &["--by", "air"],
            &["--route", "--by", "boat"],
            &["--order", "by-kind"],
            &["--region"],
            &["--regions", "--region", "Harbour"],
            &["--regions", "--route"],
            &["--places", "--only-missing"],
            &["--places", "--regions"],
            &["--route", "--order", "random"],
            &["--through-closed"],
            &["--route", "--open"],
            &["--open", "--category", "tags"],
            &["--satellite"],
            &["--side", "8k"],
            &["--picture", "map.png", "--satellite", "--open"],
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

        let other = parse_map_arguments(args(&["--game", "games/other", "--regions"])).expect("another game");
        assert_eq!(other.game.as_deref(), Some(Path::new("games/other")));

        let newest = parse_map_arguments(args(&["--open"])).expect("map arguments parse");
        assert_eq!(newest.window(), crate::ui::MapOpening::default());
    }

    pub(super) fn sample_map_model() -> WorldMapModel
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
            beside_save: None,
            package: crate::capabilities::save_layout::UsedPackage {
                id: "gta-sa".to_string(),
                version: "0.1.0".to_string(),
                content_identity: "identity".to_string(),
            },
            layout,
            progress: crate::capabilities::progress::ProgressReport {
                package: None,
                save_doubt: None,
                count_doubt: None,
                game_percent: None,
                campaign: None,
                save_name: None,
                played_seconds: None,
                true_percent_by_item: 0.0,
                true_percent_by_category: 0.0,
                categories: Vec::new(),
                story: None,
                skills: Vec::new(),
                steps: std::collections::BTreeMap::new(),
            },
            gains: Default::default(),
            markers: vec![MapMarker {
                package: "gta-sa".to_string(),
                category: "tags".to_string(),
                item_id: "tag-001".to_string(),
                item_name: "Tag 1".to_string(),
                state: MarkerState::Missing,
                world: Some([10.0, 20.0]),
                area: Some("Harbour".to_string()),
                region: Some("Harbour".to_string()),
                beside: None,
                standing: None,
                person: None,
                icon: None,
                characters: Vec::new(),
                others: Vec::new(),
                numbered: None,
                end: None,
                is_left_out: false,
                is_perhaps_missing: false,
                is_needed: None,
            }],
            players: Vec::new(),
            unmarkable: Default::default(),
            venues: Vec::new(),
            landmarks: Default::default(),
            closed: Vec::new(),
            territories: None,
            explored: None,
            image: None,
            image_source_identity: None,
            icons: Default::default(),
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
