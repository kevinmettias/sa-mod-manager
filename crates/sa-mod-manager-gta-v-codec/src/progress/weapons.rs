//! The weapons each character carries, and how much ammunition he has for them.
//!
//! The scripts keep five numbers for every slot a weapon can be in: which weapon
//! it is, its ammunition, the parts on it, its colour and its livery. Weapons
//! that take the same ammunition all have the same count. When a save is loaded
//! the highest of them counts, so a changed one goes into every slot that shares
//! it. The members, and the scripts that prove it, are listed in
//! `docs/formats/gta-v-save.md`; the most a character can carry is in
//! `packages/gta-v/save-layout.toml`.

use super::body_edit::Outcome;
use super::characters::CHARACTERS;
use super::decoded::Change;
use super::edits::SaveEdit;
use super::{Instance, ScriptBlock};
use crate::jooat::stat_hash;
use crate::pso::KIND_INT;
use crate::read_u32_be;

use self::Ammunition::{
    GrenadeLauncher, Grenades, MachineGun, Minigun, Molotovs, Petrol, Pistol, Rifle, Rockets, Shotgun,
    Sniper, StickyBombs, SubmachineGun, TearGas,
};
use self::Supply::{Fixed, Shared};

const CHARACTER_NAMES: [&str; CHARACTERS] = ["Michael", "Franklin", "Trevor"];
/// How many counts and how many weapons the table holds for all three together.
pub(super) const AMMUNITION_ITEMS: usize = CHARACTERS * AMMUNITION.len();
pub(super) const WEAPON_ITEMS: usize = CHARACTERS * WEAPONS.len();

/// Every kind of ammunition a character has one count of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ammunition
{
    Pistol,
    SubmachineGun,
    Rifle,
    MachineGun,
    Shotgun,
    Sniper,
    Minigun,
    GrenadeLauncher,
    Rockets,
    Grenades,
    StickyBombs,
    TearGas,
    Molotovs,
    Petrol,
}

/// The kinds in table order.
const AMMUNITION: [Ammunition; 14] = [
    Pistol, SubmachineGun, Rifle, MachineGun, Shotgun, Sniper, Minigun, GrenadeLauncher, Rockets,
    Grenades, StickyBombs, TearGas, Molotovs, Petrol,
];

impl Ammunition
{
    /// What comes with the first weapon that takes it.
    fn with_first_weapon(self) -> i32
    {
        return match self
        {
            Pistol | SubmachineGun | Rifle | MachineGun | Shotgun | Sniper | Minigun => 100,
            GrenadeLauncher | Rockets | Grenades | StickyBombs | TearGas | Molotovs => 5,
            // One full can.
            Petrol => 4500,
        };
    }
}

/// What a weapon takes.
#[derive(Clone, Copy, Debug)]
enum Supply
{
    Shared(Ammunition),
    /// A weapon that uses nothing up still has a number in its slot.
    Fixed(i32),
}

/// A weapon that has a slot of its own.
#[derive(Clone, Copy, Debug)]
struct Weapon
{
    name: &'static str,
    slot: usize,
    supply: Supply,
    /// The parts every one of them has, a bit each: the standard magazine, and
    /// the scope of a sniper rifle. The game takes a part off whose bit is 0.
    parts: u32,
}

const fn weapon(name: &'static str, slot: usize, supply: Supply, parts: u32) -> Weapon
{
    return Weapon { name, slot, supply, parts };
}

/// The weapons in table order, which is that of the slots.
const WEAPONS: [Weapon; 34] = [
    weapon("weapon_knife", 1, Fixed(0), 0),
    weapon("weapon_nightstick", 2, Fixed(0), 0),
    weapon("weapon_hammer", 3, Fixed(0), 0),
    weapon("weapon_bat", 4, Fixed(0), 0),
    weapon("weapon_crowbar", 5, Fixed(0), 0),
    weapon("weapon_golfclub", 6, Fixed(0), 0),
    weapon("weapon_stungun", 7, Fixed(250), 0),
    weapon("weapon_pistol", 8, Shared(Pistol), 0b10),
    weapon("weapon_combatpistol", 9, Shared(Pistol), 0b1),
    weapon("weapon_appistol", 10, Shared(Pistol), 0b1),
    weapon("weapon_microsmg", 11, Shared(SubmachineGun), 0b1),
    weapon("weapon_smg", 12, Shared(SubmachineGun), 0b10),
    weapon("weapon_assaultrifle", 13, Shared(Rifle), 0b10),
    weapon("weapon_carbinerifle", 14, Shared(Rifle), 0b10),
    weapon("weapon_advancedrifle", 15, Shared(Rifle), 0b1),
    weapon("weapon_mg", 16, Shared(MachineGun), 0b1),
    weapon("weapon_combatmg", 17, Shared(MachineGun), 0b10),
    weapon("weapon_pumpshotgun", 18, Shared(Shotgun), 0),
    weapon("weapon_sawnoffshotgun", 19, Shared(Shotgun), 0),
    weapon("weapon_assaultshotgun", 20, Shared(Shotgun), 0b1),
    weapon("weapon_sniperrifle", 21, Shared(Sniper), 0b11),
    weapon("weapon_heavysniper", 22, Shared(Sniper), 0b1010),
    weapon("weapon_grenadelauncher", 23, Shared(GrenadeLauncher), 0),
    weapon("weapon_rpg", 24, Shared(Rockets), 0),
    weapon("weapon_minigun", 25, Shared(Minigun), 0b1),
    weapon("weapon_grenade", 26, Shared(Grenades), 0),
    weapon("weapon_stickybomb", 27, Shared(StickyBombs), 0),
    weapon("weapon_smokegrenade", 28, Shared(TearGas), 0),
    weapon("weapon_molotov", 29, Shared(Molotovs), 0),
    weapon("weapon_petrolcan", 31, Shared(Petrol), 0),
    weapon("gadget_parachute", 33, Fixed(1), 0),
    weapon("weapon_assaultsmg", 36, Shared(SubmachineGun), 0b1),
    weapon("weapon_bullpupshotgun", 37, Shared(Shotgun), 0),
    weapon("weapon_pistol50", 38, Shared(Pistol), 0b1),
];

/// A weapon the gun shops fit parts to: its name, the parts it has when nothing is
/// left to buy, and the finishes that stand for a colour, a bit each. Of the
/// magazines and scopes only the largest is asked for.
const FITTED: [(&str, u32, u32); 19] = [
    ("weapon_pistol", 0b1_1100, 0b10_0000),
    ("weapon_combatpistol", 0b1110, 0b1_0000),
    ("weapon_appistol", 0b1110, 0b11_0000),
    ("weapon_pistol50", 0b1110, 0b1_0000),
    ("weapon_microsmg", 0b1_1110, 0b110_0000),
    ("weapon_smg", 0b111_1000, 0b1_0000_0000),
    ("weapon_assaultsmg", 0b1_1110, 0b10_0000),
    ("weapon_assaultrifle", 0b1111_1000, 0b1_0000_0000),
    ("weapon_carbinerifle", 0b1_1110_1000, 0b10_0000_0000),
    ("weapon_advancedrifle", 0b1_1110, 0b10_0000),
    ("weapon_mg", 0b110, 0b1_0000),
    ("weapon_combatmg", 0b1_1100, 0b10_0000),
    ("weapon_pumpshotgun", 0b11, 0b1_1100),
    ("weapon_sawnoffshotgun", 0, 0b1),
    ("weapon_assaultshotgun", 0b1_1110, 0),
    ("weapon_bullpupshotgun", 0b111, 0),
    ("weapon_sniperrifle", 0b1101, 0b1_0000),
    ("weapon_heavysniper", 0b1010, 0),
    ("weapon_grenadelauncher", 0b111, 0),
];

/// Weapons of later updates that take the ammunition of the first ones. They
/// stand in a list of their own, in no fixed slot.
const LATER_WEAPONS: [(&str, Ammunition); 12] = [
    ("weapon_snspistol", Pistol),
    ("weapon_heavypistol", Pistol),
    ("weapon_vintagepistol", Pistol),
    ("weapon_marksmanpistol", Pistol),
    ("weapon_combatpdw", SubmachineGun),
    ("weapon_machinepistol", SubmachineGun),
    ("weapon_specialcarbine", Rifle),
    ("weapon_bullpuprifle", Rifle),
    ("weapon_gusenberg", MachineGun),
    ("weapon_musket", Shotgun),
    ("weapon_heavyshotgun", Shotgun),
    ("weapon_marksmanrifle", Sniper),
];

/// The livery of a weapon that has none. An empty slot holds 0 here, too.
const NO_LIVERY: i32 = -1;

/// Where the numbers of one slot are in the decrypted body. Older versions of
/// the game keep no livery.
struct Slot
{
    weapon: usize,
    ammunition: usize,
    parts: Option<usize>,
    tint: Option<usize>,
    livery: Option<usize>,
}

impl Slot
{
    fn find(slots: &Instance<'_, '_>, number: usize) -> Option<Self>
    {
        let place = |name: &str| {
            let (_, at) = slots.member(&format!("{name}_IN_SLOT_{number}"), KIND_INT)?;
            return Some(at);
        };
        return Some(Self {
            weapon: place("WEAPON")?,
            ammunition: place("AMMO")?,
            parts: place("MOD"),
            tint: place("TINT"),
            livery: place("CAMO"),
        });
    }

    fn all(slots: &Instance<'_, '_>) -> Vec<Self>
    {
        return (0..slots.members.len()).map_while(|number| return Self::find(slots, number)).collect();
    }
}

/// What one character carries when the game puts him into the world.
struct Loadout
{
    /// The slots of the first weapons, by number.
    slots: Vec<Slot>,
    /// The list of the later weapons.
    later: Vec<Slot>,
}

impl Loadout
{
    fn find(script: &Instance<'_, '_>, character: usize) -> Option<Self>
    {
        let record = script
            .structure("PP_INFO_STRUCT")?
            .structure("WEAPONS")?
            .structure(&format!("SP{character}_WEAPONS"))?;
        return Some(Self {
            slots: Slot::all(&record.structure("WEAPON_INFO")?),
            later: record.structure("DLC_INFO").as_ref().map(Slot::all).unwrap_or_default(),
        });
    }

    /// Where the count stands of each weapon he carries that takes the
    /// ammunition. `word` reads the body.
    fn counts(&self, ammunition: Ammunition, word: impl Fn(usize) -> Option<u32>) -> Vec<usize>
    {
        let first = WEAPONS.iter().filter_map(|weapon| {
            let slot = self.slots.get(weapon.slot)?;
            let takes_it = matches!(weapon.supply, Shared(shared) if shared == ammunition);
            return (takes_it && word(slot.weapon)? == stat_hash(weapon.name)).then_some(slot.ammunition);
        });
        let hashes: Vec<u32> = LATER_WEAPONS
            .iter()
            .filter(|(_, taken)| return *taken == ammunition)
            .map(|(name, _)| return stat_hash(name))
            .collect();
        let later = self
            .later
            .iter()
            .filter(|slot| return word(slot.weapon).is_some_and(|held| return hashes.contains(&held)))
            .map(|slot| return slot.ammunition);
        return first.chain(later).collect();
    }

    /// How many of his weapons have every part and a colour or a finish, which is
    /// what the game asks for when something was bought in a gun shop.
    fn complete(&self, word: impl Fn(usize) -> Option<u32>) -> usize
    {
        let is_complete = |slot: &Slot| {
            let held = word(slot.weapon)?;
            let (_, needed, finishes) = *FITTED.iter().find(|(name, _, _)| return stat_hash(name) == held)?;
            let (parts, tint) = (word(slot.parts?)?, word(slot.tint?)?);
            return Some(parts & needed == needed && (tint != 0 || parts & finishes != 0));
        };
        return self.slots.iter().filter(|slot| return is_complete(slot) == Some(true)).count();
    }

    /// How much he has, or `None` when he carries nothing that takes it.
    fn held(&self, ammunition: Ammunition, word: impl Fn(usize) -> Option<u32>) -> Option<i32>
    {
        let counts = self.counts(ammunition, &word);
        return counts.into_iter().filter_map(|at| return word(at).map(u32::cast_signed)).max();
    }
}

/// What the three characters carry, in table order: all of Michael's, then
/// Franklin's and Trevor's.
pub(crate) struct Carried
{
    /// `None` for a kind that none of his weapons takes.
    pub(super) ammunition: Vec<Option<i32>>,
    pub(super) weapons: Vec<Option<bool>>,
    /// How many of the weapons have every part and a colour.
    pub(super) complete: i32,
}

impl Carried
{
    /// `None` unless the save has the record of all three.
    pub(super) fn read(script: &Instance<'_, '_>) -> Option<Self>
    {
        let word = |at: usize| return read_u32_be(script.container.body(), at);
        let mut carried = Self { ammunition: Vec::new(), weapons: Vec::new(), complete: 0 };
        for character in 0..CHARACTERS
        {
            let loadout = Loadout::find(script, character)?;
            carried.ammunition.extend(AMMUNITION.map(|kind| return loadout.held(kind, word)));
            carried.weapons.extend(WEAPONS.map(|weapon| {
                return Some(word(loadout.slots.get(weapon.slot)?.weapon)? == stat_hash(weapon.name));
            }));
            let complete = i32::try_from(loadout.complete(word)).unwrap_or(i32::MAX);
            carried.complete = carried.complete.saturating_add(complete);
        }
        return Some(carried);
    }
}

impl SaveEdit<'_, '_>
{
    /// Give weapons to a character, or take them from him. What is given comes
    /// first, so that a pistol in place of another keeps the ammunition.
    pub(super) fn weapons(&mut self, changes: &[Change]) -> Outcome
    {
        if let Some(other) = changes.iter().map(|change| return change.to).find(|to| return !matches!(to, 0 | 1))
        {
            return Err(format!("a weapon is 1 when the character carries it and 0 when he does not, never {other}"));
        }
        for change in changes.iter().filter(|change| return change.to == 1)
        {
            self.give_weapon(change.item)?;
        }
        for change in changes.iter().filter(|change| return change.to == 0)
        {
            self.take_weapon(change.item)?;
        }
        return Ok(());
    }

    fn give_weapon(&mut self, item: usize) -> Outcome
    {
        let (character, weapon) = of_character(item, &WEAPONS)?;
        let loadout = self.loadout(character)?;
        let slot = loadout.slots.get(weapon.slot).ok_or_else(no_record)?;
        if self.body.word(slot.weapon)? != 0
        {
            return Err(format!("{} has something else in the slot of this weapon", name_of(character)));
        }
        let count = match weapon.supply
        {
            Fixed(count) => count,
            Shared(kind) => loadout
                .held(kind, |at| return self.body.word(at).ok())
                .unwrap_or_else(|| return kind.with_first_weapon()),
        };
        self.fill(slot, [stat_hash(weapon.name), count.cast_unsigned(), weapon.parts, 0, NO_LIVERY.cast_unsigned()]);
        return Ok(());
    }

    /// Leave the slot as the game does when the character has no such weapon.
    /// The ammunition goes with the last weapon that takes it.
    fn take_weapon(&mut self, item: usize) -> Outcome
    {
        let (character, weapon) = of_character(item, &WEAPONS)?;
        let loadout = self.loadout(character)?;
        let slot = loadout.slots.get(weapon.slot).ok_or_else(no_record)?;
        self.fill(slot, [0; 5]);
        return Ok(());
    }

    /// Write one slot: the weapon, its ammunition, parts, tint and livery.
    fn fill(&mut self, slot: &Slot, [weapon, ammunition, parts, tint, livery]: [u32; 5])
    {
        self.body.write(slot.weapon, weapon);
        self.body.write(slot.ammunition, ammunition);
        for (at, word) in [(slot.parts, parts), (slot.tint, tint), (slot.livery, livery)]
        {
            if let Some(at) = at
            {
                self.body.write(at, word);
            }
        }
    }

    /// Change how much ammunition a character has. The package says how much he
    /// can have at most.
    pub(super) fn ammunition(&mut self, changes: &[Change]) -> Outcome
    {
        for change in changes
        {
            let (character, kind) = of_character(change.item, &AMMUNITION)?;
            if change.to < 0
            {
                return Err(format!("{} is less than no ammunition at all", change.to));
            }
            let counts = self.loadout(character)?.counts(kind, |at| return self.body.word(at).ok());
            if counts.is_empty()
            {
                let name = name_of(character);
                return Err(format!("{name} has no weapon that takes this ammunition; give him one with it"));
            }
            for at in counts
            {
                self.body.write(at, change.to.cast_unsigned());
            }
        }
        return Ok(());
    }

    fn loadout(&self, character: usize) -> Outcome<Loadout>
    {
        return ScriptBlock::find(self.body.container)
            .and_then(|script| return Loadout::find(&script, character))
            .ok_or_else(no_record);
    }
}

/// Which character an item of the table belongs to, and which of `things` it is.
fn of_character<Thing: Copy>(item: usize, things: &[Thing]) -> Outcome<(usize, Thing)>
{
    let character = item.checked_div(things.len()).ok_or_else(no_record)?;
    let thing = item.checked_rem(things.len()).and_then(|index| return things.get(index).copied());
    return Ok((character, thing.ok_or_else(no_record)?));
}

fn name_of(character: usize) -> &'static str
{
    return CHARACTER_NAMES.get(character).copied().unwrap_or("The character");
}

fn no_record() -> String
{
    return "this save does not record what the characters carry".to_owned();
}
