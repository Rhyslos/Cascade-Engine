//! The finished game's program: the player's, with the game's own icon, name,
//! version and maker, and signed.

use editpe::{Image, VersionInfo, VersionStringTable};
use std::path::{Path, PathBuf};

/// Windows' sizes of an icon, in pixels a side.
const SIZES: [u32; 7] = [16, 24, 32, 48, 64, 128, 256];
/// The part of a program that says what it is, in English, in Windows' own
/// letters: what every program has.
const ENGLISH: &str = "040904b0";
/// Where a signature's time comes from, so it lasts longer than what signed
/// it.
const TIME: &str = "http://timestamp.digicert.com";

/// What a program says of itself.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Says {
    pub(crate) name: String,
    pub(crate) version: String,
    pub(crate) studio: String,
    pub(crate) copyright: String,
    pub(crate) description: String,
    /// The program's own file's name.
    pub(crate) file: String,
}

/// The Windows program `program` with `icon` and what `says`: none when it
/// isn't one, as on the computers Cascade is only checked on.
pub(crate) fn dressed(
    program: &[u8],
    icon: Option<&image::RgbaImage>,
    says: &Says,
) -> Result<Option<Vec<u8>>, String> {
    if !program.starts_with(b"MZ") {
        return Ok(None);
    }
    let cant = |e: &dyn std::fmt::Display| format!("its program can't be given its name ({e})");
    let mut image = Image::parse(program).map_err(|e| cant(&e))?;
    let mut has = image.resource_directory().cloned().unwrap_or_default();
    if let Some(icon) = icon {
        // One it had stays in it otherwise, unseen.
        let _ = has.remove_main_icon();
        has.set_main_icon(as_icon(icon)).map_err(|e| cant(&e))?;
    }
    has.set_version_info(&version(says)).map_err(|e| cant(&e))?;
    image.set_resource_directory(has).map_err(|e| cant(&e))?;
    Ok(Some(image.data().to_vec()))
}

fn version(says: &Says) -> VersionInfo {
    let mut info = VersionInfo::default();
    let [major, minor, patch, build] = numbers(&says.version);
    for version in [&mut info.info.file_version, &mut info.info.product_version] {
        version.major = major << 16 | minor;
        version.minor = patch << 16 | build;
    }
    let described = if says.description.is_empty() {
        &says.name
    } else {
        &says.description
    };
    let strings = [
        ("CompanyName", &says.studio),
        ("FileDescription", described),
        ("FileVersion", &says.version),
        ("InternalName", &says.name),
        ("LegalCopyright", &says.copyright),
        ("OriginalFilename", &says.file),
        ("ProductName", &says.name),
        ("ProductVersion", &says.version),
    ];
    info.strings = vec![VersionStringTable {
        key: ENGLISH.to_string(),
        strings: strings
            .into_iter()
            .filter(|(_, words)| !words.is_empty())
            .map(|(name, words)| (name.to_string(), words.clone()))
            .collect(),
    }];
    info
}

/// A version as Windows counts it: four numbers, those of `1.2.0-beta 3` being
/// 1, 2, 0 and 3.
fn numbers(version: &str) -> [u32; 4] {
    let mut all = version
        .split(|c: char| !c.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .map(|part| part.parse::<u32>().unwrap_or(u32::MAX).min(65_535));
    std::array::from_fn(|_| all.next().unwrap_or(0))
}

/// `picture` as a Windows icon in every size.
fn as_icon(picture: &image::RgbaImage) -> Vec<u8> {
    let square = squared(picture);
    let pictures: Vec<(u32, Vec<u8>)> = SIZES
        .iter()
        .filter_map(|size| {
            let mut png = std::io::Cursor::new(Vec::new());
            let sized = sized(&square, *size);
            sized.write_to(&mut png, image::ImageFormat::Png).ok()?;
            Some((*size, png.into_inner()))
        })
        .collect();
    let mut out = Vec::new();
    for number in [0u16, 1, pictures.len() as u16] {
        out.extend(number.to_le_bytes());
    }
    let mut at = 6 + 16 * pictures.len();
    for (size, png) in &pictures {
        // 256 doesn't fit, and is written as 0.
        let side = *size as u8;
        out.extend([side, side, 0, 0, 1, 0, 32, 0]);
        out.extend((png.len() as u32).to_le_bytes());
        out.extend((at as u32).to_le_bytes());
        at += png.len();
    }
    for (_, png) in pictures {
        out.extend(png);
    }
    out
}

/// `picture` in the middle of a square.
fn squared(picture: &image::RgbaImage) -> image::RgbaImage {
    let (w, h) = picture.dimensions();
    if w == h {
        return picture.clone();
    }
    let side = w.max(h);
    let mut square = image::RgbaImage::new(side, side);
    let (x, y) = (i64::from(side - w) / 2, i64::from(side - h) / 2);
    image::imageops::replace(&mut square, picture, x, y);
    square
}

/// The square `picture`, `size` pixels a side: in whole steps where they come
/// out even, so pixel art stays sharp, and close to it where they don't.
fn sized(picture: &image::RgbaImage, size: u32) -> image::RgbaImage {
    use image::imageops::{FilterType, resize};
    let side = picture.width();
    if size.is_multiple_of(side) {
        return resize(picture, size, size, FilterType::Nearest);
    }
    if side < size {
        let larger = side * (size * 4).div_ceil(side);
        let larger = resize(picture, larger, larger, FilterType::Nearest);
        return resize(&larger, size, size, FilterType::Triangle);
    }
    resize(picture, size, size, FilterType::Lanczos3)
}

/// Signs the program at `program` with the certificate at `certificate`, as
/// `password` opens it.
pub(crate) fn sign(program: &Path, certificate: &Path, password: &str) -> Result<(), String> {
    if !certificate.is_file() {
        return Err(format!(
            "it can't be signed: the certificate {} isn't there",
            certificate.display()
        ));
    }
    let tool = signer().ok_or(
        "it can't be signed: Windows' signtool isn't on this computer. It comes with the Windows SDK, which is free",
    )?;
    let mut command = std::process::Command::new(&tool);
    if tool.file_stem().is_some_and(|n| n == "signtool") {
        command
            .args(["sign", "/fd", "sha256", "/td", "sha256", "/tr", TIME, "/f"])
            .arg(certificate)
            .args(["/p", password])
            .arg(program);
    } else {
        let signed = program.with_extension("signed");
        command
            .args(["sign", "-h", "sha256", "-ts", TIME, "-pkcs12"])
            .arg(certificate)
            .args(["-pass", password, "-in"])
            .arg(program)
            .arg("-out")
            .arg(&signed);
        let went = went(command);
        if went.is_ok() {
            std::fs::rename(&signed, program).map_err(|e| e.to_string())?;
        }
        return went;
    }
    went(command)
}

fn went(mut command: std::process::Command) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        /// No window of its own for a tool that only writes words.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let out = command
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("it can't be signed ({e})"))?;
    if out.status.success() {
        return Ok(());
    }
    let mut words = String::from_utf8_lossy(&out.stderr).into_owned();
    words.push_str(&String::from_utf8_lossy(&out.stdout));
    let said = words
        .lines()
        .map(str::trim)
        .find(|line| line.to_lowercase().contains("error"))
        .or_else(|| words.lines().map(str::trim).find(|line| !line.is_empty()))
        .unwrap_or("it didn't say why");
    Err(format!("it can't be signed: {said}"))
}

/// What signs programs on this computer: Windows' own, the newest there is.
fn signer() -> Option<PathBuf> {
    let on_path = |name: &str| {
        let folders = std::env::var_os("PATH")?;
        std::env::split_paths(&folders)
            .map(|folder| folder.join(name))
            .find(|tool| tool.is_file())
    };
    if !cfg!(windows) {
        return on_path("osslsigncode");
    }
    on_path("signtool.exe").or_else(|| {
        let kits = PathBuf::from(std::env::var_os("ProgramFiles(x86)")?);
        let kits = kits.join("Windows Kits/10/bin");
        let mut found: Vec<PathBuf> = std::fs::read_dir(kits)
            .ok()?
            .flatten()
            .map(|entry| entry.path().join("x64/signtool.exe"))
            .filter(|tool| tool.is_file())
            .collect();
        found.sort();
        found.pop()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_is_four_numbers_to_windows() {
        assert_eq!(numbers("1.2.0"), [1, 2, 0, 0]);
        assert_eq!(numbers("v2.0-beta 3"), [2, 0, 3, 0]);
        assert_eq!(numbers("1.99999999999.1"), [1, 65_535, 1, 0]);
        assert_eq!(numbers("spring"), [0; 4]);
    }

    #[test]
    fn an_icon_has_every_size_and_pixel_art_stays_sharp() {
        let picture = image::RgbaImage::from_fn(16, 12, |x, y| {
            image::Rgba([(x * 16) as u8, (y * 20) as u8, 0, 255])
        });
        let square = squared(&picture);
        assert_eq!(square.dimensions(), (16, 16));
        assert_eq!(square.get_pixel(3, 2), picture.get_pixel(3, 0));
        let sharp = sized(&square, 64);
        assert_eq!(sharp.get_pixel(13, 9), square.get_pixel(3, 2));
        for size in SIZES {
            assert_eq!(sized(&square, size).dimensions(), (size, size));
        }
        let icon = as_icon(&picture);
        assert_eq!(&icon[..6], [0, 0, 1, 0, 7, 0]);
        let at = u32::from_le_bytes(icon[6 + 12..6 + 16].try_into().unwrap()) as usize;
        assert_eq!(&icon[at + 1..at + 4], b"PNG");
    }

    #[test]
    fn a_windows_program_says_what_it_is_and_others_are_left_alone() {
        let says = Says {
            name: "Hollow".into(),
            version: "1.2.3".into(),
            studio: "Small Fox".into(),
            copyright: "© 2026 Small Fox".into(),
            description: String::new(),
            file: "Hollow.exe".into(),
        };
        assert_eq!(dressed(b"\x7fELF and so on", None, &says), Ok(None));
        assert!(dressed(b"MZ but nothing more", None, &says).is_err());
        let picture = image::RgbaImage::from_pixel(32, 32, image::Rgba([1, 2, 3, 255]));
        let made = dressed(&small_program(), Some(&picture), &says)
            .unwrap()
            .unwrap();
        let image = Image::parse(made.as_slice()).unwrap();
        let has = image.resource_directory().unwrap();
        let info = has.get_version_info().unwrap().unwrap();
        assert_eq!(info.info.file_version.major, 1 << 16 | 2);
        assert_eq!(info.info.file_version.minor, 3 << 16);
        let said = &info.strings[0].strings;
        assert_eq!(said["ProductName"], "Hollow");
        assert_eq!(
            said["FileDescription"], "Hollow",
            "its name, with no description"
        );
        assert_eq!(said["CompanyName"], "Small Fox");
        assert_eq!(said["LegalCopyright"], "© 2026 Small Fox");
        assert!(has.get_main_icon().unwrap().is_some());
        // Again, as for a new version: it says the new one, once.
        let newer = Says {
            version: "2.0".into(),
            ..says
        };
        let again = dressed(&made, Some(&picture), &newer).unwrap().unwrap();
        let image = Image::parse(again.as_slice()).unwrap();
        let info = image.resource_directory().unwrap().get_version_info();
        assert_eq!(
            info.unwrap().unwrap().strings[0].strings["FileVersion"],
            "2.0"
        );
    }

    /// The smallest 64-bit Windows program there is: a header, and a part
    /// with nothing to run in it.
    fn small_program() -> Vec<u8> {
        let mut out = vec![0u8; 0x400];
        let mut put = |at: usize, bytes: &[u8]| out[at..at + bytes.len()].copy_from_slice(bytes);
        put(0, b"MZ");
        put(0x3c, &0x40u32.to_le_bytes());
        put(0x40, b"PE\0\0");
        put(0x44, &0x8664u16.to_le_bytes());
        put(0x46, &1u16.to_le_bytes());
        put(0x54, &240u16.to_le_bytes());
        put(0x56, &0x22u16.to_le_bytes());
        let options = 0x58;
        put(options, &0x20bu16.to_le_bytes());
        for (at, value) in [
            (4, 0x200u32),
            (16, 0x1000),
            (20, 0x1000),
            (32, 0x1000),
            (36, 0x200),
            (56, 0x2000),
            (60, 0x200),
            (108, 16),
        ] {
            put(options + at, &value.to_le_bytes());
        }
        put(options + 24, &0x1_4000_0000u64.to_le_bytes());
        put(options + 48, &6u16.to_le_bytes());
        put(options + 68, &2u16.to_le_bytes());
        let section = options + 240;
        put(section, b".text\0\0\0");
        for (at, value) in [(8, 0x200u32), (12, 0x1000), (16, 0x200), (20, 0x200)] {
            put(section + at, &value.to_le_bytes());
        }
        put(section + 36, &0x6000_0020u32.to_le_bytes());
        out
    }
}
