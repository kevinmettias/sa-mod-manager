//! The raw view's field tree: field paths split into nested segments.

use crate::capabilities::save_layout::annotated::AnnotatedField;

/// One node of the field tree; leaves name an annotated field by index.
#[derive(Clone, Debug)]
pub(crate) struct RawFieldNode
{
    pub label: String,
    pub field_index: Option<usize>,
    pub children: Vec<RawFieldNode>,
}

/// Split a field path into tree segments, keeping `[index]` tokens intact.
pub(crate) fn path_segments(path: &str) -> Vec<String>
{
    let mut segments = Vec::new();
    let mut current = String::new();
    let mut in_bracket = false;
    for character in path.chars()
    {
        if character == '['
        {
            if !current.is_empty()
            {
                segments.push(std::mem::take(&mut current));
            }
            current.push(character);
            in_bracket = true;
        }
        else if character == ']'
        {
            current.push(character);
            in_bracket = false;
        }
        else if character == '.' && !in_bracket
        {
            if !current.is_empty()
            {
                segments.push(std::mem::take(&mut current));
            }
        }
        else
        {
            current.push(character);
        }
    }
    if !current.is_empty()
    {
        segments.push(current);
    }
    return segments;
}

/// Build the nested field tree for every annotated field.
pub(crate) fn field_tree(fields: &[AnnotatedField]) -> Vec<RawFieldNode>
{
    let mut nodes = Vec::new();
    for (index, field) in fields.iter().enumerate()
    {
        let segments = path_segments(&field.path);
        insert_field(&mut nodes, &segments, index);
    }
    return nodes;
}

fn insert_field(nodes: &mut Vec<RawFieldNode>, segments: &[String], field_index: usize)
{
    let Some((head, rest)) = segments.split_first() else
    {
        return;
    };
    let existing = nodes.iter().position(|node| node.label == *head);
    let index = if let Some(index) = existing
    {
        index
    }
    else
    {
        nodes.push(RawFieldNode {
            label: head.clone(),
            field_index: None,
            children: Vec::new(),
        });
        nodes.len().saturating_sub(1)
    };
    if rest.is_empty()
    {
        if let Some(node) = nodes.get_mut(index)
        {
            node.field_index = Some(field_index);
        }
        return;
    }
    if let Some(node) = nodes.get_mut(index)
    {
        insert_field(&mut node.children, rest, field_index);
    }
}
