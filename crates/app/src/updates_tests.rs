use super::*;
use updater::Asset;

fn release(build: u64) -> Release {
    let asset = |name: &str| Asset {
        name: name.into(),
        url: format!(
            "https://github.com/{}/releases/{name}",
            branding::UPDATE_REPO
        ),
        size: 10,
    };
    Release {
        build,
        installer: asset(branding::INSTALLER_NAME),
        checksum: asset("cascade-engine-setup.exe.sha256"),
        notes: String::new(),
        published: None,
    }
}

fn updates(skipped: Option<u64>) -> Updates {
    let copy = updater::Copy {
        build: Some(3),
        installed: true,
        folder: std::env::temp_dir(),
    };
    Updates::new(copy, skipped, PendingSlot::default())
}

#[test]
fn a_newer_build_is_offered() {
    let mut u = updates(None);
    u.follow(Status::Available(release(4)));
    assert_eq!(u.state, State::Available(release(4)));
}

#[test]
fn a_skipped_build_is_not_offered_when_opening_but_is_when_asked() {
    let mut u = updates(Some(4));
    u.follow(Status::Available(release(4)));
    assert_eq!(u.state, State::Skipped(4));
    u.asked = true;
    u.follow(Status::Available(release(4)));
    assert_eq!(u.state, State::Available(release(4)));
}

#[test]
fn a_build_newer_than_the_skipped_one_is_offered() {
    let mut u = updates(Some(4));
    u.follow(Status::Available(release(5)));
    assert_eq!(u.state, State::Available(release(5)));
}

#[test]
fn skipping_is_remembered_and_saved_once() {
    let mut u = updates(None);
    u.follow(Status::Available(release(4)));
    u.skip();
    assert_eq!(u.state, State::Skipped(4));
    assert_eq!(u.take_unsaved_skip(), Some(Some(4)));
    assert_eq!(u.take_unsaved_skip(), None);
}

#[test]
fn a_ready_build_installs_when_the_window_closes() {
    let mut u = updates(None);
    let installer = std::env::temp_dir().join(branding::INSTALLER_NAME);
    u.follow(Status::Ready {
        build: 4,
        installer: installer.clone(),
    });
    let pending = u.pending.lock().unwrap().clone();
    assert_eq!(
        pending,
        Some(Pending {
            installer,
            relaunch: false
        })
    );
}

#[test]
fn the_source_is_cas_s_repository() {
    let source = source();
    assert_eq!(source.repo, branding::UPDATE_REPO);
    assert_eq!(source.installer_name, branding::INSTALLER_NAME);
}
