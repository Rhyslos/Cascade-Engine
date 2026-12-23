//! The types values have in a flow, and how a value of one fits a slot of
//! another.

/// What kind of value it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    /// A whole number.
    Whole,
    /// A number, with a fraction or without.
    Number,
    /// True or false.
    Bool,
    /// One of a list of choices.
    Choice,
    /// An entity.
    Entity,
    /// Words.
    Words,
    /// A place, a direction or a size: across and up.
    Place,
    /// A colour.
    Colour,
    /// Whatever is joined.
    Any,
    /// One thing of the list joined to the same node.
    Item,
}

/// A value's type.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Type {
    /// What kind of value.
    pub kind: Kind,
    /// For a choice, the list it's one of (`Action`), and its file after an
    /// `@` when it's another file's (`Tool@code/farmer`); empty for any.
    pub of: String,
    /// Whether it's a list of them.
    pub many: bool,
}

const NAMES: [(Kind, &str); 10] = [
    (Kind::Whole, "whole"),
    (Kind::Number, "number"),
    (Kind::Bool, "bool"),
    (Kind::Choice, "choice"),
    (Kind::Entity, "entity"),
    (Kind::Words, "words"),
    (Kind::Place, "place"),
    (Kind::Colour, "colour"),
    (Kind::Any, "any"),
    (Kind::Item, "item"),
];

impl Type {
    /// One value of this kind.
    pub fn one(kind: Kind) -> Self {
        Self {
            kind,
            of: String::new(),
            many: false,
        }
    }

    /// One of this list of choices.
    pub fn choice(of: &str) -> Self {
        Self {
            kind: Kind::Choice,
            of: of.to_string(),
            many: false,
        }
    }

    /// A type as a file writes it: `whole`, `choice:Action`, `entity[]`.
    pub fn read(text: &str) -> Option<Self> {
        let (text, many) = match text.strip_suffix("[]") {
            Some(one) => (one, true),
            None => (text, false),
        };
        let (name, of) = text.split_once(':').unwrap_or((text, ""));
        let kind = NAMES.iter().find(|(_, n)| *n == name)?.0;
        // The engine's lists from before their names changed.
        let of = match of {
            "Clip" => "Animation",
            "ClipsFile" => "AnimationsFile",
            "BoneClip" => "BoneAnimation",
            of => of,
        };
        Some(Self {
            kind,
            of: of.to_string(),
            many,
        })
    }

    /// As a file writes it.
    pub fn write(&self) -> String {
        let name = NAMES
            .iter()
            .find(|(k, _)| *k == self.kind)
            .map_or("any", |(_, n)| n);
        let of = if self.of.is_empty() {
            String::new()
        } else {
            format!(":{}", self.of)
        };
        format!("{name}{of}{}", if self.many { "[]" } else { "" })
    }

    /// One of what it's a list of.
    pub fn item(&self) -> Self {
        Self {
            many: false,
            ..self.clone()
        }
    }

    /// The list's name without its file.
    pub fn choices_name(&self) -> &str {
        self.of.split('@').next().unwrap_or_default()
    }

    /// The file its list is in, if it's another file's.
    pub fn choices_file(&self) -> Option<&str> {
        self.of.split_once('@').map(|(_, file)| file)
    }

    /// Whether it's a number of either kind.
    pub fn is_number(&self) -> bool {
        !self.many && matches!(self.kind, Kind::Whole | Kind::Number)
    }

    /// Whether nothing is known of it yet.
    pub fn is_open(&self) -> bool {
        matches!(self.kind, Kind::Any | Kind::Item)
    }

    /// What it's called on the page.
    pub fn name(&self) -> String {
        let one = match self.kind {
            Kind::Whole => "whole number",
            Kind::Number => "number",
            Kind::Bool => "true or false",
            Kind::Choice => "choice",
            Kind::Entity => "entity",
            Kind::Words => "words",
            Kind::Place => "place",
            Kind::Colour => "colour",
            Kind::Any | Kind::Item => "anything",
        };
        if self.many {
            format!("list ({one})")
        } else if self.kind == Kind::Choice && !self.of.is_empty() {
            format!("choice ({})", self.choices_name())
        } else {
            one.to_string()
        }
    }

    /// Whether a value of this type can go into a slot of `slot`: the same
    /// type, a whole number as a number, an entity as its place, and
    /// anything as words.
    pub fn fits(&self, slot: &Type) -> bool {
        if self.many != slot.many {
            return self.is_open() && !self.many && slot.is_open();
        }
        if slot.is_open() || self.is_open() {
            return true;
        }
        if self.kind == slot.kind {
            return self.kind != Kind::Choice
                || self.of.is_empty()
                || slot.of.is_empty()
                || self.choices_name() == slot.choices_name();
        }
        !self.many
            && matches!(
                (self.kind, slot.kind),
                (Kind::Whole, Kind::Number) | (Kind::Entity, Kind::Place) | (_, Kind::Words)
            )
    }

    /// A game code's type (`int`, `Array(Entity)`, `Tool`) as a flow has
    /// it, or none for one flows don't know. `is_choice` says whether a name
    /// is a list of choices.
    pub fn from_cas(ty: &str, is_choice: impl Fn(&str) -> bool) -> Option<Self> {
        if let Some(inner) = ty
            .strip_prefix("Array(")
            .and_then(|rest| rest.strip_suffix(')'))
        {
            let one = Self::from_cas(inner, is_choice)?;
            return (!one.many).then_some(Self { many: true, ..one });
        }
        Some(match ty {
            "int" => Self::one(Kind::Whole),
            "float" => Self::one(Kind::Number),
            "bool" => Self::one(Kind::Bool),
            "string" => Self::one(Kind::Words),
            "Entity" => Self::one(Kind::Entity),
            "Vector2" => Self::one(Kind::Place),
            "Colour" => Self::one(Kind::Colour),
            name if is_choice(name) => Self::choice(name),
            _ => return None,
        })
    }
}
