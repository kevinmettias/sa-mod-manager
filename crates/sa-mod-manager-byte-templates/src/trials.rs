//! What the tests of this crate share: running a template and looking a field up.

use crate::{Dialect, Fault, Field, Level, NoIncludes, Outcome, RunOptions, Template};

pub fn run(text: &str, dialect: Dialect, bytes: &[u8]) -> Outcome
{
    let template = Template::parse(text, dialect, &NoIncludes).unwrap_or_else(|fault| panic!("{fault}\n{text}"));
    return template.run(&bytes, &RunOptions::default());
}

/// Runs a template that has to work, and gives back what it found.
pub fn found(text: &str, dialect: Dialect, bytes: &[u8]) -> Outcome
{
    let outcome = run(text, dialect, bytes);
    assert_eq!(outcome.fault, None, "{:?}\n{text}", outcome.messages);
    return outcome;
}

pub fn found_pattern(text: &str, bytes: &[u8]) -> Outcome
{
    return found(text, Dialect::Pattern, bytes);
}

pub fn found_template(text: &str, bytes: &[u8]) -> Outcome
{
    return found(text, Dialect::Template, bytes);
}

/// Why a template stops that has to stop.
pub fn stopped(text: &str, dialect: Dialect, bytes: &[u8]) -> Fault
{
    return run(text, dialect, bytes).fault.unwrap_or_else(|| panic!("it ran to its end\n{text}"));
}

/// The field at a path like `chunks/[1]/length`.
pub fn at<'f>(outcome: &'f Outcome, path: &str) -> &'f Field
{
    let mut fields = &outcome.fields;
    let mut last = None;
    for name in path.split('/')
    {
        let names: Vec<&str> = fields.iter().map(|field| return field.name.as_str()).collect();
        let field = fields.iter().find(|field| return field.name == name).unwrap_or_else(|| panic!("no `{name}` of `{path}` in {names:?}"));
        fields = &field.children;
        last = Some(field);
    }
    return last.expect("a path");
}

/// How the field at a path is shown.
pub fn shown(outcome: &Outcome, path: &str, bytes: &[u8]) -> String
{
    return at(outcome, path).shown_value(&bytes);
}

/// What a template printed.
pub fn notes(outcome: &Outcome) -> Vec<&str>
{
    return outcome.messages.iter().filter(|message| return message.level == Level::Note).map(|message| return message.text.as_str()).collect();
}

/// What was warned about while a template ran.
pub fn warnings(outcome: &Outcome) -> Vec<&str>
{
    return outcome.messages.iter().filter(|message| return message.level == Level::Warning).map(|message| return message.text.as_str()).collect();
}

/// What each expression of the pattern language comes to, printed.
pub fn each(expressions: &[(&str, &str)], bytes: &[u8])
{
    for (expression, wanted) in expressions
    {
        let outcome = found_pattern(&format!("std::print(\"{{}}\", {expression});"), bytes);
        assert_eq!(notes(&outcome), [*wanted], "{expression}");
    }
}

/// What each expression of the 010 Editor comes to, printed with the letter it is given.
pub fn each_printed(expressions: &[(&str, &str, &str)], bytes: &[u8])
{
    for (letter, expression, wanted) in expressions
    {
        let outcome = found_template(&format!("Printf(\"%{letter}\", {expression});"), bytes);
        assert_eq!(notes(&outcome).concat(), *wanted, "{expression}");
    }
}
