//! Readme prose that mentions "need"/"require" without declaring a dependency.
//!
//! The requirement detector matches words such as `need`, so three kinds of
//! prose become false dependency insights unless they are recognised first:
//! asset credits ("Model from: Forza 4 … Need for Speed Rivals"), usage advice
//! ("you will need to press the key") and support prose ("if you need help").
include!("readme_prose_parts/part_01.rs");
include!("readme_prose_parts/part_02.rs");
