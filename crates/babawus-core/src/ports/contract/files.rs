//! The behaviour that the Files port, [`FileSystem`], promises. A platform runs these on its
//! real file systems; the core runs them on [`FakeFs`](crate::fs::fake::FakeFs).

use std::io::{ErrorKind, Read};
use std::path::Path;
use std::time::{Duration, SystemTime};

use crate::fs::{FileKind, FileSystem};

type Case = (&'static str, fn(&dyn FileSystem, &Path));

/// Modification times are compared with this tolerance, see Requirements.md.
const TOLERANCE: Duration = Duration::from_secs(2);

const CASES: &[Case] = &[
    ("create_write_read", create_write_read),
    ("create_new_refuses_existing", create_new_refuses_existing),
    ("create_new_needs_parent", create_new_needs_parent),
    ("append_adds_to_the_end", append_adds_to_the_end),
    ("append_creates_a_file", append_creates_a_file),
    ("create_dir_refuses_existing", create_dir_refuses_existing),
    ("create_dir_needs_parent", create_dir_needs_parent),
    ("rename_moves_a_file", rename_moves_a_file),
    ("rename_replaces_a_file", rename_replaces_a_file),
    ("rename_moves_a_folder", rename_moves_a_folder),
    ("rename_of_missing_file_fails", rename_of_missing_file_fails),
    (
        "rename_over_full_folder_fails",
        rename_over_full_folder_fails,
    ),
    ("remove_file_removes", remove_file_removes),
    ("remove_file_refuses_a_folder", remove_file_refuses_a_folder),
    ("metadata_of_a_file", metadata_of_a_file),
    ("metadata_of_a_folder", metadata_of_a_folder),
    (
        "metadata_of_missing_file_fails",
        metadata_of_missing_file_fails,
    ),
    ("read_dir_is_sorted_by_bytes", read_dir_is_sorted_by_bytes),
    ("read_dir_of_a_file_fails", read_dir_of_a_file_fails),
    (
        "read_dir_of_missing_folder_fails",
        read_dir_of_missing_folder_fails,
    ),
    ("reading_a_folder_fails", reading_a_folder_fails),
    ("modified_time_is_kept", modified_time_is_kept),
    (
        "modified_time_survives_rename",
        modified_time_survives_rename,
    ),
    ("free_space_is_reported", free_space_is_reported),
    ("sync_medium_succeeds", sync_medium_succeeds),
    (
        "a_missing_file_is_not_a_gone_medium",
        a_missing_file_is_not_a_gone_medium,
    ),
];

/// For file systems that ignore case in names, so exFAT.
const IGNORE_CASE_CASES: &[Case] = &[
    ("lookup_ignores_case", lookup_ignores_case),
    (
        "create_new_refuses_another_case",
        create_new_refuses_another_case,
    ),
    (
        "read_dir_keeps_the_original_case",
        read_dir_keeps_the_original_case,
    ),
    (
        "a_new_file_takes_its_own_case",
        a_new_file_takes_its_own_case,
    ),
    (
        "rename_replaces_in_another_case",
        rename_replaces_in_another_case,
    ),
];

/// For file systems that store permissions, so not exFAT.
const MODE_CASES: &[Case] = &[("set_mode_is_exact", set_mode_is_exact)];

/// Runs the cases every file system must pass, each in a new folder below `root`.
pub fn files(fs: &dyn FileSystem, root: &Path) {
    run(CASES, fs, root);
}

/// Runs the cases for a file system that ignores case in names, as exFAT does.
pub fn files_ignoring_case(fs: &dyn FileSystem, root: &Path) {
    run(IGNORE_CASE_CASES, fs, root);
}

/// Runs the cases for a file system that keeps permissions, as Ext4 does and exFAT doesn't.
pub fn files_with_modes(fs: &dyn FileSystem, root: &Path) {
    run(MODE_CASES, fs, root);
}

fn run(cases: &[Case], fs: &dyn FileSystem, root: &Path) {
    for (name, case) in cases {
        eprintln!("case: {name}");
        let dir = root.join(name);
        fs.create_dir(&dir).unwrap();
        case(fs, &dir);
    }
}

fn write(fs: &dyn FileSystem, path: &Path, data: &[u8]) {
    let mut file = fs.create_new(path).unwrap();
    file.write_all(data).unwrap();
    file.sync().unwrap();
}

fn read(fs: &dyn FileSystem, path: &Path) -> Vec<u8> {
    let mut data = Vec::new();
    fs.open(path).unwrap().read_to_end(&mut data).unwrap();
    data
}

fn error_kind<T>(result: std::io::Result<T>) -> ErrorKind {
    result.err().expect("this must fail").kind()
}

fn create_write_read(fs: &dyn FileSystem, dir: &Path) {
    let path = dir.join("file");

    write(fs, &path, b"content");

    assert_eq!(read(fs, &path), b"content");
}

fn create_new_refuses_existing(fs: &dyn FileSystem, dir: &Path) {
    let path = dir.join("file");
    write(fs, &path, b"content");

    assert_eq!(error_kind(fs.create_new(&path)), ErrorKind::AlreadyExists);

    assert_eq!(read(fs, &path), b"content");
}

fn create_new_needs_parent(fs: &dyn FileSystem, dir: &Path) {
    let path = dir.join("missing/file");

    assert_eq!(error_kind(fs.create_new(&path)), ErrorKind::NotFound);
}

fn append_adds_to_the_end(fs: &dyn FileSystem, dir: &Path) {
    let path = dir.join("log");
    write(fs, &path, b"first");

    let mut file = fs.open_append(&path).unwrap();
    file.write_all(b" second").unwrap();
    file.sync().unwrap();

    assert_eq!(read(fs, &path), b"first second");
}

fn append_creates_a_file(fs: &dyn FileSystem, dir: &Path) {
    let path = dir.join("log");

    let mut file = fs.open_append(&path).unwrap();
    file.write_all(b"first").unwrap();
    file.sync().unwrap();

    assert_eq!(read(fs, &path), b"first");
}

fn create_dir_refuses_existing(fs: &dyn FileSystem, dir: &Path) {
    let path = dir.join("folder");
    fs.create_dir(&path).unwrap();

    assert_eq!(error_kind(fs.create_dir(&path)), ErrorKind::AlreadyExists);
}

fn create_dir_needs_parent(fs: &dyn FileSystem, dir: &Path) {
    let path = dir.join("missing/folder");

    assert_eq!(error_kind(fs.create_dir(&path)), ErrorKind::NotFound);
}

fn rename_moves_a_file(fs: &dyn FileSystem, dir: &Path) {
    let (from, to) = (dir.join("from"), dir.join("to"));
    write(fs, &from, b"content");

    fs.rename(&from, &to).unwrap();

    assert_eq!(read(fs, &to), b"content");
    assert_eq!(error_kind(fs.metadata(&from)), ErrorKind::NotFound);
}

fn rename_replaces_a_file(fs: &dyn FileSystem, dir: &Path) {
    let (from, to) = (dir.join("from"), dir.join("to"));
    write(fs, &from, b"new");
    write(fs, &to, b"old");

    fs.rename(&from, &to).unwrap();

    assert_eq!(read(fs, &to), b"new");
    assert_eq!(fs.read_dir(dir).unwrap(), ["to"]);
}

fn rename_moves_a_folder(fs: &dyn FileSystem, dir: &Path) {
    let (from, to) = (dir.join("from"), dir.join("to"));
    fs.create_dir(&from).unwrap();
    write(fs, &from.join("file"), b"content");

    fs.rename(&from, &to).unwrap();

    assert_eq!(read(fs, &to.join("file")), b"content");
}

fn rename_of_missing_file_fails(fs: &dyn FileSystem, dir: &Path) {
    let result = fs.rename(&dir.join("missing"), &dir.join("to"));

    assert_eq!(error_kind(result), ErrorKind::NotFound);
}

fn rename_over_full_folder_fails(fs: &dyn FileSystem, dir: &Path) {
    let (from, to) = (dir.join("from"), dir.join("to"));
    fs.create_dir(&from).unwrap();
    fs.create_dir(&to).unwrap();
    write(fs, &to.join("file"), b"content");

    assert_eq!(
        error_kind(fs.rename(&from, &to)),
        ErrorKind::DirectoryNotEmpty
    );
}

fn remove_file_removes(fs: &dyn FileSystem, dir: &Path) {
    let path = dir.join("file");
    write(fs, &path, b"content");

    fs.remove_file(&path).unwrap();

    assert_eq!(error_kind(fs.metadata(&path)), ErrorKind::NotFound);
}

fn remove_file_refuses_a_folder(fs: &dyn FileSystem, dir: &Path) {
    let path = dir.join("folder");
    fs.create_dir(&path).unwrap();

    assert_eq!(error_kind(fs.remove_file(&path)), ErrorKind::IsADirectory);
}

fn metadata_of_a_file(fs: &dyn FileSystem, dir: &Path) {
    let path = dir.join("file");
    write(fs, &path, b"content");

    let metadata = fs.metadata(&path).unwrap();

    assert_eq!(metadata.kind, FileKind::File);
    assert_eq!(metadata.len, 7);
    assert_eq!(metadata.device, fs.metadata(dir).unwrap().device);
}

fn metadata_of_a_folder(fs: &dyn FileSystem, dir: &Path) {
    assert_eq!(fs.metadata(dir).unwrap().kind, FileKind::Dir);
}

fn metadata_of_missing_file_fails(fs: &dyn FileSystem, dir: &Path) {
    assert_eq!(
        error_kind(fs.metadata(&dir.join("missing"))),
        ErrorKind::NotFound
    );
}

fn read_dir_is_sorted_by_bytes(fs: &dyn FileSystem, dir: &Path) {
    for name in ["b", "a.txt", "Z", "a"] {
        write(fs, &dir.join(name), b"");
    }

    assert_eq!(fs.read_dir(dir).unwrap(), ["Z", "a", "a.txt", "b"]);
}

fn read_dir_of_a_file_fails(fs: &dyn FileSystem, dir: &Path) {
    let path = dir.join("file");
    write(fs, &path, b"");

    assert_eq!(error_kind(fs.read_dir(&path)), ErrorKind::NotADirectory);
}

fn read_dir_of_missing_folder_fails(fs: &dyn FileSystem, dir: &Path) {
    assert_eq!(
        error_kind(fs.read_dir(&dir.join("missing"))),
        ErrorKind::NotFound
    );
}

fn reading_a_folder_fails(fs: &dyn FileSystem, dir: &Path) {
    let result = fs.open(dir).and_then(|mut file| file.read(&mut [0; 1]));

    assert_eq!(error_kind(result), ErrorKind::IsADirectory);
}

fn assert_close(actual: SystemTime, expected: SystemTime) {
    let difference = actual
        .duration_since(expected)
        .or_else(|_| expected.duration_since(actual))
        .unwrap();
    assert!(difference <= TOLERANCE, "off by {difference:?}");
}

fn test_time() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::new(1_600_000_001, 123_456_789)
}

fn modified_time_is_kept(fs: &dyn FileSystem, dir: &Path) {
    let path = dir.join("file");
    let mut file = fs.create_new(&path).unwrap();
    file.write_all(b"content").unwrap();
    file.set_modified(test_time()).unwrap();
    file.sync().unwrap();
    drop(file);

    assert_close(fs.metadata(&path).unwrap().modified, test_time());
}

fn modified_time_survives_rename(fs: &dyn FileSystem, dir: &Path) {
    let (from, to) = (dir.join("from"), dir.join("to"));
    let mut file = fs.create_new(&from).unwrap();
    file.set_modified(test_time()).unwrap();
    file.sync().unwrap();
    drop(file);

    fs.rename(&from, &to).unwrap();

    assert_close(fs.metadata(&to).unwrap().modified, test_time());
}

fn free_space_is_reported(fs: &dyn FileSystem, dir: &Path) {
    assert!(fs.free_space(dir).unwrap() > 0);
}

fn sync_medium_succeeds(fs: &dyn FileSystem, dir: &Path) {
    write(fs, &dir.join("file"), b"content");

    fs.sync_medium(dir).unwrap();
}

fn a_missing_file_is_not_a_gone_medium(fs: &dyn FileSystem, dir: &Path) {
    let error = fs.metadata(&dir.join("missing")).unwrap_err();

    assert!(!fs.is_medium_gone(&error));
}

fn lookup_ignores_case(fs: &dyn FileSystem, dir: &Path) {
    write(fs, &dir.join("Report.PDF"), b"content");

    assert_eq!(read(fs, &dir.join("report.pdf")), b"content");
    assert_eq!(fs.metadata(&dir.join("REPORT.pdf")).unwrap().len, 7);
}

fn create_new_refuses_another_case(fs: &dyn FileSystem, dir: &Path) {
    write(fs, &dir.join("file"), b"content");

    assert_eq!(
        error_kind(fs.create_new(&dir.join("FILE"))),
        ErrorKind::AlreadyExists
    );
}

fn read_dir_keeps_the_original_case(fs: &dyn FileSystem, dir: &Path) {
    write(fs, &dir.join("MixedCase"), b"content");

    assert_eq!(fs.read_dir(dir).unwrap(), ["MixedCase"]);
}

fn a_new_file_takes_its_own_case(fs: &dyn FileSystem, dir: &Path) {
    let (old, temp) = (dir.join("report"), dir.join("temp"));
    write(fs, &old, b"old");
    write(fs, &temp, b"new");
    fs.remove_file(&old).unwrap();

    fs.rename(&temp, &dir.join("Report")).unwrap();

    assert_eq!(fs.read_dir(dir).unwrap(), ["Report"]);
}

fn rename_replaces_in_another_case(fs: &dyn FileSystem, dir: &Path) {
    let temp = dir.join("temp");
    write(fs, &dir.join("report"), b"old");
    write(fs, &temp, b"new");

    fs.rename(&temp, &dir.join("REPORT")).unwrap();

    assert_eq!(read(fs, &dir.join("report")), b"new");
    assert_eq!(fs.read_dir(dir).unwrap().len(), 1);
}

fn set_mode_is_exact(fs: &dyn FileSystem, dir: &Path) {
    let (file, folder) = (dir.join("file"), dir.join("folder"));
    write(fs, &file, b"content");
    fs.create_dir(&folder).unwrap();

    fs.set_mode(&file, 0o666).unwrap();
    fs.set_mode(&folder, 0o777).unwrap();

    assert_eq!(fs.metadata(&file).unwrap().mode, 0o666);
    assert_eq!(fs.metadata(&folder).unwrap().mode, 0o777);
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::fs::fake::FakeFs;

    #[test]
    fn the_fake_keeps_the_contract() {
        let fake = FakeFs::new();

        files(&fake, Path::new("/"));
        fake.create_dir(Path::new("/modes")).unwrap();
        files_with_modes(&fake, Path::new("/modes"));
    }

    #[test]
    fn the_fake_exfat_keeps_the_contract() {
        let fake = FakeFs::exfat();

        files(&fake, Path::new("/"));
        fake.create_dir(Path::new("/case")).unwrap();
        files_ignoring_case(&fake, Path::new("/case"));
    }
}
