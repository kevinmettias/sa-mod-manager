//! Tests that a game root resolves to the game whose package claims it, an ambiguity, or nothing.

use super::*;
use crate::capabilities::package_store::{PackageRoots, PackageSet, load_packages};

fn resolution_root(name: &str) -> PathBuf
{
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-resolution-{name}-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&root).expect("create test root");
    return root;
}

fn empty_packages(root: &Path) -> PackageSet
{
    return load_packages(&PackageRoots {
        configured: Vec::new(),
        installed: root.join("installed"),
        bundled: root.join("bundled"),
    })
    .expect("load empty packages");
}

fn packages_with_bundled(root: &Path) -> PackageSet
{
    return load_packages(&PackageRoots {
        configured: vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages")],
        installed: root.join("installed"),
        bundled: root.join("bundled"),
    })
    .expect("load bundled packages from a configured root");
}

fn packages_with_external(root: &Path) -> PackageSet
{
    let bundled = root.join("bundled").join("seventh-game");
    fs::create_dir_all(&bundled).expect("create package directory");
    fs::write(
        bundled.join("package.toml"),
        "id = \"seventh-game\"\nversion = \"0.1.0\"\ncontract = \"1.0-draft\"\nadapter = \"the-seventh-game\"\ncapabilities = [\"discovery\"]\ndepends = []\n",
    )
    .expect("write package manifest");
    fs::write(
        bundled.join("discovery.toml"),
        "[discovery]\nexecutables = [\"Seventh.exe\"]\nnested_roots = [\"Game\"]\n",
    )
    .expect("write discovery spec");
    return load_packages(&PackageRoots {
        configured: Vec::new(),
        installed: root.join("installed"),
        bundled: root.join("bundled"),
    })
    .expect("load packages");
}

#[test]
fn an_install_is_recognized_only_through_its_package()
{
    let root = resolution_root("compiled");
    let game = root.join("gta");
    fs::create_dir_all(&game).expect("create game root");
    fs::write(game.join("GTAIV.exe"), b"exe").expect("write fixture");

    let packages = empty_packages(&root);
    assert_eq!(
        resolve_game_at(&game, &packages),
        GameResolution::Unknown,
        "without its package the install is nothing the host knows"
    );
    assert_eq!(resolve_game_at(&root.join("nowhere"), &packages), GameResolution::Unknown);
    let bundled = packages_with_bundled(&root);
    assert_eq!(
        resolve_game_at(&game, &bundled),
        GameResolution::Resolved(GameId::parse("gta-iv").expect("game id")),
        "the bundled package resolves its install"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_package_added_by_the_user_resolves_its_game()
{
    let root = resolution_root("external");
    let game = root.join("wrapper");
    fs::create_dir_all(game.join("Game")).expect("create nested game root");
    fs::write(game.join("Game").join("Seventh.exe"), b"exe").expect("write fixture");

    let packages = packages_with_external(&root);
    let seventh = GameId::parse("the-seventh-game").expect("valid game id");
    assert_eq!(
        resolve_game_at(&game, &packages),
        GameResolution::Resolved(seventh.clone()),
        "a loaded package resolves its game"
    );
    // The wrapper root alone is not an install; discovery is bounded to the
    // declared nested root.
    assert_eq!(resolve_game_at(&root, &packages), GameResolution::Unknown);
    // A known game id without its package is the missing-adapter state.
    let empty_root = resolution_root("external-missing");
    assert_eq!(
        resolve_game_id(&seventh, &empty_packages(&empty_root)),
        GameResolution::MissingAdapter(seventh.clone())
    );
    assert_eq!(
        resolve_game_id(&seventh, &packages),
        GameResolution::Resolved(seventh)
    );
    assert_eq!(
        resolve_game_id(
            &GameId::parse("gta-sa").expect("game id"),
            &empty_packages(&empty_root)
        ),
        GameResolution::MissingAdapter(GameId::parse("gta-sa").expect("game id")),
        "a bundled game id without its package is missing its adapter"
    );
    assert_eq!(
        resolve_game_id(
            &GameId::parse("gta-sa").expect("game id"),
            &packages_with_bundled(&empty_root)
        ),
        GameResolution::Resolved(GameId::parse("gta-sa").expect("game id"))
    );
    fs::remove_dir_all(&root).expect("remove fixture");
    fs::remove_dir_all(&empty_root).expect("remove fixture");
}

#[test]
fn a_bundled_game_root_is_recognized_only_with_its_package_loaded()
{
    let root = resolution_root("recognized");
    let game = root.join("gta");
    fs::create_dir_all(&game).expect("create game root");
    fs::write(game.join("GTAIV.exe"), b"exe").expect("write fixture");
    assert!(
        !game_root_is_recognized_with_packages(&game, &empty_packages(&root)),
        "a game without its package is not a usable install"
    );
    assert!(
        game_root_is_recognized_with_packages(&game, &packages_with_bundled(&root)),
        "the bundled package makes the install recognizable"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn an_added_game_is_discovered_and_described_like_a_bundled_one()
{
    let root = resolution_root("added-discover");
    let search = root.join("search");
    let added = search.join("wrapper").join("Game");
    let bundled = search.join("GTAIV");
    fs::create_dir_all(&added).expect("create the added game's root");
    fs::create_dir_all(&bundled).expect("create the bundled game's root");
    fs::write(added.join("Seventh.exe"), b"exe").expect("write fixture");
    fs::write(bundled.join("GTAIV.exe"), b"exe").expect("write fixture");
    let _ = packages_with_external(&root);
    let packages = packages_with_bundled(&root);

    let found = crate::game::discover_installs_with_packages(std::slice::from_ref(&search), &packages);

    let described: Vec<(&str, &str, String)> = found
        .iter()
        .map(|install| (install.adapter.as_str(), install.executable.as_str(), install.root.clone()))
        .collect();
    assert_eq!(
        described,
        [
            ("gta-iv", "GTAIV.exe", bundled.display().to_string()),
            ("the-seventh-game", "Seventh.exe", added.display().to_string()),
        ]
    );
    // It tells no variants apart, so the game itself is the one to launch.
    let install = found.last().expect("the added game");
    let variants: Vec<(&str, &[String])> = install
        .variants
        .iter()
        .map(|variant| (variant.id.as_str(), variant.executables.as_slice()))
        .collect();
    assert_eq!(variants, [("the-seventh-game", ["Seventh.exe".to_string()].as_slice())]);
    let context = GameContext::resolve_with_packages(&search.join("wrapper"), &packages);
    assert_eq!(context.game_identity().as_deref(), Some("the-seventh-game"));
    assert_eq!(context.package_executables(), ["Seventh.exe"]);
    assert_eq!(context.install.map(|install| install.root), Some(added.display().to_string()));
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_folder_a_bundled_and_an_added_package_claim_is_ambiguous()
{
    let root = resolution_root("ambiguous");
    let game = root.join("gta");
    fs::create_dir_all(&game).expect("create game root");
    fs::write(game.join("GTAIV.exe"), b"exe").expect("write fixture");
    fs::write(game.join("Seventh.exe"), b"exe").expect("write fixture");

    let _ = packages_with_external(&root);
    let compiled_package = root.join("bundled").join("gta-iv");
    fs::create_dir_all(&compiled_package).expect("create compiled package directory");
    fs::write(
        compiled_package.join("package.toml"),
        "id = \"gta-iv\"\nversion = \"0.1.0\"\ncontract = \"1.0-draft\"\nadapter = \"gta-iv\"\ncapabilities = [\"discovery\"]\ndepends = []\n",
    )
    .expect("write compiled package manifest");
    fs::write(
        compiled_package.join("discovery.toml"),
        "[discovery]\nexecutables = [\"GTAIV.exe\"]\n",
    )
    .expect("write compiled discovery spec");
    let packages = load_packages(&PackageRoots {
        configured: Vec::new(),
        installed: root.join("installed"),
        bundled: root.join("bundled"),
    })
    .expect("load packages");
    match resolve_game_at(&game, &packages)
    {
        GameResolution::Ambiguous(games) =>
        {
            assert!(games.contains(&GameId::parse("gta-iv").expect("game id")), "{games:?}");
            assert!(
                games.contains(&GameId::parse("the-seventh-game").expect("valid game id")),
                "{games:?}"
            );
        }
        other => panic!("expected ambiguity, got {other:?}"),
    }
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_loaded_compiled_package_resolves_through_its_declared_discovery()
{
    let root = resolution_root("compiled-discovery");
    let game = root.join("gta");
    fs::create_dir_all(&game).expect("create game root");
    fs::write(game.join("GTAIV.exe"), b"exe").expect("write compiled marker");
    let configured = root.join("configured").join("gta-iv");
    fs::create_dir_all(&configured).expect("create package directory");
    fs::write(
        configured.join("package.toml"),
        "id = \"gta-iv\"\nversion = \"0.1.0\"\ncontract = \"1.0-draft\"\nadapter = \"gta-iv\"\ncapabilities = [\"discovery\"]\ndepends = []\n",
    )
    .expect("write package manifest");
    fs::write(
        configured.join("discovery.toml"),
        "[discovery]\nexecutables = [\"CustomIv.exe\"]\n",
    )
    .expect("write discovery spec");
    let packages = load_packages(&PackageRoots {
        configured: vec![root.join("configured")],
        installed: root.join("installed"),
        bundled: root.join("bundled"),
    })
    .expect("load packages");
    assert_eq!(
        resolve_game_at(&game, &packages),
        GameResolution::Unknown,
        "a loaded compiled package's discovery spec overrides compiled markers"
    );
    fs::write(game.join("CustomIv.exe"), b"exe").expect("write declared executable");
    assert_eq!(
        resolve_game_at(&game, &packages),
        GameResolution::Resolved(GameId::parse("gta-iv").expect("game id")),
        "the package-declared executable resolves its game"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_game_context_refuses_an_ambiguous_root_instead_of_taking_the_first_package()
{
    let root = resolution_root("context-ambiguous");
    let game = root.join("gta");
    fs::create_dir_all(&game).expect("create game root");
    fs::write(game.join("Seventh.exe"), b"exe").expect("write first fixture");
    fs::write(game.join("Eighth.exe"), b"exe").expect("write second fixture");
    let _ = packages_with_external(&root);
    let eighth = root.join("bundled").join("eighth-game");
    fs::create_dir_all(&eighth).expect("create second package directory");
    fs::write(
        eighth.join("package.toml"),
        "id = \"eighth-game\"\nversion = \"0.1.0\"\ncontract = \"1.0-draft\"\nadapter = \"the-eighth-game\"\ncapabilities = [\"discovery\"]\ndepends = []\n",
    )
    .expect("write second package manifest");
    fs::write(
        eighth.join("discovery.toml"),
        "[discovery]\nexecutables = [\"Eighth.exe\"]\n",
    )
    .expect("write second discovery spec");
    let packages = load_packages(&PackageRoots {
        configured: Vec::new(),
        installed: root.join("installed"),
        bundled: root.join("bundled"),
    })
    .expect("load packages");
    let context = GameContext::resolve_with_packages(&game, &packages);
    assert!(context.is_ambiguous(), "two packages claiming one root is ambiguous");
    let games = context.ambiguous_games();
    assert!(games.contains(&GameId::parse("the-seventh-game").expect("valid id")), "{games:?}");
    assert!(games.contains(&GameId::parse("the-eighth-game").expect("valid id")), "{games:?}");
    assert_eq!(context.resolution(), GameResolution::Ambiguous(games.to_vec()));
    assert!(
        context.install.is_none(),
        "an ambiguous context never picks the first package"
    );
    assert!(
        !context.has_resolved_game(),
        "an ambiguous context has no single resolved game"
    );
    let error = context.ensure_unambiguous().expect_err("ambiguous context is refused");
    assert!(error.to_string().contains("matches more than one game"), "{error}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_package_that_extends_a_game_speaks_for_the_folder_of_that_game()
{
    let root = resolution_root("extended-game");
    let game = root.join("seventh");
    fs::create_dir_all(&game).expect("create game root");
    fs::write(game.join("Seventh.exe"), b"exe").expect("write the executable");
    let _ = packages_with_external(&root);
    let extension = root.join("installed").join("a-seventh-extension");
    fs::create_dir_all(&extension).expect("create the extension directory");
    fs::write(
        extension.join("package.toml"),
        format!(
            "id = \"a-seventh-extension\"\nversion = \"0.1.0\"\ncontract = \"{}\"\nadapter = \"the-seventh-game-extended\"\ncapabilities = []\ndepends = [\"seventh-game\"]\n",
            crate::capabilities::package_store::PACKAGE_CONTRACT
        ),
    )
    .expect("write the extension manifest");
    let packages = load_packages(&PackageRoots {
        configured: Vec::new(),
        installed: root.join("installed"),
        bundled: root.join("bundled"),
    })
    .expect("load packages");
    assert_eq!(
        resolve_game_at(&game, &packages),
        GameResolution::Resolved(GameId::parse("the-seventh-game-extended").expect("game id")),
        "the folder is not ambiguous between a game and a package that builds on it"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn discovery_listings_omit_ambiguous_roots()
{
    let root = resolution_root("listing-ambiguous");
    let game = root.join("gta");
    fs::create_dir_all(&game).expect("create game root");
    fs::write(game.join("Seventh.exe"), b"exe").expect("write first fixture");
    fs::write(game.join("Eighth.exe"), b"exe").expect("write second fixture");
    let _ = packages_with_external(&root);
    let eighth = root.join("bundled").join("eighth-game");
    fs::create_dir_all(&eighth).expect("create second package directory");
    fs::write(
        eighth.join("package.toml"),
        "id = \"eighth-game\"\nversion = \"0.1.0\"\ncontract = \"1.0-draft\"\nadapter = \"the-eighth-game\"\ncapabilities = [\"discovery\"]\ndepends = []\n",
    )
    .expect("write second package manifest");
    fs::write(
        eighth.join("discovery.toml"),
        "[discovery]\nexecutables = [\"Eighth.exe\"]\n",
    )
    .expect("write second discovery spec");
    let packages = load_packages(&PackageRoots {
        configured: Vec::new(),
        installed: root.join("installed"),
        bundled: root.join("bundled"),
    })
    .expect("load packages");
    assert!(
        crate::game::discover_installs_with_packages(
            std::slice::from_ref(&game),
            &packages,
        )
        .is_empty(),
        "an ambiguous root is not listed as a normal discovered install"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}
