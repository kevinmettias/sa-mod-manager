//! Tests of the answers of Steam's servers, made up in their form.

use super::*;

fn facts() -> OnlineFacts
{
    return OnlineFacts { app_id: "4711".to_string(), ..OnlineFacts::default() };
}

#[test]
fn an_address_has_the_number_of_the_app_and_nothing_else_about_anybody()
{
    for question in QUESTIONS
    {
        let address = question.address("4711").expect("a number of an app");
        assert!(address.starts_with("https://") && address.contains("4711"), "{address}");
        for word in ["key=", "steamid", "token", "access"]
        {
            assert!(!address.contains(word), "{address}");
        }
        assert_eq!(question.address("4711&key=1"), None);
        assert_eq!(question.address(""), None);
    }
}

#[test]
fn the_answers_are_read_and_dated()
{
    let mut facts = facts();
    let answers = [
        (Question::GlobalPercents, r#"{"achievementpercentages":{"achievements":[{"name":"FIRST","percent":"57.4"},{"name":"SECOND","percent":3},{"name":"X"}]}}"#),
        (Question::PlayersNow, r#"{"response":{"player_count":8235,"result":1}}"#),
        (Question::News, r#"{"appnews":{"appid":4711,"newsitems":[
            {"title":"An update","url":"https://example.org/a","contents":"It is out.","feedlabel":"Announcements","feedname":"steam_community_announcements","date":1700000000},
            {"title":"Новости о GTA","url":"https://example.org/b","date":1695000000},
            {"title":"No page","url":"file:///c:/x","date":1690000000},{"title":"No date"}]}}"#),
        (Question::Store, r#"{"4711":{"success":true,"data":{"price_overview":{"final_formatted":"9,99€","discount_percent":50},
            "recommendations":{"total":12},"release_date":{"coming_soon":false,"date":"2 Dec, 2008"},"achievements":{"total":3}}}}"#),
    ];
    for (now, (question, answer)) in (100..).zip(answers)
    {
        question.take_answer(answer, &mut facts, now).expect("an answer");
    }
    assert_eq!(facts.global_percents, BTreeMap::from([("FIRST".to_string(), 57.4), ("SECOND".to_string(), 3.0)]));
    assert_eq!((facts.global_percents_unix, facts.players_now, facts.news_unix, facts.store_unix), (Some(100), Some(8235), Some(102), Some(103)));
    let news: Vec<(&str, &str, bool)> =
        facts.news.iter().map(|item| return (item.title.as_str(), item.address.as_str(), item.official)).collect();
    assert_eq!(news, [("An update", "https://example.org/a", true), ("No page", "", false)]);
    let store = facts.store.as_ref().expect("the store");
    assert_eq!((store.price.as_deref(), store.discount_percent, store.achievements), (Some("9,99€"), 50, Some(3)));
}

#[test]
fn an_answer_without_what_was_asked_keeps_what_was_known()
{
    let mut facts = facts();
    Question::PlayersNow.take_answer(r#"{"response":{"player_count":10}}"#, &mut facts, 5).expect("an answer");
    let known = facts.clone();
    for question in QUESTIONS
    {
        for wrong in ["{}", "", "<html>", r#"{"4711":{"success":false}}"#]
        {
            assert!(question.take_answer(wrong, &mut facts, 6).is_err(), "{question:?} {wrong}");
        }
    }
    assert_eq!(facts, known);
}
