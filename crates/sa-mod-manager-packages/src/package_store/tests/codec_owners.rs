//! Who owns a codec id: one codec inside a package and what it depends on, and
//! nobody outside of it.

use super::*;
use crate::adapter_codecs::CodecSet;
use sa_mod_manager_plugin_contract::CodecOperation;

/// A package folder with a module and this `codecs.toml`.
fn write_codec_package(roots: &PackageRoots, id: &str, depends: &str, codecs: &str)
{
    write_package(
        &roots.bundled,
        id,
        &format!(
            "id = \"{id}\"\nversion = \"1.0.0\"\ncontract = \"{PACKAGE_CONTRACT}\"\nadapter = \"{id}\"\ncapabilities = [\"codecs\"]\ndepends = [{depends}]\n"
        ),
    );
    fs::write(roots.bundled.join(id).join("codec.wasm"), b"\0asm\x01\0\0\0").expect("write module");
    fs::write(roots.bundled.join(id).join("codecs.toml"), codecs).expect("write codecs");
}

fn declared(ids: &str, operations: &str) -> String
{
    return format!(
        "[[codec]]\n{ids}\nmodule = \"codec.wasm\"\ncontract = \"1.0\"\noperations = [{operations}]\n\n"
    );
}

fn refusal(set: &PackageSet, id: &str) -> String
{
    return match &set.records().iter().find(|record| return record.id == id).expect("the record").outcome
    {
        PackageOutcome::Rejected { reason } => reason.clone(),
        other => panic!("`{id}` must be refused, got {other:?}"),
    };
}

const FAMILY: &str = "namespace = \"seventh\"\nsuffix = \"-positions\"";
const SAVE: &str = "id = \"seventh.save\"";
const DECRYPT: &str = "\"decrypt_save\"";

#[test]
fn two_codecs_of_a_package_for_the_same_id_are_refused()
{
    let root = temp_root("codec-owners");
    let roots = roots_under(&root);
    let positions = "\"marker_positions\"";
    for (id, codecs, expected) in [
        ("twice", [declared(SAVE, DECRYPT), declared(SAVE, "\"encrypt_save\"")].concat(), "`seventh.save` is declared twice"),
        (
            "wider-family",
            [declared(FAMILY, positions), declared("namespace = \"seventh\"\nsuffix = \"positions\"", positions)].concat(),
            "codecs `seventh.*-positions` and `seventh.*positions` answer for the same id",
        ),
        (
            "id-in-family",
            [declared(FAMILY, positions), declared("id = \"seventh.tag-positions\"", positions)].concat(),
            "codecs `seventh.*-positions` and `seventh.tag-positions` answer for the same id",
        ),
        ("no-operation", declared(SAVE, ""), "lists no `operations`"),
        ("unknown-operation", declared(SAVE, "\"read_mind\""), "unknown operation `read_mind`"),
        ("operation-twice", declared(SAVE, "\"decrypt_save\", \"decrypt_save\""), "lists the operation `decrypt_save` twice"),
        ("no-id", declared("", DECRYPT), "needs an `id`"),
        ("bad-id", declared("id = \"Seventh Save\"", DECRYPT), "codec "),
    ]
    {
        write_codec_package(&roots, id, "", &codecs);
        let set = load_packages(&roots).expect("load packages");
        let reason = refusal(&set, id);
        assert!(reason.contains(expected), "{id}: {reason}");
        assert!(set.codecs_of(id).find("seventh.save", CodecOperation::DecryptSave, &root).is_none());
    }
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn a_package_and_what_it_depends_on_share_one_owner_per_id()
{
    let root = temp_root("codec-dependency-owners");
    let roots = roots_under(&root);
    write_codec_package(&roots, "formats", "", &declared(SAVE, DECRYPT));
    write_codec_package(&roots, "clashing-game", "\"formats >= 1.0\"", &declared(SAVE, DECRYPT));
    write_codec_package(&roots, "game", "\"formats >= 1.0\"", &declared("id = \"seventh.map\"", "\"map_image\""));

    let set = load_packages(&roots).expect("load packages");

    let reason = refusal(&set, "clashing-game");
    assert!(reason.contains("`seventh.save` is declared twice"), "{reason}");
    let codecs = set.codecs_of("game");
    assert!(codecs.find("seventh.save", CodecOperation::DecryptSave, &root).is_some(), "a dependency's codec is there");
    assert!(codecs.find("seventh.map", CodecOperation::MapImage, &root).is_some());
    fs::remove_dir_all(&root).expect("remove test root");
}

/// Two authors who never heard of each other may choose the same id. Each
/// package keeps its own codec, and installing one never breaks the other.
#[test]
fn unrelated_packages_with_the_same_codec_id_each_use_their_own()
{
    let root = temp_root("codec-unrelated-owners");
    let roots = roots_under(&root);
    for id in ["alpha-game", "beta-game"]
    {
        write_codec_package(&roots, id, "", &declared(SAVE, DECRYPT));
    }
    let set = load_packages(&roots).expect("load packages");
    let module_of = |codecs: &CodecSet| {
        return codecs
            .find("seventh.save", CodecOperation::DecryptSave, &root)
            .expect("its own codec")
            .module
            .to_path_buf();
    };
    for id in ["alpha-game", "beta-game"]
    {
        assert!(module_of(&set.codecs_of(id)).starts_with(roots.bundled.join(id)), "{id} uses its own module");
    }
    fs::remove_dir_all(&root).expect("remove test root");
}
