//! The program's name and everything spelled from it, in one place, so
//! renaming the program means changing only this file.

/// The program's name, as people read it.
pub(crate) const NAME: &str = "Cascade Engine";

/// The name in lower case, words joined by dashes: the program's file,
/// its settings folder and the start of its installer's name.
pub(crate) const APP_ID: &str = "cascade-engine";

/// The editor's settings folder, apart from the launcher's so each window
/// keeps its own size and place.
pub(crate) const EDITOR_APP_ID: &str = "cascade-engine-editor";

/// The player's program: what plays a game with no editor.
pub(crate) const PLAYER_ID: &str = "cascade-player";

/// The names the program had before, newest first: their settings folders
/// are brought across once (`carry_settings_over`), so a rename keeps the
/// recent projects and window sizes.
pub(crate) const OLD_APP_IDS: &[&str] = &["veer-game-engine"];

/// The logo, for the window's corner and the taskbar.
pub(crate) const LOGO_PNG: &[u8] = include_bytes!("../../../branding/logo-256.png");

/// Where new builds are published.
pub(crate) const UPDATE_REPO: &str = "Rhyslos/Cascade-Engine";

/// The installer each release carries.
pub(crate) const INSTALLER_NAME: &str = "cascade-engine-setup.exe";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_agree() {
        assert_eq!(APP_ID, NAME.to_lowercase().replace(' ', "-"));
        assert_eq!(INSTALLER_NAME, format!("{APP_ID}-setup.exe"));
        assert_eq!(EDITOR_APP_ID, format!("{APP_ID}-editor"));
        let programs = include_str!("../Cargo.toml");
        for id in [APP_ID, PLAYER_ID] {
            assert!(programs.contains(&format!("name = \"{id}\"")), "{id}");
        }
        assert_eq!(UPDATE_REPO.matches('/').count(), 1);
    }

    #[test]
    fn the_logo_reads_as_a_picture() {
        let icon = eframe::icon_data::from_png_bytes(LOGO_PNG).unwrap();
        assert_eq!((icon.width, icon.height), (256, 256));
    }
}
