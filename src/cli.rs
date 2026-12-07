include!("cli_parts/part_01.rs");
include!("cli_parts/part_02.rs");
include!("cli_parts/part_03.rs");
include!("cli_parts/part_04.rs");
include!("cli_parts/part_05.rs");
// part_07 stays before part_06: part_06 ends with a test module, and clippy
// rejects items (including another include's functions) after one.
include!("cli_parts/part_07.rs");
include!("cli_parts/part_06.rs");
