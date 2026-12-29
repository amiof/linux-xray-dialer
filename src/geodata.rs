use std::path::{Path, PathBuf};

pub const FILES: [&str; 2] = ["geoip.dat", "geosite.dat"];

pub fn installed(dir: &Path) -> Vec<PathBuf> {
    let mut releases: Vec<_> = std::fs::read_dir(dir.join("geodata"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|t| t.is_dir()))
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|tag| tag.len() == 12 && tag.bytes().all(|c| c.is_ascii_digit()))
                && FILES.iter().all(|name| path.join(name).is_file())
        })
        .collect();
    releases.sort_unstable();
    releases
}

#[test]
fn only_complete_releases_are_selected() {
    let dir = std::env::temp_dir().join(format!("vivo-geo-{}", std::process::id()));
    let root = dir.join("geodata");
    let previous = root.join("202601011200");
    let new = root.join("202602011200");
    std::fs::create_dir(&dir).unwrap();
    std::fs::create_dir(&root).unwrap();
    for path in [&previous, &new] {
        std::fs::create_dir(path).unwrap();
        std::fs::write(path.join(FILES[0]), b"ip").unwrap();
    }
    std::fs::write(previous.join(FILES[1]), b"site").unwrap();
    assert_eq!(installed(&dir).pop(), Some(previous));
    std::fs::write(new.join(FILES[1]), b"site").unwrap();
    assert_eq!(installed(&dir).pop(), Some(new));
    std::fs::remove_dir_all(dir).unwrap();
}
