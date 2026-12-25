//! Trails: what a fast thing leaves behind it as the game plays. Copies of
//! how it looked, fading (a dash), or a ribbon between two points on it (a
//! sword, an arrow). They're decoration: the editor draws them from where the
//! entity has been, and nothing reads them back.

/// The longest a trail lasts, in seconds.
pub const LONGEST: f32 = 5.0;
/// The most copies one shows at once.
pub const MOST_COPIES: u32 = 16;
/// The furthest a ribbon's end is from its entity, in units.
pub const FURTHEST: f32 = 100.0;

/// What a trail is made of.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// Copies of how it looked.
    Copies {
        /// How many at once.
        count: u32,
        /// All in the trail's colour, or in its own colours.
        plain: bool,
    },
    /// A ribbon between two points on it.
    Ribbon {
        /// The two points, in units from the entity, as it's turned, sized
        /// and mirrored.
        ends: [[f32; 2]; 2],
    },
}

/// An entity's trail.
#[derive(Debug, Clone, PartialEq)]
pub struct Trail {
    /// What it's made of.
    pub kind: Kind,
    /// How long it lasts, in seconds.
    pub lasts: f32,
    /// Its colour, and how solid it is right behind the entity.
    pub colour: [f32; 4],
    /// Whether it adds its light to what's behind it.
    pub adds: bool,
    /// Whether it's on: game code turns it on and off.
    pub on: bool,
}

impl Trail {
    /// Copies behind a dash, off until asked for.
    pub fn copies() -> Self {
        Self {
            kind: Kind::Copies {
                count: 4,
                plain: true,
            },
            lasts: 0.25,
            colour: [0.56, 0.72, 1.0, 0.6],
            adds: false,
            on: false,
        }
    }

    /// A ribbon between `ends`, off until asked for.
    pub fn ribbon(ends: [[f32; 2]; 2]) -> Self {
        Self {
            kind: Kind::Ribbon { ends },
            lasts: 0.15,
            colour: [0.9, 0.95, 1.0, 0.9],
            adds: true,
            on: false,
        }
    }
}

/// What's wrong with a trail, if anything.
pub fn trail_problem(trail: &Trail) -> Option<String> {
    if !(0.0..=LONGEST).contains(&trail.lasts) {
        return Some(format!("it lasts 0 to {LONGEST} seconds"));
    }
    if !trail.colour.iter().all(|c| (0.0..=1.0).contains(c)) {
        return Some("its colour's parts can be 0 to 1".to_string());
    }
    match trail.kind {
        Kind::Copies { count, .. } if !(1..=MOST_COPIES).contains(&count) => {
            Some(format!("it can show 1 to {MOST_COPIES} copies"))
        }
        Kind::Ribbon { ends }
            if !ends
                .iter()
                .flatten()
                .all(|v| (-FURTHEST..=FURTHEST).contains(v)) =>
        {
            Some(format!(
                "its ribbon's ends can be up to {FURTHEST} units from it"
            ))
        }
        _ => None,
    }
}
