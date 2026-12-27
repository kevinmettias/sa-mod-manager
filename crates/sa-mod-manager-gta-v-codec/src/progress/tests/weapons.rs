//! What the characters carry: which weapons, and how much ammunition for them.

use super::fixture::Fixture;
use super::saved_results::{Carried, SavedResults};
use super::*;
use crate::jooat::stat_hash;
use crate::{decrypt_save_with_key, encrypt_save_with_key};

const COUNT: usize = 0x2d80;
const AMMUNITION: usize = 0x2d84;
const WEAPONS: usize = 0x2e2c;
const AMMUNITION_KINDS: usize = 14;
const WEAPON_KINDS: usize = 34;

const FRANKLIN: usize = 1;
const TREVOR: usize = 2;

/// Places in the table: the kinds of ammunition, and the weapons.
const PISTOL_AMMO: usize = 0;
const RIFLE_AMMO: usize = 2;
const MINIGUN_AMMO: usize = 6;
const GRENADES: usize = 9;
const PETROL: usize = 13;
const KNIFE: usize = 0;
const STUN_GUN: usize = 6;
const PISTOL: usize = 7;
const COMBAT_PISTOL: usize = 8;
const ASSAULT_RIFLE: usize = 12;
const SNIPER_RIFLE: usize = 20;
const HEAVY_SNIPER: usize = 21;
const GRENADE: usize = 25;
const PETROL_CAN: usize = 29;
const PARACHUTE: usize = 30;
const PISTOL_50: usize = 33;

const KEY: [u8; 32] = [0; 32];

/// The numbers of a slot with this weapon.
fn held(name: &str, ammunition: i32, parts: i32) -> [i32; 5]
{
    return [stat_hash(name).cast_signed(), ammunition, parts, 0, -1];
}

/// Michael has nothing, Franklin a rifle, and Trevor two pistols of the first
/// weapons, one of the later ones, and something this program does not know.
fn carried() -> Carried
{
    return Carried {
        slots: vec![
            (FRANKLIN, 13, held("weapon_assaultrifle", 210, 0b111_0100)),
            (TREVOR, 3, held("weapon_hammer", 0, 0)),
            (TREVOR, 8, held("weapon_pistol", 452, 0b1_1100)),
            (TREVOR, 38, held("weapon_pistol50", 452, 1)),
        ],
        later: vec![
            (TREVOR, 0, held("weapon_not_known_here", 452, 3)),
            (TREVOR, 1, held("weapon_snspistol", 460, 1)),
        ],
        ..Carried::default()
    };
}

fn save(carried: Option<Carried>) -> Vec<u8>
{
    let results = SavedResults { carried, ..SavedResults::default() };
    return Fixture { results: Some(results), ..Fixture::default() }.save();
}

fn ammunition(character: usize, kind: usize) -> usize
{
    return AMMUNITION + (character * AMMUNITION_KINDS + kind) * 4;
}

fn weapon(character: usize, weapon: usize) -> usize
{
    return WEAPONS + (character * WEAPON_KINDS + weapon) * 4;
}

/// The save's file after these words of its table were changed.
fn changed(save: &[u8], changes: &[(usize, i32)]) -> Result<Vec<u8>, String>
{
    let mut decoded = decrypt_save_with_key(save, &KEY).expect("a plain save");
    let origin = save.len() + TABLE_MARKER.len();
    for (at, value) in changes
    {
        decoded[origin + at..origin + at + 4].copy_from_slice(&value.to_be_bytes());
    }
    return encrypt_save_with_key(&decoded, &KEY).map_err(|refusal| return refusal.to_string());
}

/// The save with one more weapon in a slot of its own.
fn with(mut carried: Carried, character: usize, slot: usize, numbers: [i32; 5]) -> Vec<u8>
{
    carried.slots.push((character, slot, numbers));
    return save(Some(carried));
}

#[test]
fn the_table_has_the_weapons_and_the_highest_count_of_each_kind()
{
    let table = Table::of(save(Some(carried())));
    assert_eq!(table.u32(COUNT), 3);
    let having = |character: usize| -> Vec<usize> {
        return (0..WEAPON_KINDS).filter(|kind| return table.i32(weapon(character, *kind)) == 1).collect();
    };
    assert_eq!(having(0), [0usize; 0]);
    assert_eq!(having(FRANKLIN), [ASSAULT_RIFLE]);
    assert_eq!(having(TREVOR), [2, PISTOL, PISTOL_50]);
    let counts = |character: usize| -> Vec<(usize, i32)> {
        let all = (0..AMMUNITION_KINDS).map(|kind| return (kind, table.i32(ammunition(character, kind))));
        return all.filter(|(_, count)| return *count != -1).collect();
    };
    assert_eq!(counts(0), []);
    assert_eq!(counts(FRANKLIN), [(RIFLE_AMMO, 210)]);
    assert_eq!(counts(TREVOR), [(PISTOL_AMMO, 460)]);

    let bare = Table::of(save(None));
    assert_eq!(bare.u32(COUNT), 0);
    assert_eq!([bare.i32(ammunition(TREVOR, PETROL)), bare.i32(weapon(TREVOR, PISTOL_50))], [-1, -1]);
}

#[test]
fn a_count_goes_to_every_weapon_that_shares_it_and_to_nothing_else()
{
    for wanted in [9999, 460, 12, 0]
    {
        let mut expected = carried();
        for (.., numbers) in expected.slots.iter_mut().skip(2).chain(expected.later.iter_mut().skip(1))
        {
            numbers[1] = wanted;
        }
        let written = changed(&save(Some(carried())), &[(ammunition(TREVOR, PISTOL_AMMO), wanted)]).expect("takes it");
        // The count that is there already changes nothing.
        let expected = if wanted == 460 { carried() } else { expected };
        assert_eq!(written, save(Some(expected)), "{wanted}");
    }
}

#[test]
fn a_new_weapon_has_its_usual_parts_and_the_ammunition_there_is()
{
    let before = save(Some(carried()));
    let add = |character: usize, kind: usize| return changed(&before, &[(weapon(character, kind), 1)]).expect("gives it");
    for (character, kind, slot, numbers) in [
        (TREVOR, COMBAT_PISTOL, 9, held("weapon_combatpistol", 460, 1)),
        (0, COMBAT_PISTOL, 9, held("weapon_combatpistol", 100, 1)),
        (0, SNIPER_RIFLE, 21, held("weapon_sniperrifle", 100, 0b11)),
        (0, HEAVY_SNIPER, 22, held("weapon_heavysniper", 100, 0b1010)),
        (0, GRENADE, 26, held("weapon_grenade", 5, 0)),
        (0, PETROL_CAN, 31, held("weapon_petrolcan", 4500, 0)),
        (0, STUN_GUN, 7, held("weapon_stungun", 250, 0)),
        (0, KNIFE, 1, held("weapon_knife", 0, 0)),
        (0, PARACHUTE, 33, held("gadget_parachute", 1, 0)),
    ]
    {
        let written = add(character, kind);
        assert_eq!(written, with(carried(), character, slot, numbers), "slot {slot}");
        let back = changed(&written, &[(weapon(character, kind), 0)]).expect("takes it back");
        assert_eq!(back, before, "slot {slot}");
    }
}

#[test]
fn a_weapon_and_its_ammunition_can_come_together()
{
    let changes = [(weapon(0, 24), 1), (ammunition(0, MINIGUN_AMMO), 750)];
    let written = changed(&save(Some(carried())), &changes).expect("gives both");
    assert_eq!(written, with(carried(), 0, 25, held("weapon_minigun", 750, 1)));
}

#[test]
fn a_weapon_that_is_taken_leaves_an_empty_slot()
{
    let mut without_pistol = carried();
    without_pistol.slots.remove(2);
    let written = changed(&save(Some(carried())), &[(weapon(TREVOR, PISTOL), 0)]).expect("takes it");
    assert_eq!(written, save(Some(without_pistol)));
    // The other pistols keep the ammunition.
    assert_eq!(Table::of(written).i32(ammunition(TREVOR, PISTOL_AMMO)), 460);

    let mut without_rifle = carried();
    without_rifle.slots.remove(0);
    let written = changed(&save(Some(carried())), &[(weapon(FRANKLIN, ASSAULT_RIFLE), 0)]).expect("takes it");
    assert_eq!(written, save(Some(without_rifle.clone())));
    assert_eq!(Table::of(written).i32(ammunition(FRANKLIN, RIFLE_AMMO)), -1);

    // A rifle in place of the only one keeps its ammunition.
    let changes = [(weapon(FRANKLIN, ASSAULT_RIFLE), 0), (weapon(FRANKLIN, ASSAULT_RIFLE + 1), 1)];
    let written = changed(&save(Some(carried())), &changes).expect("changes them");
    assert_eq!(written, with(without_rifle, FRANKLIN, 14, held("weapon_carbinerifle", 210, 0b10)));
}

#[test]
fn a_save_without_liveries_can_be_changed_as_well()
{
    let old = Carried { without_livery: true, ..carried() };
    let changes = [(weapon(0, COMBAT_PISTOL), 1), (ammunition(TREVOR, PISTOL_AMMO), 9)];
    let written = changed(&save(Some(old.clone())), &changes).expect("takes both");
    let table = Table::of(written.clone());
    assert_eq!([table.i32(ammunition(0, PISTOL_AMMO)), table.i32(ammunition(TREVOR, PISTOL_AMMO))], [100, 9]);
    assert_eq!(written.len(), save(Some(old)).len());
}

#[test]
fn what_no_character_can_have_is_refused()
{
    let refusal = |carried: Option<Carried>, changes: &[(usize, i32)]| -> String {
        return changed(&save(carried), changes).expect_err("refused");
    };
    let pistol_ammo = (ammunition(0, PISTOL_AMMO), 50);
    assert!(refusal(Some(carried()), &[pistol_ammo]).contains("Michael has no weapon that takes this ammunition"));
    let last_one = [(weapon(FRANKLIN, ASSAULT_RIFLE), 0), (ammunition(FRANKLIN, RIFLE_AMMO), 50)];
    assert!(refusal(Some(carried()), &last_one).contains("Franklin has no weapon"));
    assert!(refusal(Some(carried()), &[(ammunition(TREVOR, PISTOL_AMMO), -5)]).contains("less than no ammunition"));
    assert!(refusal(Some(carried()), &[(ammunition(0, GRENADES), -2)]).contains("less than no ammunition"));
    assert!(refusal(Some(carried()), &[(weapon(TREVOR, PISTOL), 2)]).contains("never 2"));
    assert!(refusal(None, &[(weapon(0, PISTOL), 1)]).contains("does not record what the characters carry"));
    assert!(refusal(None, &[pistol_ammo]).contains("does not record what the characters carry"));

    let mut strange = carried();
    strange.slots.push((0, 9, held("weapon_not_known_here", 7, 0)));
    assert!(refusal(Some(strange), &[(weapon(0, COMBAT_PISTOL), 1)]).contains("Michael has something else"));

    // How many characters are known is only told.
    assert!(refusal(Some(carried()), &[(COUNT, 2)]).contains("not one a GTA V save can hold"));
}

/// Every count and every weapon changed and changed back in copies of real
/// saves. Uses the same variables as the other test on real saves.
#[test]
fn real_saves_take_every_change_and_give_it_back()
{
    let saves = std::env::var_os("SA_MOD_MANAGER_REAL_GTA_V_SAVES");
    let root = std::env::var_os("SA_MOD_MANAGER_REAL_GTA_V_ROOT");
    let (Some(saves), Some(root)) = (saves, root) else
    {
        eprintln!("gta_v weapons: skipped (set SA_MOD_MANAGER_REAL_GTA_V_SAVES and SA_MOD_MANAGER_REAL_GTA_V_ROOT)");
        return;
    };
    let codecs = crate::GtaVCodecs::new();
    let root = std::path::Path::new(&root);
    let mut checked = 0usize;
    for entry in std::fs::read_dir(saves).expect("save folder").flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with("SGTA5") && !name.ends_with(".bak")
        {
            let file = std::fs::read(entry.path()).expect("save");
            let decoded = codecs.decrypt_save(root, &file).unwrap_or_else(|error| panic!("{name}: {error}"));
            all_together(&name, &file, |table| return codecs.encrypt_save(root, table).map_err(|error| return error.to_string()), &|file| {
                return codecs.decrypt_save(root, file).expect("the written save");
            });
            // One at a time without the cipher, which only takes time here.
            one_at_a_time(&name, decoded.get(..file.len()).expect("the save"));
            checked += 1;
        }
    }
    assert!(checked > 0, "no GTA V saves checked");
}

/// Every count of the save that is known, and every weapon that is missing.
fn known(table: &Table) -> (Vec<(usize, i32)>, Vec<usize>)
{
    let counts = (0..3 * AMMUNITION_KINDS).map(|item| return AMMUNITION + item * 4);
    let counts = counts.map(|at| return (at, table.i32(at))).filter(|(_, count)| return *count >= 0).collect();
    let weapons = (0..3 * WEAPON_KINDS).map(|item| return WEAPONS + item * 4);
    return (counts, weapons.filter(|at| return table.i32(*at) == 0).collect());
}

/// All counts raised and all missing weapons given in the encrypted file, read
/// again, and changed back.
fn all_together(
    name: &str,
    file: &[u8],
    encode: impl Fn(&[u8]) -> Result<Vec<u8>, String>,
    decode: &dyn Fn(&[u8]) -> Vec<u8>,
)
{
    let table_of = |file: &[u8]| return Table { save: decode(file), origin: file.len() + TABLE_MARKER.len() };
    let before = table_of(file);
    assert_eq!(before.u32(COUNT), 3, "{name}");
    assert_eq!(encode(&before.save).as_deref(), Ok(file), "{name}: unchanged");
    let (counts, missing) = known(&before);
    let edit = |table: &Table, changes: &[(usize, i32)]| {
        let mut save = table.save.clone();
        for (at, value) in changes
        {
            let at = table.origin + at;
            save[at..at + 4].copy_from_slice(&value.to_be_bytes());
        }
        return encode(&save).unwrap_or_else(|refusal| panic!("{name}: {refusal}"));
    };
    let mut changes: Vec<(usize, i32)> = counts.iter().map(|(at, count)| return (*at, count + 1)).collect();
    changes.extend(missing.iter().map(|at| return (*at, 1)));
    let written = edit(&before, &changes);
    assert_ne!(written, file, "{name}");
    let after = table_of(&written);
    for (at, value) in &changes
    {
        assert_eq!(after.i32(*at), *value, "{name}: {at:#x}");
    }
    let mut back = counts.clone();
    back.extend(missing.iter().map(|at| return (*at, 0)));
    assert!(edit(&after, &back) == file, "{name}: the undone save is not the file it was");
    println!("{name}: {} counts and {} missing weapons changed together and back", counts.len(), missing.len());
}

fn one_at_a_time(name: &str, save: &[u8])
{
    let before = Table::of(save.to_vec());
    let (counts, missing) = known(&before);
    let turn = |save: &[u8], changes: &[(usize, i32)]| {
        return changed(save, changes).unwrap_or_else(|refusal| panic!("{name}: {changes:x?}: {refusal}"));
    };
    for (at, count) in &counts
    {
        for wanted in [0, count + 7]
        {
            let written = turn(save, &[(*at, wanted)]);
            assert_eq!(Table::of(written.clone()).i32(*at), wanted, "{name}: {at:#x}");
            assert!(turn(&written, &[(*at, *count)]) == save, "{name}: {at:#x} back from {wanted}");
        }
    }
    for at in &missing
    {
        let written = turn(save, &[(*at, 1)]);
        assert!(turn(&written, &[(*at, 0)]) == save, "{name}: weapon {at:#x} given and taken");
    }
    // A weapon that is taken loses what was fitted to it, and nothing else does.
    let mut fitted = 0usize;
    let carried: Vec<usize> = (0..3 * WEAPON_KINDS).map(|item| return WEAPONS + item * 4).filter(|at| return before.i32(*at) == 1).collect();
    for at in &carried
    {
        let written = turn(save, &[(*at, 0)]);
        let mut back = vec![(*at, 1)];
        // The count that went with the last weapon of its kind comes back by hand.
        let after = Table::of(written.clone());
        back.extend(counts.iter().filter(|(count_at, _)| return after.i32(*count_at) == -1));
        let returned = turn(&written, &back);
        let differing = (0..save.len()).step_by(4).filter(|word| return save[*word..word + 4] != returned[*word..word + 4]).count();
        // The parts, and the checksum over them.
        assert!(matches!(differing, 0 | 2), "{name}: weapon {at:#x} taken and given: {differing} words differ");
        fitted += usize::from(differing == 2);
    }
    println!(
        "{name}: {} counts, {} missing weapons and {} carried ones changed one at a time; {fitted} had more parts than the usual ones",
        counts.len(),
        missing.len(),
        carried.len(),
    );
}
