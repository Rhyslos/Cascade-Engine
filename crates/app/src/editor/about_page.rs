//! Project settings › Identity, but for the version, and Logs and reports:
//! who made the game, and what it writes down when something's wrong.

use super::Editor;
use crate::about::About;
use crate::log;
use crate::ui::fields::{self, Number};
use crate::ui::theme::colour;
use crate::ui::widgets;
use eframe::egui::Ui;

impl Editor {
    /// The Identity page's rows under the version.
    pub(super) fn about_rows(&mut self, ui: &mut Ui) {
        let Some(project) = &self.project else {
            return;
        };
        let was = project.file.about.clone();
        let mut now = was.clone();
        let name = project.file.name.clone();
        fields::section_caps(ui, "Who made it");
        for (label, about, hint, line) in [
            (
                "Studio",
                "You, or your studio: shown by Windows as who made the game.",
                "Your name",
                &mut now.studio,
            ),
            (
                "Website",
                "Where players find you: said when the game crashes, with where its report is.",
                "example.com",
                &mut now.website,
            ),
            (
                "Copyright",
                "Shown with the game's file.",
                "© 2026 Your name",
                &mut now.copyright,
            ),
            (
                "Description",
                "The game in a sentence, shown with its file.",
                "What it's about",
                &mut now.description,
            ),
            (
                "Name of the save folder",
                "Where an exported game keeps its players' saves. It stays when the game is renamed, so nobody loses theirs.",
                &name,
                &mut now.save_folder,
            ),
        ] {
            if fields::setting_row(ui, label, about, !line.is_empty(), |ui| {
                fields::text_box(ui, label, line, hint, f32::INFINITY);
            }) {
                line.clear();
            }
        }
        if let Some(why) = now.save_folder_trouble() {
            fields::tip_line_in(ui, &why, colour::WARNING);
        }
        if now != was {
            now.tidy();
            self.keep_about(now);
        }
    }

    fn keep_about(&mut self, about: About) {
        if let Some(project) = &mut self.project {
            project.file.about = about;
            if let Err(why) = project.save() {
                self.message = Some(format!("Couldn't keep who made the game: {why}"));
            }
        }
    }

    /// The Logs and reports page's rows.
    pub(super) fn log_rows(&mut self, ui: &mut Ui) {
        let Some(project) = &self.project else {
            return;
        };
        let was = project.file.logs;
        let mut now = was;
        let new = log::Settings::default();
        fields::section_caps(ui, "Logs and reports");
        if fields::setting_row(
            ui,
            "Write a log",
            "What the game did and printed, in the player's own folder, for them to send you.",
            now.write != new.write,
            |ui| {
                fields::checkbox(ui, "Write a log", &mut now.write);
            },
        ) {
            now.write = new.write;
        }
        if fields::setting_row(
            ui,
            "Kept",
            "The latest few times it was played: older ones go by themselves.",
            now.kept != new.kept,
            |ui| {
                let number = Number::whole(1.0, f64::from(log::MOST_KEPT));
                fields::number_box(ui, "Kept", &mut now.kept, &number, f32::INFINITY);
            },
        ) {
            now.kept = new.kept;
        }
        if fields::setting_row(
            ui,
            "If the game crashes",
            "Says so kindly, and saves a report the player can choose to send. Nothing is ever sent by itself.",
            now.crashes != new.crashes,
            |ui| {
                fields::checkbox(ui, "If the game crashes", &mut now.crashes);
            },
        ) {
            now.crashes = new.crashes;
        }
        let mut open = false;
        fields::setting_row(
            ui,
            "This project's",
            "From playing it in its own window, on the Graphics page.",
            false,
            |ui| open = widgets::plain(ui, "Open the folder").clicked(),
        );
        let folder = self.saves_folder().map(|saves| log::folder(&saves));
        if open && let Some(folder) = folder {
            self.message = if folder.is_dir() {
                crate::code::open_outside(&folder).err()
            } else {
                Some("There are none yet: play the game in its own window first".to_string())
            };
        }
        if now != was
            && let Some(project) = &mut self.project
        {
            now.tidy();
            project.file.logs = now;
            if let Err(why) = project.save() {
                self.message = Some(format!("Couldn't keep the logs' settings: {why}"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::test_window::{Window, click};
    use eframe::egui::Event;

    #[test]
    fn who_made_it_and_the_logs_are_kept() {
        let inside = std::env::temp_dir().join(format!("cas-about-page-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&inside);
        std::fs::create_dir_all(&inside).unwrap();
        let root = crate::project::create(&inside, "Game").unwrap().root;
        let mut editor = Editor::headless();
        editor.open_project(&root).unwrap();
        let mut window = Window::high(1400.0);
        let mut draw = |ui: &mut Ui| {
            editor.about_rows(ui);
            editor.log_rows(ui);
        };
        window.frame(vec![], &mut draw);
        let at = window.find("Studio").center();
        click(&mut window, at, &mut draw);
        window.frame(vec![Event::Text("Small Fox".into())], &mut draw);
        for name in ["Write a log", "Open the folder"] {
            window.frame(vec![], &mut draw);
            let at = window.find(name).center();
            click(&mut window, at, &mut draw);
        }
        let kept = crate::project::open(&root).unwrap().file;
        assert_eq!(kept.about.studio, "Small Fox");
        assert!(!kept.logs.write);
        assert!(editor.message.unwrap().contains("none yet"));
        let _ = std::fs::remove_dir_all(inside);
    }
}
