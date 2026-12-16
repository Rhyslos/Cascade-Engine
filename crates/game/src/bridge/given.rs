//! Putting a module on an entity with the values chosen in the editor for
//! its fields, as Cas's own values (`cas::host::Value`), given through
//! Cas's host tools (`Hosted::attach_with`) before its `init` runs.

use crate::code::{Saved, Type};
use cas::host::Value;

/// A value chosen in the editor for a field of type `ty`, as Cas holds
/// it, or `None` for a type the editor doesn't set or a value that doesn't
/// fit it ([`Type::fits`] is asked first).
pub(super) fn value(ty: &Type, saved: Saved) -> Option<Value> {
    if !ty.fits(&saved) {
        return None;
    }
    Some(match (ty, saved) {
        (Type::Int, Saved::Int(n)) => Value::Int(n),
        (Type::Float, Saved::Int(n)) => Value::Float(n as f64),
        (Type::Float, Saved::Float(x)) => Value::Float(x),
        (Type::Bool, Saved::Bool(b)) => Value::Bool(b),
        (Type::Text, Saved::Text(t)) => Value::Text(t),
        (Type::Vector2, Saved::Numbers(n)) => Value::Vector2([n[0], n[1]]),
        (Type::Colour, Saved::Numbers(n)) => Value::Colour([n[0], n[1], n[2], n[3]]),
        (Type::Option { state, .. }, Saved::Text(path)) => Value::Option {
            state: state.clone(),
            option: path,
        },
        _ => return None,
    })
}
