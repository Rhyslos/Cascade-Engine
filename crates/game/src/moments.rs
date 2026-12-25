//! Moments: what makes a hit felt, made once in a file of its own
//! (`SwordHit.cmoment`, TOML) and played by name. A moment is parts, each
//! with when it starts and how long it lasts: a freeze, a shake, a flash,
//! an effect, a sound, a push in, slow motion, a lean towards it, a push
//! back, a squash and a fade.
//!
//! Its times are the player's: a freeze takes its own time, though no tick
//! of the game runs in it. What it does at a time is worked out from the
//! time alone ([`Moment::feel`]), so its page shows just what the game does.

use serde::{Deserialize, Serialize};

/// A moment file's extension.
pub const EXTENSION: &str = "cmoment";
/// The file's format: a newer one is refused.
pub const FORMAT: u32 = 1;
/// The most bytes a moment file may have.
pub const MAX_BYTES: usize = 1 << 20;
/// The most parts one moment may have.
pub const MOST_PARTS: usize = 64;
/// The longest a part may wait, or last, in seconds.
pub const LONGEST: f32 = 10.0;
/// The strongest shake, longest lean and push back, in units, and the
/// furthest a moment may be felt from.
pub const FURTHEST: f32 = 1_000.0;
/// The most a whole moment is turned up.
pub const STRONGEST: f32 = 10.0;
/// The most a push in or a squash changes size, as a share.
pub const MOST_BY: f32 = 0.9;

/// A moment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Moment {
    /// The format its file has.
    pub format: u32,
    /// How strong all of it is: 1 as its parts say.
    pub strength: f32,
    /// How far from the middle of the view it's felt, in units: whole
    /// within half of it, and weaker from there. 0 for anywhere.
    pub far: f32,
    /// What happens, and when.
    #[serde(rename = "part", skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Part>,
}

/// One thing a moment does.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Part {
    /// When it starts, in seconds.
    pub at: f32,
    /// How long it lasts, in seconds; an effect and a sound last as long as
    /// they do.
    #[serde(default)]
    pub lasts: f32,
    /// What it is.
    #[serde(flatten)]
    pub does: Does,
}

/// What a part of a moment does.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "does", rename_all = "lowercase")]
pub enum Does {
    /// Everything stops.
    Freeze,
    /// The game runs at a share of its speed.
    Slow {
        /// The share.
        speed: f32,
    },
    /// The picture shakes, dying away.
    Shake {
        /// By up to this many units.
        strength: f32,
    },
    /// The gamepad rumbles, dying away.
    Rumble {
        /// How strongly, 0 to 1.
        strength: f32,
    },
    /// A colour: over what it happens to, or the whole picture.
    Flash {
        /// The colour, and how solid.
        colour: [f32; 4],
        /// Over the whole picture, dying away.
        #[serde(default)]
        whole: bool,
    },
    /// An effect plays where it happens.
    Effect {
        /// The effect's file, by its key.
        effect: String,
    },
    /// A sound plays where it happens.
    Sound {
        /// The sound's file, by its key.
        sound: String,
        /// How loud: 1 as the sound is.
        #[serde(default = "one")]
        volume: f32,
    },
    /// The picture comes closer, and goes back.
    Zoom {
        /// By this share.
        by: f32,
    },
    /// The picture leans towards where it happens, and back.
    Pan {
        /// By up to this many units.
        by: f32,
    },
    /// What it happens to is pushed away from where it came from.
    Push {
        /// This many units.
        by: f32,
    },
    /// What it happens to is squashed, and springs back.
    Squash {
        /// By this share: below 0 it's stretched up.
        by: f32,
    },
    /// The whole picture goes to a colour and comes back.
    Fade {
        /// The colour, and how solid at its most.
        colour: [f32; 4],
    },
}

fn one() -> f32 {
    1.0
}

impl Default for Moment {
    fn default() -> Self {
        Self {
            format: FORMAT,
            strength: 1.0,
            far: 0.0,
            parts: Vec::new(),
        }
    }
}

/// What's felt of a moment at a time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Feel {
    /// How far the picture shakes, in units.
    pub shake: f32,
    /// How strongly the gamepad rumbles, 0 to 1.
    pub rumble: f32,
    /// How much closer the picture is, as a share.
    pub closer: f32,
    /// How far the picture leans towards it, in units.
    pub lean: f32,
    /// How far what it happens to has been pushed by now, in units.
    pub pushed: f32,
    /// How much what it happens to is stretched, across and up.
    pub stretch: [f32; 2],
    /// The colour over what it happens to.
    pub on_it: Option<[f32; 4]>,
    /// The colour over the level, under its screens.
    pub flash: Option<[f32; 4]>,
    /// The colour over everything.
    pub fade: Option<[f32; 4]>,
}

impl Default for Feel {
    fn default() -> Self {
        Self {
            shake: 0.0,
            rumble: 0.0,
            closer: 0.0,
            lean: 0.0,
            pushed: 0.0,
            stretch: [1.0, 1.0],
            on_it: None,
            flash: None,
            fade: None,
        }
    }
}

impl Moment {
    /// How long it lasts, in seconds, but for its effects and sounds.
    pub fn length(&self) -> f32 {
        self.parts
            .iter()
            .map(|p| p.at + p.lasts)
            .fold(0.0, f32::max)
    }

    /// How strong it is `distance` units from the middle of the view: 0
    /// where it isn't felt.
    pub fn near(&self, distance: f32) -> f32 {
        if self.far <= 0.0 {
            return 1.0;
        }
        ((self.far - distance) / (self.far / 2.0)).clamp(0.0, 1.0)
    }

    /// What's felt `at` seconds into it, all of it `strong` times as strong.
    pub fn feel(&self, at: f32, strong: f32) -> Feel {
        let mut feel = Feel::default();
        for part in &self.parts {
            if at < part.at {
                continue;
            }
            let share = if part.lasts > 0.0 {
                (at - part.at) / part.lasts
            } else {
                1.0
            };
            let left = 1.0 - share;
            if let Does::Push { by } = part.does {
                // Fast at first, and it stays where it's pushed to.
                feel.pushed += by * strong * (1.0 - left.max(0.0).powi(2));
            }
            if share >= 1.0 {
                continue;
            }
            // There and back.
            let wave = (std::f32::consts::PI * share).sin();
            let as_solid = |[r, g, b, a]: [f32; 4], share: f32| {
                Some([r, g, b, (a * share * strong).clamp(0.0, 1.0)])
            };
            match &part.does {
                Does::Shake { strength } => feel.shake += strength * strong * left * left,
                Does::Rumble { strength } => feel.rumble += strength * strong * left * left,
                Does::Zoom { by } => feel.closer += by * strong * wave,
                Does::Pan { by } => feel.lean += by * strong * wave,
                Does::Squash { by } => {
                    let by = (by * strong * wave).clamp(-MOST_BY, MOST_BY);
                    feel.stretch[0] *= 1.0 + by;
                    feel.stretch[1] *= 1.0 - by;
                }
                Does::Flash { colour, whole } if *whole => feel.flash = as_solid(*colour, left),
                Does::Flash { colour, .. } => feel.on_it = as_solid(*colour, 1.0),
                Does::Fade { colour } => feel.fade = as_solid(*colour, wave),
                Does::Freeze
                | Does::Slow { .. }
                | Does::Effect { .. }
                | Does::Sound { .. }
                | Does::Push { .. } => {}
            }
        }
        feel
    }

    /// Whether it does something to what it's played on, so it needs one.
    pub fn needs_someone(&self) -> bool {
        self.parts.iter().any(|p| {
            matches!(
                p.does,
                Does::Push { .. } | Does::Squash { .. } | Does::Flash { whole: false, .. }
            )
        })
    }

    /// The parts starting from `from` up to `to`, in the order they start.
    pub fn starting(&self, from: f32, to: f32) -> Vec<&Part> {
        let mut found: Vec<&Part> = self
            .parts
            .iter()
            .filter(|p| p.at >= from && p.at < to)
            .collect();
        found.sort_by(|a, b| a.at.total_cmp(&b.at));
        found
    }

    /// Brings every number within what's allowed.
    pub fn tidy(&mut self) {
        self.format = FORMAT;
        self.strength = within(self.strength, 0.0, STRONGEST, 1.0);
        self.far = within(self.far, 0.0, FURTHEST, 0.0);
        self.parts.truncate(MOST_PARTS);
        for part in &mut self.parts {
            part.at = within(part.at, 0.0, LONGEST, 0.0);
            part.lasts = within(part.lasts, 0.0, LONGEST, 0.0);
            match &mut part.does {
                Does::Slow { speed } => *speed = within(*speed, 0.0, 1.0, 1.0),
                Does::Rumble { strength } => *strength = within(*strength, 0.0, 1.0, 0.0),
                Does::Shake { strength: by } | Does::Pan { by } | Does::Push { by } => {
                    *by = within(*by, 0.0, FURTHEST, 0.0);
                }
                Does::Zoom { by } | Does::Squash { by } => {
                    *by = within(*by, -MOST_BY, MOST_BY, 0.0);
                }
                Does::Sound { volume, .. } => *volume = within(*volume, 0.0, 2.0, 1.0),
                Does::Flash { colour, .. } | Does::Fade { colour } => {
                    *colour = colour.map(|v| within(v, 0.0, 1.0, 1.0));
                }
                Does::Freeze | Does::Effect { .. } => {}
            }
        }
    }
}

/// Moments ready to start one's own from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Ready {
    /// A sword on a slime.
    #[default]
    Hit,
    /// The last blow.
    BigHit,
    /// Something blows up.
    Bang,
    /// Someone lands from high up.
    Landing,
    /// The player is hurt.
    Hurt,
    /// Something is picked up.
    PickedUp,
}

impl Ready {
    /// Every one, in the order they're shown.
    pub const ALL: [Self; 6] = [
        Self::Hit,
        Self::BigHit,
        Self::Bang,
        Self::Landing,
        Self::Hurt,
        Self::PickedUp,
    ];

    /// What people call it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Hit => "Hit",
            Self::BigHit => "Big hit",
            Self::Bang => "Bang",
            Self::Landing => "Landing",
            Self::Hurt => "Hurt",
            Self::PickedUp => "Picked up",
        }
    }

    /// What it does.
    pub fn moment(self) -> Moment {
        let white = |whole| Does::Flash {
            colour: [1.0; 4],
            whole,
        };
        let shake = |strength| Does::Shake { strength };
        let parts = match self {
            Self::Hit => vec![
                (0.0, 0.06, Does::Freeze),
                (0.0, 0.1, white(false)),
                (0.06, 0.22, shake(0.15)),
                (0.06, 0.12, Does::Push { by: 0.5 }),
            ],
            Self::BigHit => vec![
                (0.0, 0.12, Does::Freeze),
                (0.0, 0.16, white(false)),
                (0.12, 0.4, Does::Slow { speed: 0.3 }),
                (0.12, 0.4, shake(0.35)),
                (0.0, 0.5, Does::Zoom { by: 0.08 }),
                (0.12, 0.2, Does::Push { by: 1.5 }),
            ],
            Self::Bang => vec![
                (0.0, 0.04, Does::Freeze),
                (0.0, 0.15, white(true)),
                (0.04, 0.6, shake(0.5)),
            ],
            Self::Landing => vec![
                (0.0, 0.18, Does::Squash { by: 0.25 }),
                (0.0, 0.2, shake(0.12)),
            ],
            Self::Hurt => vec![
                (0.0, 0.08, Does::Freeze),
                (
                    0.0,
                    0.25,
                    Does::Flash {
                        colour: [0.85, 0.1, 0.1, 0.45],
                        whole: true,
                    },
                ),
                (0.08, 0.3, shake(0.25)),
                (0.08, 0.15, Does::Push { by: 1.0 }),
            ],
            Self::PickedUp => vec![
                (0.0, 0.16, Does::Squash { by: -0.25 }),
                (
                    0.0,
                    0.12,
                    Does::Flash {
                        colour: [1.0, 1.0, 0.7, 0.8],
                        whole: false,
                    },
                ),
            ],
        };
        Moment {
            far: 20.0,
            parts: parts
                .into_iter()
                .map(|(at, lasts, does)| Part { at, lasts, does })
                .collect(),
            ..Moment::default()
        }
    }
}

/// `value` within `from` to `to`, or `otherwise` when it isn't a number.
fn within(value: f32, from: f32, to: f32, otherwise: f32) -> f32 {
    if value.is_finite() {
        value.clamp(from, to)
    } else {
        otherwise
    }
}

/// Reads a moment's file, its numbers brought within what's allowed, or
/// says why it can't be read.
pub fn read(text: &str) -> Result<Moment, String> {
    if text.len() > MAX_BYTES {
        return Err("it's too big to be a moment's file".into());
    }
    let mut moment: Moment =
        toml::from_str(text).map_err(|why| format!("it can't be read: {}", why.message()))?;
    if moment.format > FORMAT {
        return Err("it was made by a newer Cascade Engine: update to open it".into());
    }
    moment.tidy();
    Ok(moment)
}

/// A moment as its file has it.
pub fn write(moment: &Moment) -> String {
    // Numbers and words always become text.
    toml::to_string(moment).unwrap_or_default()
}

#[cfg(test)]
#[path = "moments_tests.rs"]
mod tests;
