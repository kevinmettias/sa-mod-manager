//! Arrays with more entries than there may be fields, such as the points of a picture.
//!
//! When every entry is laid out alike, only the first ones are listed and the others are one
//! field. Everything behind the array is found that way, where a fault would end the run.

use super::nodes::{Label, NodeId, Shape};
use super::types::{Concrete, Extent, Kind};
use super::{Machine, Stop};
use crate::syntax::{ArraySize, AttributeKind, Declaration, ExpressionKind, Role, StatementKind, TypeKind};
use std::rc::Rc;

/// How deep structures may be in one another for this to look into them.
const MOST_LEVELS: usize = 16;

impl<'t> Machine<'t>
{
    /// How many entries of an array are listed when `for_one` fields went to the first one.
    pub(super) fn entries_to_list(&mut self, of: &Concrete<'t>, count: u64, for_one: usize) -> Result<u64, Stop>
    {
        let room = self.nodes.room();
        let wanted = usize::try_from(count.saturating_sub(1)).unwrap_or(usize::MAX).saturating_mul(for_one);
        if wanted <= room || !self.is_laid_out_alike(of, 0)?
        {
            return Ok(count);
        }
        // Half of what is left is for all that comes after the array.
        let listed = (room / 2).checked_div(for_one).unwrap_or_default();
        return Ok(u64::try_from(listed).unwrap_or(u64::MAX).saturating_add(1).min(count));
    }

    /// One field for all the entries from the one numbered `listed` on.
    pub(super) fn place_the_rest(&mut self, list: NodeId, of: &Concrete<'t>, listed: u64, count: u64) -> Result<(), Stop>
    {
        let more = count.saturating_sub(listed);
        let length = self.size_of_type(of)?.checked_mul(more);
        let Some(length) = length else
        {
            return Err(self.fault(format!("{count} entries are more than any file has")));
        };
        self.next_parent = Some(list);
        let at = self.take_room(length)?;
        let node = self.add_node(Label::Index(listed), of.label, at, length, Shape::Bytes)?;
        let extra = self.nodes.extra(node);
        extra.name = Some(Rc::from(format!("[{listed} ... {}]", count.saturating_sub(1))));
        extra.shown = Some(Rc::from(format!("{more} more entries, laid out like the ones before")));
        self.warn_once("an array has more entries than can be listed, so only the first ones are");
        return Ok(());
    }

    /// Whether every value of the type has the same fields at the same distances.
    fn is_laid_out_alike(&mut self, of: &Concrete<'t>, level: usize) -> Result<bool, Stop>
    {
        self.take_steps(1)?;
        return match &of.kind
        {
            Kind::Plain(_) | Kind::Padding => Ok(true),
            Kind::Entry(id) => Ok(!self.enumeration(*id)?.is_made),
            Kind::Row(entry, Extent::Count(_)) if level < MOST_LEVELS => self.is_laid_out_alike(entry, level.saturating_add(1)),
            Kind::Group(id, None) if level < MOST_LEVELS => {
                let Some(TypeKind::Group(group)) = self.declaration(*id).map(|declaration| return &declaration.kind) else
                {
                    return Ok(false);
                };
                if !group.takes.is_empty()
                {
                    return Ok(false);
                }
                for parent in &group.parents
                {
                    let parent = self.resolve(parent)?;
                    if !self.is_laid_out_alike(&parent, level.saturating_add(1))?
                    {
                        return Ok(false);
                    }
                }
                for statement in &group.body
                {
                    let StatementKind::Declare(declaration) = &statement.kind else
                    {
                        return Ok(false);
                    };
                    if !is_plainly_placed(declaration)
                    {
                        return Ok(false);
                    }
                    let member = self.resolve(&declaration.type_use)?;
                    if !self.is_laid_out_alike(&member, level.saturating_add(1))?
                    {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            _ => Ok(false),
        };
    }
}

/// Whether nothing about a field depends on what is in the file.
fn is_plainly_placed(declaration: &Declaration) -> bool
{
    let has_known_size = match &declaration.size
    {
        None => true,
        Some(ArraySize::Count(count)) => matches!(count.kind, ExpressionKind::Whole(_)),
        Some(_) => false,
    };
    let is_elsewhere = declaration.at.is_some() || declaration.pointer.is_some() || declaration.section.is_some() || declaration.bits.is_some();
    let moves = |kind: AttributeKind| return matches!(kind, AttributeKind::Size | AttributeKind::NoAddress);
    return has_known_size
        && !is_elsewhere
        && declaration.role == Role::Placed
        && declaration.arguments.is_empty()
        && !declaration.attributes.iter().any(|attribute| return moves(attribute.kind));
}
