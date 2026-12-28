use super::*;
use crate::made_up::MadeUp;
use sa_mod_manager_machine_code::Width;

const PLAYER: u64 = 0x100_0200;
const HEALTH: u64 = 0x100_1540;

fn game(width: Width) -> MadeUp
{
    let game = MadeUp::game(width);
    let pointer = |at: u64| return at.to_le_bytes()[..width.pointer_bytes()].to_vec();
    // The module has the player, and the player what they are made of.
    game.put(0x40_0100, &pointer(PLAYER));
    game.put(PLAYER + 0x18, &pointer(HEALTH - 0x40));
    // Something of the heap leads there too, but nothing leads to it.
    game.put(0x100_3000, &pointer(HEALTH));
    return game;
}

#[test]
fn the_way_from_a_module_to_a_place_is_found()
{
    for width in [Width::Bits32, Width::Bits64]
    {
        let game = game(width);
        let map = PointerMap::of(&game);
        assert_eq!(map.count(), 3);
        let ways = map.ways_to(&game, HEALTH, PointerOptions::default());
        assert_eq!(ways.iter().map(ToString::to_string).collect::<Vec<_>>(), ["[[main+0x100]+0x18]+0x40"]);
        assert_eq!(ways[0].find(&game, &Names::new()), Some(HEALTH));
        let short = PointerOptions { depth: 1, ..PointerOptions::default() };
        assert_eq!(map.ways_to(&game, HEALTH, short), []);
        let narrow = PointerOptions { farthest_step: 0x10, ..PointerOptions::default() };
        assert_eq!(map.ways_to(&game, HEALTH, narrow), []);
    }
}

#[test]
fn a_way_that_leads_elsewhere_after_a_restart_is_dropped()
{
    let game = game(Width::Bits32);
    let accident = Place::parse("[main+100]+1340").expect("a place");
    let ways = [Place::parse("[[main+100]+18]+40").expect("a place"), accident];
    assert_eq!(still_leading(&game, &ways, HEALTH).len(), 2);
    game.put(PLAYER + 0x18, &0x100_2000_u32.to_le_bytes());
    assert_eq!(still_leading(&game, &ways, 0x100_2040), ways[..1]);
}
