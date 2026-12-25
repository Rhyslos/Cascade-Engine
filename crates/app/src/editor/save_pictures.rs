//! Saved games' small pictures: taken from the game's view as it's saved,
//! kept beside the save, and shown on the game's own screens
//! (`Screens.setSavePicture`).

use super::Editor;
use super::library_panel::read_picture;
use super::screen_page::Pictures;
use eframe::egui::{self, Rect, pos2};
use eframe::egui_wgpu;
use game::bridge::ScreenState;
use game::saves;
use render::{Camera, Renderer, Sprite, Target};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// How long a save's picture's longest side is, in pixels.
const LONGEST: u32 = 320;

/// The picture asked for, and those shown on screens.
#[derive(Default)]
pub(super) struct SavePictures {
    /// The file of the picture to take from the next view drawn.
    wanted: Option<PathBuf>,
    /// Those shown, by save, with when their file last changed.
    shown: HashMap<String, (egui::TextureHandle, SystemTime)>,
}

/// What a save's picture is kept under among the screens' pictures.
pub(super) fn key(name: &str) -> String {
    format!("save {name}")
}

/// How big the picture of a game `resolution` pixels across is.
fn small(resolution: [u32; 2]) -> [u32; 2] {
    let most = resolution[0].max(resolution[1]).max(1);
    if most <= LONGEST {
        return resolution.map(|v| v.max(1));
    }
    resolution.map(|v| (v * LONGEST / most).max(1))
}

impl SavePictures {
    /// Asks for a picture of the game just saved as `name` in `file`; the
    /// one of an earlier save under that name goes.
    pub(super) fn want(&mut self, file: &Path, name: &str) {
        let Some(folder) = file.parent() else {
            return;
        };
        let picture = saves::picture_file(folder, name);
        let _ = std::fs::remove_file(&picture);
        self.wanted = Some(picture);
    }

    /// Lets go of those on the graphics card, to be made again.
    pub(super) fn forget_shown(&mut self) {
        self.shown.clear();
    }

    /// Leaves out the picture asked for: the game has stopped.
    pub(super) fn forget_wanted(&mut self) {
        self.wanted = None;
    }

    /// Takes the picture asked for, if one is: `sprites` as `looking` sees
    /// them, `shade` laid over them, a game `resolution` pixels across. One that can't be taken is
    /// left out: the save is good without it.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn take(
        &mut self,
        gpu: &egui_wgpu::RenderState,
        renderer: &mut Renderer,
        looking: &Camera,
        resolution: [u32; 2],
        per_unit: f32,
        sprites: &[Sprite],
        background: [f32; 4],
        shade: Option<([f32; 3], &[render::LightShape])>,
    ) {
        let Some(file) = self.wanted.take() else {
            return;
        };
        let size = small(resolution);
        let target = Target::new(&gpu.device, size);
        let camera = Camera {
            pixels_per_unit: per_unit * size[0] as f32 / resolution[0].max(1) as f32,
            ..*looking
        };
        renderer.draw(
            &gpu.device,
            &gpu.queue,
            &target,
            &camera,
            sprites,
            background,
        );
        if let Some((dark, lights)) = shade {
            renderer.shade(&gpu.device, &gpu.queue, &target, &camera, dark, lights);
        }
        let bytes = target
            .pixels(&gpu.device, &gpu.queue)
            .and_then(|pixels| image::RgbaImage::from_raw(size[0], size[1], pixels))
            .and_then(|picture| super::sheet_drawing::png_of(&picture).ok());
        if let Some(bytes) = bytes {
            let _ = crate::files::write_whole(&file, bytes);
        }
    }

    /// The picture of the game saved as `name` in `folder`, if it has one.
    fn texture(
        &mut self,
        ctx: &egui::Context,
        folder: &Path,
        name: &str,
    ) -> Option<egui::TextureId> {
        let file = saves::picture_file(folder, name);
        let when = std::fs::metadata(&file).and_then(|m| m.modified()).ok()?;
        if let Some((texture, seen)) = self.shown.get(name)
            && *seen == when
        {
            return Some(texture.id());
        }
        let picture = read_picture(&file).ok()?;
        let texture = ctx.load_texture(
            key(name),
            egui::ColorImage::from_rgba_unmultiplied(
                [picture.width() as usize, picture.height() as usize],
                picture.as_raw(),
            ),
            egui::TextureOptions::NEAREST,
        );
        let id = texture.id();
        self.shown.insert(name.to_string(), (texture, when));
        Some(id)
    }
}

/// The saves whose pictures `state` shows, each once: no more of a list's
/// than it shows items.
fn names(state: &ScreenState) -> BTreeSet<String> {
    let shown = state.save_pictures.values();
    shown
        .flat_map(|names| names.iter().take(game::screens::MOST_ITEMS))
        .filter(|name| saves::usable_name(name))
        .cloned()
        .collect()
}

impl Editor {
    /// Puts the saves' pictures the screens show among `pictures`; those
    /// no longer shown are let go.
    pub(super) fn add_save_pictures(
        &mut self,
        ctx: &egui::Context,
        state: &ScreenState,
        pictures: &mut Pictures,
    ) {
        let names = names(state);
        self.save_pictures
            .shown
            .retain(|name, _| names.contains(name));
        let Some(folder) = self.saves_folder().filter(|_| !names.is_empty()) else {
            return;
        };
        for name in names {
            if let Some(texture) = self.save_pictures.texture(ctx, &folder, &name) {
                let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                pictures.insert((key(&name), None), (texture, whole));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_small_and_keeps_its_shape() {
        assert_eq!(small([1920, 1080]), [320, 180]);
        assert_eq!(small([160, 90]), [160, 90]);
        assert_eq!(small([0, 0]), [1, 1]);
    }

    #[test]
    fn only_names_a_save_can_have_are_looked_for() {
        let mut state = ScreenState::default();
        let mut show = |part: &str, names: &[&str]| {
            let names = names.iter().map(|n| n.to_string()).collect();
            state.save_pictures.insert(part.into(), names);
        };
        show("Load.Picture", &["One", "../Two"]);
        show("Load.Last", &["One"]);
        let names: Vec<String> = names(&state).into_iter().collect();
        assert_eq!(names, ["One"]);
    }
}
