//! Text in the world (`Text`, + Component › Text): words drawn centred on
//! an entity's place, at a size in the game's pixels and in a colour,
//! moving, turning, growing and hiding with it. Game code sets them, such
//! as a damage number floating up from where a hit landed.

/// The most letters a text holds.
pub const MOST_LETTERS: usize = 1_000;

/// The biggest a text's size may be, in the game's pixels.
pub const BIGGEST: f32 = 1_000.0;

/// Words drawn in the world on an entity.
#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    /// What it says.
    pub words: String,
    /// Its letters' height, in the game's pixels at the entity's size 1.
    pub size: f32,
    /// Red, green, blue and see-through, 0 to 1.
    pub colour: [f32; 4],
    /// Where its middle is from the entity's place, across and up in units
    /// (at the entity's size 1), turning with it: over a head, say.
    pub offset: [f32; 2],
}

impl Default for Text {
    fn default() -> Self {
        Self {
            words: "Words".to_string(),
            size: 10.0,
            colour: [1.0; 4],
            offset: [0.0, 0.0],
        }
    }
}

impl Text {
    /// `words`, cut to [`MOST_LETTERS`].
    pub fn set_words(&mut self, words: &str) {
        self.words = words.chars().take(MOST_LETTERS).collect();
    }

    /// `size` kept from 1 to [`BIGGEST`]; nonsense changes nothing.
    pub fn set_size(&mut self, size: f32) {
        if size.is_finite() {
            self.size = size.clamp(1.0, BIGGEST);
        }
    }
}
