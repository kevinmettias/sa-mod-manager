
/// Index of an ordering phrase that stands on its own word boundaries, so
/// "download before" or "payload after" is not read as an instruction.
fn order_phrase_index(line: &str, phrases: &[&str]) -> Option<usize>
{
    for phrase in phrases
    {
        let mut offset = 0;
        while let Some(index) = line[offset..].find(phrase)
        {
            let start = offset + index;
            let end = start + phrase.len();
            let before = line[..start].chars().next_back();
            let after = line[end..].chars().next();
            let starts_cleanly = before
                .map(|character| !character.is_alphanumeric())
                .unwrap_or(true);
            let ends_cleanly = after
                .map(|character| !character.is_alphanumeric())
                .unwrap_or(true);
            let stands_alone = starts_cleanly && ends_cleanly;
            if stands_alone
            {
                return Some(start);
            }
            offset = end;
        }
    }
    return None;
}
