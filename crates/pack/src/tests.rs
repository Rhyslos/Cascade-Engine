use super::*;
use proptest::prelude::*;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("cas-pack-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// Writes a pack of `items` at `path`, places kept from `before`.
pub(crate) fn pack_of(items: &[(&str, &str)], path: &Path, before: Option<&Pack>) -> Made {
    let files = items.iter().map(|(path, words)| {
        let squeeze = (!path.ends_with(".ogg")).then_some(Squeeze::Balanced);
        Ok(Stored::new(path, words.as_bytes().to_vec(), squeeze))
    });
    write(path, files, How::default(), before).unwrap()
}

fn noise(long: usize, seed: u64) -> Vec<u8> {
    let mut x = seed | 1;
    (0..long)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 32) as u8
        })
        .collect()
}

#[test]
fn files_come_back_as_they_went_in_however_it_s_written() {
    let folder = folder("round");
    let music = noise(300_000, 7);
    let words = b"the same words again and again ".repeat(4000);
    for (n, how) in [
        How::default(),
        How {
            key: Some(0x1234_5678_9abc),
            part: 0,
        },
        How {
            key: Some(99),
            part: 70_001,
        },
    ]
    .into_iter()
    .enumerate()
    {
        let path = folder.join(format!("{n}.cpack"));
        let files = [
            Stored::new("music/theme.ogg", music.clone(), None),
            Stored::new("words.txt", words.clone(), Some(Squeeze::Fast)),
            Stored::new("nothing.txt", Vec::new(), Some(Squeeze::Fast)),
            Stored::new("again/theme.ogg", music.clone(), None),
        ];
        let made = write(&path, files.into_iter().map(Ok), how, None).unwrap();
        assert!(
            made.long < 330_000,
            "the same twice is there once: {}",
            made.long
        );
        assert_eq!(made.parts > 1, how.part > 0);
        let pack = Arc::new(Pack::open(&path).unwrap());
        assert_eq!(pack.read("music/theme.ogg").unwrap(), music);
        assert_eq!(pack.read("words.txt").unwrap(), words);
        assert_eq!(pack.read("nothing.txt").unwrap(), b"");
        assert_eq!(pack.paths().len(), 4);
        assert!(pack.room_of("words.txt") < Some(2000));
        assert!(pack.damaged_files().is_empty());
        // Read a little at a time, from anywhere.
        for name in ["music/theme.ogg", "words.txt"] {
            let whole = pack.read(name).unwrap();
            let mut file = pack.open_file(name).unwrap();
            let mut all = Vec::new();
            file.read_to_end(&mut all).unwrap();
            assert_eq!(all, whole);
            file.seek(SeekFrom::End(-1001)).unwrap();
            let mut some = [0; 500];
            file.read_exact(&mut some).unwrap();
            assert_eq!(some, whole[whole.len() - 1001..][..500]);
            assert!(file.seek(SeekFrom::Current(-i64::MAX)).is_err());
        }
        let bytes = std::fs::read(&path).unwrap();
        let is_there = bytes.windows(64).any(|w| w == &music[100..164]);
        assert_eq!(is_there, how.key.is_none(), "locked ones aren't seen");
        assert!(!folder.join(format!("{n}.making")).exists());
    }
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn what_s_the_same_stays_where_it_was() {
    let folder = folder("stays");
    let texts: Vec<String> = (0..40)
        .map(|n| {
            noise(3000, n + 1)
                .iter()
                .map(|b| (b % 90 + 33) as char)
                .collect()
        })
        .collect();
    let names: Vec<String> = (0..40).map(|n| format!("level{n}.clevel")).collect();
    let mut items: Vec<(&str, &str)> = names
        .iter()
        .map(String::as_str)
        .zip(texts.iter().map(String::as_str))
        .collect();
    let first = folder.join("1.cpack");
    assert_eq!(pack_of(&items, &first, None).stayed, 0);
    let was = Pack::open(&first).unwrap();
    // One changed, one gone, one new.
    items[5].1 = "short now";
    items.remove(20);
    items.push(("new.txt", &texts[20]));
    let second = folder.join("2.cpack");
    let made = pack_of(&items, &second, Some(&was));
    assert_eq!(made.stayed, 38);
    let now = Pack::open(&second).unwrap();
    for (path, words) in &items {
        assert_eq!(now.read(path).unwrap(), words.as_bytes(), "{path}");
        let is_same = now.is_same_in(&was, path);
        assert_eq!(is_same, !["level5.clevel", "new.txt"].contains(path));
    }
    let (old, new) = (
        std::fs::read(&first).unwrap(),
        std::fs::read(&second).unwrap(),
    );
    assert!(
        new.len() <= old.len() + 200,
        "gaps are used: {} {}",
        old.len(),
        new.len()
    );
    let blocks = old.chunks(4096).zip(new.chunks(4096));
    let changed = blocks.filter(|(a, b)| a != b).count();
    assert!(
        changed <= 6,
        "most of it is as it was: {changed} blocks changed"
    );
    // Written again with nothing changed, it's the same to the byte.
    let third = folder.join("3.cpack");
    assert_eq!(pack_of(&items, &third, Some(&now)).stayed, items.len());
    assert_eq!(std::fs::read(&third).unwrap(), new);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_damaged_or_short_one_says_so() {
    let folder = folder("damaged");
    let path = folder.join("Farm.cpack");
    let text = String::from_utf8_lossy(&noise(9000, 3)).into_owned();
    pack_of(&[("a.txt", &text), ("b.ogg", "music")], &path, None);
    let whole = std::fs::read(&path).unwrap();
    // A byte of a file: the rest still reads.
    let mut bytes = whole.clone();
    bytes[4096 + 200] ^= 1;
    std::fs::write(&path, &bytes).unwrap();
    let pack = Arc::new(Pack::open(&path).unwrap());
    assert_eq!(pack.read("a.txt").unwrap_err(), "a.txt is damaged");
    assert_eq!(pack.read("b.ogg").unwrap(), b"music");
    assert_eq!(pack.damaged_files(), ["a.txt"]);
    assert!(pack.read("c.txt").unwrap_err().contains("isn't in"));
    // The start or the end of it: nothing does.
    for at in [30, whole.len() - 3] {
        let mut bytes = whole.clone();
        bytes[at] ^= 1;
        std::fs::write(&path, &bytes).unwrap();
        assert!(Pack::open(&path).unwrap_err().contains("damaged"));
    }
    std::fs::write(&path, &whole[..whole.len() - 50]).unwrap();
    assert!(Pack::open(&path).unwrap_err().contains("not all there"));
    std::fs::write(
        &path,
        "something else, long enough to be read as if it were one, and a bit more than that",
    )
    .unwrap();
    assert!(
        Pack::open(&path)
            .unwrap_err()
            .contains("isn't a game's pack")
    );
    std::fs::write(&path, "").unwrap();
    assert!(Pack::open(&path).is_err());
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_program_may_end_with_one_signed_or_not() {
    let folder = folder("program");
    let path = folder.join("Farm.cpack");
    pack_of(&[("a.txt", "hello")], &path, None);
    // As little of a Windows program as says where its signature is.
    let mut program = vec![0; 1001];
    program[..2].copy_from_slice(b"MZ");
    program[0x3c] = 0x80;
    program[0x80..0x84].copy_from_slice(b"PE\0\0");
    program[0x80 + 24..0x80 + 26].copy_from_slice(&0x20b_u16.to_le_bytes());
    let bare = folder.join("bare.exe");
    std::fs::write(&bare, &program).unwrap();
    let game = folder.join("Farm.exe");
    append_to_program(&bare, &path, &game).unwrap();
    assert_eq!(Pack::open(&game).unwrap().read("a.txt").unwrap(), b"hello");
    assert!(Pack::open(&bare).unwrap_err().contains("no game in it"));
    // Signed: what signs it is after all else, on a round place.
    let mut bytes = std::fs::read(&game).unwrap();
    bytes.resize(bytes.len().div_ceil(8) * 8, 0);
    let at = (bytes.len() as u32).to_le_bytes();
    bytes[0x80 + 24 + 112 + 32..][..4].copy_from_slice(&at);
    bytes.extend(noise(3000, 5));
    std::fs::write(&game, &bytes).unwrap();
    assert_eq!(Pack::open(&game).unwrap().read("a.txt").unwrap(), b"hello");
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_missing_part_says_so() {
    let folder = folder("parts");
    let path = folder.join("Farm.cpack");
    let how = How {
        key: None,
        part: 10_000,
    };
    let files = [Stored::new("a.ogg", noise(45_000, 2), None)];
    let made = write(&path, files.into_iter().map(Ok), how, None).unwrap();
    assert_eq!(made.parts, 5);
    assert!(folder.join("Farm.5.cpack").is_file());
    assert_eq!(
        Pack::open(&path).unwrap().read("a.ogg").unwrap().len(),
        45_000
    );
    std::fs::remove_file(part_path(&path, 3)).unwrap();
    assert!(Pack::open(&path).unwrap_err().contains("missing"));
    let _ = std::fs::remove_dir_all(folder);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    #[test]
    fn any_damage_is_an_error_never_a_crash(at in 0usize..6000, with in any::<u8>(), cut in 0usize..6000) {
        let folder = folder(&format!("any-{at}-{with}-{cut}"));
        let path = folder.join("Farm.cpack");
        pack_of(&[("a.txt", "some words"), ("b/c.txt", &"more ".repeat(300))], &path, None);
        let mut bytes = std::fs::read(&path).unwrap();
        let long = bytes.len();
        bytes[at % long] ^= with;
        bytes.truncate(long - cut % 8);
        std::fs::write(&path, &bytes).unwrap();
        if let Ok(pack) = Pack::open(&path) {
            for name in ["a.txt", "b/c.txt"] {
                if let Ok(read) = pack.read(name) {
                    let begins: &[u8] = if name == "a.txt" { b"some" } else { b"more" };
                    prop_assert!(read.starts_with(begins));
                }
            }
        }
        let _ = std::fs::remove_dir_all(folder);
    }
}
