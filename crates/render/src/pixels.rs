//! The game's pixels: how many make a world unit, the size of the picture
//! the game is drawn at (its resolution), and how that picture is scaled
//! to fill the window.
//!
//! The game is always drawn at its own resolution into a small picture,
//! then that picture is scaled up. So a pixel-art game stays exactly as
//! drawn at any window size, and a game looks the same on every screen.

/// How the game's picture is scaled to fill the space it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scaling {
    /// By whole numbers only (2×, 3×…), the largest that fits, with bars
    /// round it: every game pixel is the same number of screen pixels, so
    /// pixel art stays crisp.
    PixelPerfect,
    /// As large as fits, keeping its shape, with bars only where the
    /// shapes differ: fills more of the space, smoothed.
    Smooth,
}

/// What the game does on a screen whose shape differs from its picture's
/// (an ultrawide monitor, an old 4:3 one).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Shapes {
    /// Its picture's shape kept, with bars where the screen's differs.
    #[default]
    Bars,
    /// The picture grows to the screen's shape: a wider or taller screen
    /// sees more of the world, nothing cut or stretched.
    ShowMore,
    /// The picture fills the screen, keeping its shape: what doesn't fit is
    /// cut off at the edges.
    Crop,
    /// The picture fills the screen, stretched out of shape.
    Stretch,
}

/// Where the game's picture goes on a screen, as [`PixelSettings::fit_shape`]
/// works it out: its size and corner on screen (the corner may be off the
/// screen, cropped), how many screen pixels a game pixel takes across and
/// up, and the resolution it's drawn at (bigger than the game's own when
/// showing more).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShapeFit {
    /// The picture's size on screen, in screen pixels.
    pub size: [f32; 2],
    /// Its top-left corner from the screen's, in screen pixels: below
    /// zero when cropped.
    pub offset: [f32; 2],
    /// How many screen pixels a game pixel takes, across and up.
    pub scale: [f32; 2],
    /// The resolution it's drawn at, in game pixels.
    pub resolution: [u32; 2],
}

/// The game's pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PixelSettings {
    /// Game pixels per world unit: a 16-pixel sprite is one unit tall at
    /// 16.
    pub per_unit: f32,
    /// The size of the picture the game is drawn at, in game pixels.
    pub resolution: [u32; 2],
    /// How that picture fills the space it has.
    pub scaling: Scaling,
    /// Whether pictures are blended between their pixels when drawn
    /// bigger: for high-resolution art. Pixel art stays sharp without.
    pub smooth_pictures: bool,
    /// What it does on a screen of another shape.
    pub shapes: Shapes,
}

impl Default for PixelSettings {
    fn default() -> Self {
        Self {
            per_unit: 16.0,
            resolution: [320, 180],
            scaling: Scaling::PixelPerfect,
            smooth_pictures: false,
            shapes: Shapes::Bars,
        }
    }
}

/// Where the game's picture goes in a space `room` screen pixels: its
/// size, and its corner's distance from the space's top-left, in screen
/// pixels, centred.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    /// The picture's size on screen, in screen pixels.
    pub size: [f32; 2],
    /// Its top-left corner, from the space's top-left, in screen pixels.
    pub offset: [f32; 2],
    /// How many screen pixels a game pixel takes, each way.
    pub scale: f32,
}

impl PixelSettings {
    /// Where the game's picture goes in a space `room` screen pixels.
    /// Pixel-perfect takes the largest whole scale that fits; in a space
    /// too small for 1×, it shrinks to fit, so the whole picture always
    /// shows (the project lead's choice: shrunk, it can't stay sharp).
    pub fn fit(&self, room: [f32; 2]) -> Fit {
        let [w, h] = [
            self.resolution[0].max(1) as f32,
            self.resolution[1].max(1) as f32,
        ];
        let largest = (room[0] / w).min(room[1] / h).max(0.0);
        let scale = match self.scaling {
            Scaling::PixelPerfect if largest >= 1.0 => largest.floor(),
            Scaling::PixelPerfect | Scaling::Smooth => largest,
        };
        let size = [w * scale, h * scale];
        Fit {
            size,
            offset: [
                ((room[0] - size[0]) / 2.0).round(),
                ((room[1] - size[1]) / 2.0).round(),
            ],
            scale,
        }
    }

    /// Where the game's picture goes on a screen `room` pixels big, as
    /// `shapes` says (pixel-perfect sizes kept whole where it can).
    pub fn fit_shape(&self, room: [f32; 2], shapes: Shapes) -> ShapeFit {
        let [w, h] = [
            self.resolution[0].max(1) as f32,
            self.resolution[1].max(1) as f32,
        ];
        let sharp = self.scaling == Scaling::PixelPerfect;
        let centred = |size: [f32; 2]| {
            [
                ((room[0] - size[0]) / 2.0).round(),
                ((room[1] - size[1]) / 2.0).round(),
            ]
        };
        match shapes {
            Shapes::Bars => {
                let fit = self.fit(room);
                ShapeFit {
                    size: fit.size,
                    offset: fit.offset,
                    scale: [fit.scale; 2],
                    resolution: self.resolution,
                }
            }
            Shapes::ShowMore => {
                let scale = self.fit(room).scale.max(f32::EPSILON);
                let resolution = [
                    ((room[0] / scale).floor() as u32).clamp(1, 8192),
                    ((room[1] / scale).floor() as u32).clamp(1, 8192),
                ];
                let size = [resolution[0] as f32 * scale, resolution[1] as f32 * scale];
                ShapeFit {
                    size,
                    offset: centred(size),
                    scale: [scale; 2],
                    resolution,
                }
            }
            Shapes::Crop => {
                let mut scale = (room[0] / w).max(room[1] / h).max(0.0);
                if sharp && scale >= 1.0 {
                    scale = scale.ceil();
                }
                let size = [w * scale, h * scale];
                ShapeFit {
                    size,
                    offset: centred(size),
                    scale: [scale; 2],
                    resolution: self.resolution,
                }
            }
            Shapes::Stretch => ShapeFit {
                size: room,
                offset: [0.0, 0.0],
                scale: [room[0] / w, room[1] / h],
                resolution: self.resolution,
            },
        }
    }
}
