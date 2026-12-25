use super::*;
use wgpu::DeviceType::{Cpu, DiscreteGpu, IntegratedGpu, Other};

#[test]
fn compatibility_comes_last_first_or_never_as_asked() {
    let modes = |order: &[Mode], compatibility| {
        let order = order.to_vec();
        Settings {
            order,
            compatibility,
            ..Settings::default()
        }
        .modes()
    };
    assert_eq!(modes(&[], NoCard::IfNeeded), Mode::ALL);
    assert_eq!(modes(&[], NoCard::Never), Mode::ALL[..3]);
    assert_eq!(modes(&[], NoCard::Always), [Mode::Compatibility]);
    let own = [
        Mode::OpenGl,
        Mode::OpenGl,
        Mode::Compatibility,
        Mode::Vulkan,
    ];
    assert_eq!(
        modes(&own, NoCard::IfNeeded),
        [Mode::OpenGl, Mode::Vulkan, Mode::Compatibility]
    );
}

#[test]
fn the_card_is_a_real_one_but_in_compatibility() {
    let kinds = [IntegratedGpu, Cpu, DiscreteGpu];
    let chosen = |card| choose(&kinds, Mode::Vulkan, card);
    assert_eq!(chosen(Card::First), Some(0));
    assert_eq!(chosen(Card::Saving), Some(0));
    assert_eq!(chosen(Card::Fastest), Some(2));
    assert_eq!(choose(&kinds, Mode::Compatibility, Card::Fastest), Some(1));
    assert_eq!(choose(&[Cpu], Mode::DirectX12, Card::First), None);
    // OpenGL often can't tell what kind of card it has.
    assert_eq!(choose(&[Other], Mode::OpenGl, Card::Fastest), Some(0));
}

#[test]
fn the_settings_read_back_and_an_old_file_has_them_as_new() {
    let settings = Settings {
        order: vec![Mode::OpenGl, Mode::DirectX12],
        compatibility: NoCard::Never,
        remember: false,
        card: Card::Fastest,
        recover: false,
        vsync: Vsync::Quick,
        most_frames: 144,
        most_away: 0,
        frames_ahead: 2,
        between_ticks: true,
        biggest_sheet: 4096,
        pictures_kept: 512,
        players_choose: false,
    };
    let text = toml::to_string(&settings).unwrap();
    assert!(text.contains("\"opengl\", \"directx-12\""), "{text}");
    assert_eq!(toml::from_str::<Settings>(&text).unwrap(), settings);
    assert!(toml::from_str::<Settings>("").unwrap().is_new());
    for mode in Mode::ALL {
        assert_eq!(Mode::named(mode.word()), Some(mode));
        let written = toml::Value::try_from(mode).unwrap();
        assert_eq!(written.as_str(), Some(mode.word()));
    }
}

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("cas-graphics-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

#[test]
fn what_failed_is_passed_over_until_its_driver_changes() {
    let at = folder("failed");
    let mut memory = Memory::open(Some(&at));
    memory.trying(Mode::Vulkan, "Card | driver 1");
    memory.failed(Mode::Vulkan);
    let memory = Memory::open(Some(&at));
    assert!(memory.has_failed(Mode::Vulkan, "Card | driver 1"));
    assert!(!memory.has_failed(Mode::Vulkan, "Card | driver 2"));
    assert!(!memory.has_failed(Mode::OpenGl, "Card | driver 1"));
    let _ = std::fs::remove_dir_all(at);
}

#[test]
fn a_mode_that_crashed_the_game_counts_as_failed_and_one_that_worked_doesn_t() {
    let at = folder("crashed");
    Memory::open(Some(&at)).trying(Mode::DirectX12, "Card");
    // The game never got to say how it went.
    let mut memory = Memory::open(Some(&at));
    assert!(memory.has_failed(Mode::DirectX12, "Card"));
    memory.trying(Mode::DirectX12, "Card");
    memory.worked();
    assert!(!Memory::open(Some(&at)).has_failed(Mode::DirectX12, "Card"));
    // One closed before it was seen to work didn't fail.
    let mut memory = Memory::open(Some(&at));
    memory.trying(Mode::DirectX12, "Card");
    memory.never_mind();
    assert!(!Memory::open(Some(&at)).has_failed(Mode::DirectX12, "Card"));
    // A file that can't be read is as none.
    std::fs::write(at.join(FILE), "not = [toml").unwrap();
    assert_eq!(Memory::open(Some(&at)).now, Remembered::default());
    let _ = std::fs::remove_dir_all(at);
}

/// The first mode with something to draw with here, tried.
fn here() -> Option<(Mode, Ready)> {
    let mut memory = Memory::default();
    let found = Mode::ALL
        .into_iter()
        .find_map(|m| Some((m, try_out(m, Card::First, &mut memory, false).ok()?)));
    if found.is_none() {
        eprintln!("nothing here draws: the test didn't run");
    }
    found
}

#[test]
fn the_first_mode_that_draws_is_found_past_those_that_can_t() {
    let Some((mode, first)) = here() else {
        return;
    };
    let mut memory = Memory::default();
    let found = find(&Mode::ALL, Card::First, &mut memory).ok().unwrap();
    assert_eq!((found.mode, found.card), (mode, first.card));
    // One that failed before is passed over while others are left, and
    // tried again when none is.
    memory.failed(mode);
    let again = find(&[mode], Card::First, &mut memory).ok().unwrap();
    assert_eq!(again.mode, mode);
    let none = find(&[], Card::First, &mut memory).err().unwrap();
    assert!(none.contains("no graphics"));
}

#[test]
fn a_lost_card_is_heard_of() {
    let Some((_, ready)) = here() else {
        return;
    };
    let (setup, trouble) = ready.take();
    assert!(!trouble.is_lost());
    setup.device.destroy();
    assert!(trouble.is_lost());
}

#[test]
fn quick_frames_only_where_a_window_can() {
    use wgpu::PresentMode::{AutoNoVsync, AutoVsync, Fifo, Mailbox};
    assert_eq!(Vsync::Quick.of(&[Fifo, Mailbox]), Mailbox);
    assert_eq!(Vsync::Quick.of(&[Fifo]), AutoVsync);
    assert_eq!(Vsync::On.of(&[Fifo, Mailbox]), AutoVsync);
    assert_eq!(Vsync::Off.of(&[Fifo]), AutoNoVsync);
}

#[test]
fn frames_last_at_least_as_long_as_the_limits_say() {
    let lasts = |most_frames, most_away, away| {
        let settings = Settings {
            most_frames,
            most_away,
            ..Settings::default()
        };
        settings.shortest_frame(away).map(|d| d.as_micros())
    };
    assert_eq!(lasts(0, 0, true), None);
    assert_eq!(lasts(0, 20, false), None);
    assert_eq!(lasts(0, 20, true), Some(50_000));
    assert_eq!(lasts(100, 0, true), Some(10_000));
    assert_eq!(
        lasts(100, 200, true),
        Some(10_000),
        "never more than in front"
    );
    assert_eq!(lasts(u32::MAX, 0, false), Some(1_000));
}

#[test]
fn a_player_s_choices_count_over_the_project_s() {
    let own = Settings::default();
    assert_eq!(own.chosen_by(&Window::default()), own);
    let chose = Window {
        vertical_sync: Some(false),
        most_frames: Some(30),
        graphics: "OpenGL".into(),
        ..Window::default()
    };
    let now = own.chosen_by(&chose);
    assert_eq!((now.vsync, now.most_frames), (Vsync::Off, 30));
    let first = own.modes_for(&chose);
    assert_eq!(first[0], Mode::OpenGl);
    assert_eq!(first.len(), 4, "the others are there if it fails");
    // Waiting for the screen keeps the project's own way of it.
    let quick = Settings {
        vsync: Vsync::Quick,
        ..Settings::default()
    };
    let waits = Window {
        vertical_sync: Some(true),
        ..Window::default()
    };
    assert_eq!(quick.chosen_by(&waits).vsync, Vsync::Quick);
    for option in &game::bridge::MODES[1..] {
        assert!(Mode::chosen(option).is_some(), "{option}");
    }
}
