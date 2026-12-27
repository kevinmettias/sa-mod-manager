//! Sessions are listed by when they started, also those of one second.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn sessions_of_one_second_are_listed_by_when_they_started()
{
    let SessionFixture { root, live } = fixture();
    // The process ids and the text of the nanoseconds both say the opposite.
    let in_order = ["save-1798311740-900-99000000-7", "save-1798311740-200-100000000-0", "save-1798311740-200-100000000-1"];
    for id in in_order
    {
        write_session(&root, &session_record(&root, id, &live, "finalized")).fixture("write a session");
    }

    let listed: Vec<String> = list_sessions(&root).into_iter().map(|session| return session.session_id).collect();

    assert_eq!(listed, in_order.map(String::from).into_iter().rev().collect::<Vec<_>>(), "the newest comes first");
    fs::remove_dir_all(&root).fixture("remove fixture");
}
