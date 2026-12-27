//! A model's pictures: PNG and JPEG, told by how they begin, made smaller if
//! they're too big.

use crate::model::{Limits, Picture};
use image::{ImageFormat, ImageReader};
use std::io::Cursor;

/// The picture in `bytes`; `left` is how many bytes of pixels there's still
/// room for.
pub(crate) fn read(bytes: &[u8], limits: &Limits, left: &mut u64) -> Result<Picture, String> {
    let open = || {
        let reader = ImageReader::new(Cursor::new(bytes))
            .with_guessed_format()
            .map_err(|e| format!("it can't be read ({e})"))?;
        // Whatever else the program could read, a model has these two.
        match reader.format() {
            Some(ImageFormat::Png | ImageFormat::Jpeg) => Ok(reader),
            _ => Err("it isn't a PNG or a JPEG".to_string()),
        }
    };
    let damaged = |e: image::ImageError| format!("it's damaged ({e})");
    let [wide, high]: [u32; 2] = open()?.into_dimensions().map_err(damaged)?.into();
    let side = limits.picture_side.max(1);
    let most = wide.max(high).max(1);
    let share = f64::from(side.min(most)) / f64::from(most);
    let [w, h] = [wide, high].map(|n| ((f64::from(n) * share) as u32).max(1));
    // With its smaller copies, a third more.
    let takes = u64::from(w) * u64::from(h) * 16 / 3;
    if takes > *left {
        return Err("there's no room for more pictures in one model".into());
    }
    let mut reader = open()?;
    let mut bounds = image::Limits::default();
    bounds.max_image_width = Some(4 * side);
    bounds.max_image_height = Some(4 * side);
    bounds.max_alloc = Some(1 << 30);
    reader.limits(bounds);
    let mut whole = reader.decode().map_err(damaged)?.into_rgba8();
    if [whole.width(), whole.height()] != [w, h] {
        whole = image::imageops::resize(&whole, w, h, image::imageops::FilterType::Triangle);
    }
    *left -= takes;
    Ok(Picture {
        size: [w, h],
        pixels: whole.into_raw(),
        is_sharp: false,
        repeats: [true; 2],
    })
}
