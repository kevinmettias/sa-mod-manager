use crate::trials::{found_pattern, notes, stopped, warnings};
use crate::Dialect;

#[test]
fn a_section_is_built_and_read()
{
    let text = "
        struct Pair { u16 a; u16 b; };
        Pair pair @ 0;
        auto own = std::mem::create_section(\"own\");
        std::mem::copy_value_to_section(pair, own, 2);
        u32 first @ 0 in own; u8 bytes[2] @ 6 in own;
        first = 0x01020304; bytes[1] = 0xAB;
        Pair copy @ 2 in own;
        std::print(\"{} {:X} {:X} {}\", std::mem::get_section_size(own), copy.a, first, bytes[1]);
        std::mem::copy_section_to_section(0, 1, own, 0, 2);
        std::print(\"{:X} {:X}\", first, pair.a);";
    let outcome = found_pattern(text, &[0x11, 0x22, 0x33, 0x44]);
    assert_eq!(notes(&outcome), ["8 102 1020304 171", "1023322 2211"]);
    // Nothing of it is in the file, so nothing of it is among the fields.
    assert_eq!(outcome.fields.len(), 1);
    assert_eq!(warnings(&outcome).len(), 1);
}

#[test]
fn a_section_has_an_end_of_its_own_and_a_limit()
{
    let text = "
        auto own = std::mem::create_section(\"own\");
        std::mem::set_section_size(own, 3);
        u8 all[while(!std::mem::eof())] @ 0 in own;
        std::print(\"{} {}\", std::core::member_count(all), $);";
    assert_eq!(notes(&found_pattern(text, &[1; 9])), ["3 0"]);
    let fault = stopped("auto own = std::mem::create_section(\"own\"); std::mem::set_section_size(own, 1 << 40);", Dialect::Pattern, &[]);
    assert!(fault.message.contains("sections"), "{fault}");
}

#[test]
fn what_is_packed_stays_packed_and_is_no_reason_to_stop()
{
    let text = "
        u8 packed[2] @ 0; auto own = std::mem::create_section(\"own\");
        if (!hex::dec::zlib_decompress(packed, own, 15)) std::print(\"{}\", std::mem::get_section_size(own));
        u8 after @ 2;";
    let outcome = found_pattern(text, &[1, 2, 3]);
    assert_eq!((notes(&outcome), outcome.fields.len()), (vec!["0"], 2));
}
