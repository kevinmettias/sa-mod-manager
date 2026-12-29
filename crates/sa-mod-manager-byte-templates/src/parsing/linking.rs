//! What the names turn out to mean once the whole template is read.

use super::{Parser, Use};
use crate::natives;
use crate::fault::Place;
use crate::syntax::{Callee, MOST_NAMES, PathMeaning, Program, TypeBase, TypeId, TypeKind, TypeUse};
use std::sync::Arc;

/// Everything that `name` may stand for when it is used in `space`, the nearest first.
pub(super) fn seen_from(space: &str, name: &str) -> impl Iterator<Item = String>
{
    let mut around = Some(space).filter(|space| return !space.is_empty());
    let inner = std::iter::from_fn(move || {
        let space = around?;
        around = space.rsplit_once("::").map(|(outer, _)| return outer);
        return Some(space);
    });
    let nested: Vec<String> = inner.map(|space| return format!("{space}::{name}")).collect();
    return nested.into_iter().chain(std::iter::once(name.to_string()));
}

impl Parser<'_>
{
    /// The program, with each name tied to what it means.
    pub(super) fn link(mut self) -> Program
    {
        self.find_announced();
        let callees = self.called.iter().map(|used| return self.meaning_of_call(used)).collect();
        let late = |used: &Use| return seen_from(&used.space, &used.name).find_map(|full| return self.type_ids.get(&full).copied());
        let late_types: Vec<Option<TypeId>> = self.late_types.iter().map(late).collect();
        let paths = std::mem::take(&mut self.paths).iter().map(|used| return self.meaning_of_path(used, &late_types)).collect();
        let main = self.function_ids.get("main").copied();
        return Program {
            dialect: self.preparation.dialect,
            names: self.preparation.names,
            files: self.preparation.files,
            pragmas: self.preparation.pragmas,
            types: self.types,
            functions: self.functions,
            callees,
            late_types,
            paths,
            entries: self.entries,
            body: self.body,
            templates: self.templates,
            begins_with_template: self.begins_with_template,
            main,
        };
    }

    /// `using Name;` in a namespace may announce a type that stands outside of it.
    fn find_announced(&mut self)
    {
        let is_announced = |parser: &Self, id: TypeId| return parser.declaration(id).is_some_and(|known| return matches!(known.kind, TypeKind::Announced));
        let mut found = Vec::new();
        for (full, id) in self.type_ids.iter().filter(|(_, id)| return is_announced(self, **id))
        {
            if let Some((space, name)) = full.rsplit_once("::")
            {
                let around = seen_from(space, name).filter_map(|full| return self.type_ids.get(&full).copied()).find(|around| return !is_announced(self, *around));
                found.extend(around.map(|around| return (*id, around)));
            }
        }
        for (id, around) in found
        {
            let Some(label) = self.declaration(id).map(|declaration| return declaration.name) else
            {
                continue;
            };
            let to = TypeUse { base: TypeBase::Declared(around), endian: None, arguments: Vec::new(), label, place: Place::default() };
            if let Some(declaration) = self.declaration_of(id)
            {
                declaration.kind = TypeKind::Alias { to, size: None };
            }
        }
    }

    fn meaning_of_call(&self, used: &Use) -> Callee
    {
        let built_in = used.name.strip_prefix("builtin::");
        if built_in.is_none()
        {
            let known = seen_from(&used.space, &used.name).find_map(|full| return self.function_ids.get(&full).map(|number| return (*number, full)));
            if let Some((number, full)) = known
            {
                // What the library writes is built in as well, without what it asks of the rest of it.
                let native = if self.library_functions.contains(&number) { natives::find(self.preparation.dialect, &full) } else { None };
                return native.unwrap_or(Callee::Function(number));
            }
        }
        let name = built_in.unwrap_or(&used.name);
        let native = seen_from(&used.space, name).find_map(|full| return natives::find(self.preparation.dialect, &full));
        return native.unwrap_or_else(|| return Callee::Unknown(Arc::from(name)));
    }

    /// The type that `using Name = Type;` gave another name, or the type itself.
    fn behind_names(&self, id: TypeId, late_types: &[Option<TypeId>]) -> TypeId
    {
        let mut behind = id;
        for _ in 0..MOST_NAMES
        {
            let Some(TypeKind::Alias { to, size: None }) = self.declaration(behind).map(|declaration| return &declaration.kind) else
            {
                break;
            };
            behind = match to.base
            {
                TypeBase::Declared(id) => id,
                TypeBase::Late(number) => match late_types.get(number)
                {
                    Some(Some(id)) => *id,
                    _ => break,
                },
                _ => break,
            };
        }
        return behind;
    }

    /// `Shape::Round` is an entry of an enumeration, `limits::MOST` a variable.
    fn meaning_of_path(&mut self, used: &Use, late_types: &[Option<TypeId>]) -> PathMeaning
    {
        if let Some((owner, entry)) = used.name.rsplit_once("::")
        {
            let ids = seen_from(&used.space, owner).filter_map(|full| return self.type_ids.get(&full).copied());
            for id in ids
            {
                let id = self.behind_names(id, late_types);
                let Some(TypeKind::Enumeration { entries, .. }) = self.declaration(id).map(|declaration| return &declaration.kind) else
                {
                    continue;
                };
                if let Some(index) = entries.iter().position(|own| return self.text_of(own.name) == entry)
                {
                    return PathMeaning::Entry(id, index);
                }
            }
        }
        let known = seen_from(&used.space, &used.name).find(|full| return self.variables.contains(full));
        let Some(full) = known else
        {
            return PathMeaning::Unknown(Arc::from(used.name.as_str()));
        };
        return PathMeaning::Variable(self.preparation.names.of(&full));
    }
}
