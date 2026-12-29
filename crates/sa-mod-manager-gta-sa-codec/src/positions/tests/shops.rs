//! Which door belongs to which list of goods, read from made-up files.

use super::{at, named, position_sources, refusal};

const SHOP: &str = "gta-sa.shop-positions";
const GOODS: &str = "section prices\r\n\tsection CARMODS\r\n\t\tnto_b_s 1\r\n\tend\r\nend\r\n\
    section shops\r\n\tsection CSchp # BINCO\r\n\t\ttype clothes\r\n\t\titem vest\r\n\tend\r\n\
    \tsection carmod2\r\n\t\ttype carmods\r\n\tend\r\nend\r\n";

fn install(path: &str, goods: &str) -> Option<Vec<u8>>
{
    let text = match path
    {
        "data/shopping.dat" => goods,
        "data/gta.dat" => "IPL DATA\\ONE.IPL\n",
        "DATA/ONE.IPL" => "enex\n10, 20, 5, 0, 1, 1, 8, 11, 21, 5, 0, 0, 4, \"CSCHP\", 0, 2, 0, 24\n\
             11, 21, 5, 0, 1, 1, 8, 11, 21, 5, 0, 15, 4, \"CSCHP\", 0, 2, 0, 24\n\
             30, 40, 5, 0, 1, 1, 8, 11, 21, 5, 0, 0, 4, \"CARMODS\", 0, 2, 0, 24\n\
             50, 60, 5, 0, 1, 1, 8, 11, 21, 5, 0, 0, 4, \"BAR1\", 0, 2, 0, 24\nend\n\
             grge\n100, 200, 5, 110, 200, 100, 210, 9, 1, 1, modlast\n\
             300, 400, 5, 310, 400, 300, 410, 9, 1, 1, vEcmod\n\
             500, 600, 5, 510, 600, 500, 610, 9, 1, 1, burg_lk\nend\n",
        _ => return None,
    };
    return Some(text.as_bytes().to_vec());
}

#[test]
fn a_shop_is_at_the_doors_outside_that_lead_to_its_goods()
{
    let read = |path: &str| return install(path, GOODS);
    // The list of the third garage is not in this file, and nobody sells anything in a bar.
    assert_eq!(named(SHOP, &read), vec![at("cschp", 10.0, 20.0), at("carmod2", 105.0, 205.0)]);
    assert_eq!(position_sources(SHOP, &read).expect("sources"), vec!["data/shopping.dat", "data/gta.dat", "DATA/ONE.IPL"]);
}

#[test]
fn without_a_list_of_goods_there_is_no_shop()
{
    let read = |path: &str| return install(path, "section prices\nend\n");
    assert!(refusal(SHOP, &read).contains(SHOP));
}
