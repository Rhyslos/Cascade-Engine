//! Links made in the editor (roadmap step 39): one entity's event linked
//! to a method of a component on another entity (or the same one), saved
//! with the level and made as the game starts, exactly as `link` written
//! in code makes one (Cas's `Hosted::link`).
//!
//! A link is kept on the entity that sends the event. Its event is the
//! entity's own (`Entered`, `Landed`; [`ENTITY`]) or one of its
//! components' (`Opened` on its `Door`), and it goes to a method of one of
//! the receiving entity's components, by the component's module name.

use crate::world::EntityId;

/// What [`Link::from`] names for an event the entity itself sends, as the
/// library's `Entity` does (`Entered`, `Landed`, `Frame`).
pub const ENTITY: &str = "Entity";

/// The most links one entity sends.
pub const MOST_LINKS: usize = 256;

/// One link: the sending entity's event, from the entity itself or one of
/// its components, to a method of a component on `to`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// Whose event it is: [`ENTITY`] for the entity's own, or the module
    /// name of one of its components.
    pub from: String,
    /// The event's name, as written in the library or the module.
    pub event: String,
    /// The entity whose component hears it.
    pub to: EntityId,
    /// The component on `to` whose method runs, by its module's name.
    pub module: String,
    /// The method that runs, as written in the module.
    pub method: String,
}

/// The event `event` of an entity itself, by the name it has now: files kept
/// from before some were renamed say the old one.
pub fn event_now(event: &str) -> &str {
    match event {
        "ClipEnded" => "AnimationEnded",
        event => event,
    }
}

impl Link {
    /// The link as people read it: "Entered → Door.open on Gate".
    pub fn shown(&self, to_name: &str) -> String {
        let from = if self.from == ENTITY {
            String::new()
        } else {
            format!("{}.", self.from)
        };
        format!(
            "{from}{} → {}.{} on {to_name}",
            self.event, self.module, self.method
        )
    }
}

/// What's wrong with `link`, sent by the entity `sender` in `world`, in
/// words with the fix, or `None` when it can be made: its entities, its
/// components, its event and method as the game's code has them
/// (`modules`, each entity's own events `entity_events`), and the method
/// taking exactly what the event carries.
pub fn trouble(
    world: &crate::world::World,
    sender: EntityId,
    link: &Link,
    modules: &[crate::code::Module],
    entity_events: &[crate::code::Signature],
) -> Option<String> {
    let from = world.get(sender)?;
    let Some(to) = world.get(link.to) else {
        return Some(format!(
            "{}'s link {} goes to an entity that's been deleted. Link it to another entity, \
             or remove it.",
            from.name,
            link.shown("(deleted)")
        ));
    };
    let shown = link.shown(&to.name);
    let module = |name: &str| modules.iter().find(|m| m.name == name);
    let has = |e: &crate::world::Entity, name: &str| e.code.iter().any(|c| c.module == name);
    // Its event.
    let event = if link.from == ENTITY {
        match entity_events.iter().find(|e| e.name == link.event) {
            Some(event) => event,
            None => {
                return Some(format!(
                    "{}'s link {shown}: an entity sends no event called {}. Its events are {}.",
                    from.name,
                    link.event,
                    listed(entity_events.iter().map(|e| e.name.as_str()))
                ));
            }
        }
    } else {
        if !has(from, &link.from) {
            return Some(format!(
                "{}'s link {shown} is from its {} component, which it no longer has. Add one, \
                 or remove the link.",
                from.name, link.from
            ));
        }
        let Some(sending) = module(&link.from) else {
            return Some(format!(
                "{}'s link {shown} is from {}, which isn't in the game's code any more (renamed \
                 or removed?). Remove the link, or make it again.",
                from.name, link.from
            ));
        };
        match sending.events.iter().find(|e| e.name == link.event) {
            Some(event) => event,
            None => {
                return Some(format!(
                    "{}'s link {shown}: {} has no event called {}{}. Remove the link, or make \
                     it again.",
                    from.name,
                    link.from,
                    link.event,
                    if sending.events.is_empty() {
                        String::new()
                    } else {
                        format!(
                            " (its events are {})",
                            listed(sending.events.iter().map(|e| e.name.as_str()))
                        )
                    }
                ));
            }
        }
    };
    // Its method.
    if !has(to, &link.module) {
        return Some(format!(
            "{}'s link {shown} goes to {}'s {} component, which it no longer has. Add one to \
             {}, or link to another.",
            from.name, to.name, link.module, to.name
        ));
    }
    let Some(hearing) = module(&link.module) else {
        return Some(format!(
            "{}'s link {shown} goes to {}, which isn't in the game's code any more (renamed or \
             removed?). Remove the link, or make it again.",
            from.name, link.module
        ));
    };
    let Some(method) = hearing.methods.iter().find(|m| m.name == link.method) else {
        return Some(format!(
            "{}'s link {shown}: {} has no method called {}{}. Choose another, or write \
             `method {}({})` in {}.",
            from.name,
            link.module,
            link.method,
            if hearing.methods.is_empty() {
                String::new()
            } else {
                format!(
                    " (its methods are {})",
                    listed(hearing.methods.iter().map(|m| m.name.as_str()))
                )
            },
            link.method,
            written(&event.takes),
            hearing.file
        ));
    };
    if method.takes != event.takes {
        return Some(format!(
            "{}'s link {shown}: {} carries {}, but {}.{} takes {}. Write `method {}({})` in {}.",
            from.name,
            event.name,
            carried(&event.takes),
            link.module,
            link.method,
            carried(&method.takes),
            link.method,
            written(&event.takes),
            hearing.file
        ));
    }
    None
}

/// Names joined as people list them: "a, b and c".
fn listed<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let names: Vec<&str> = names.collect();
    match names.as_slice() {
        [] => "none".to_string(),
        [one] => format!("`{one}`"),
        [rest @ .., last] => format!(
            "{} and `{last}`",
            rest.iter()
                .map(|n| format!("`{n}`"))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// What an event carries, or a method takes, in words: "nothing", "an
/// `Entity`", "an `int` and a `string`".
fn carried(types: &[String]) -> String {
    if types.is_empty() {
        return "nothing".to_string();
    }
    let each: Vec<String> = types
        .iter()
        .map(|t| {
            let an = matches!(
                t.chars().next(),
                Some('a' | 'e' | 'i' | 'o' | 'u' | 'A' | 'E' | 'I' | 'O' | 'U')
            );
            format!("{} `{t}`", if an { "an" } else { "a" })
        })
        .collect();
    match each.as_slice() {
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
        [] => unreachable!(),
    }
}

/// Values of `types` written as a method takes them: `Entity who`,
/// `int value, string value2`.
fn written(types: &[String]) -> String {
    types
        .iter()
        .enumerate()
        .map(|(n, t)| {
            let name = if t == "Entity" {
                "who".to_string()
            } else {
                "value".to_string()
            };
            if n == 0 {
                format!("{t} {name}")
            } else {
                format!("{t} {name}{}", n + 1)
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}
