//! Identity on Linux: the machine ID, the computer's name and the boot ID. See "Identifying a computer" in Requirements.md.

use std::path::Path;

use babawus_core::error;
use babawus_core::fs::FileSystem;
use babawus_core::medium::read_file;

pub(crate) const MACHINE_ID_FILE: &str = "/etc/machine-id";
const HOSTNAME_FILE: &str = "/proc/sys/kernel/hostname";
pub(crate) const BOOT_ID_FILE: &str = "/proc/sys/kernel/random/boot_id";

/// The contents of `/etc/machine-id`, read from `system`, the computer's own file system.
/// [`babawus_core::identity::computer_id`] checks them and turns them into the computer ID.
pub fn machine_id(system: &dyn FileSystem) -> error::Result<String> {
    let contents = read_file(system, Path::new(MACHINE_ID_FILE))?;
    Ok(String::from_utf8_lossy(&contents).into_owned())
}

/// The hostname of this computer, read from `system`, the computer's own file system.
pub fn hostname(system: &dyn FileSystem) -> error::Result<String> {
    let contents = read_file(system, Path::new(HOSTNAME_FILE))?;
    Ok(String::from_utf8_lossy(&contents).trim_end().to_owned())
}

/// The ID of the current boot, which changes each time the computer starts, read from `system`,
/// the computer's own file system.
pub fn boot_id(system: &dyn FileSystem) -> error::Result<String> {
    let contents = read_file(system, Path::new(BOOT_ID_FILE))?;
    Ok(String::from_utf8_lossy(&contents).trim_end().to_owned())
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use super::*;
    use babawus_core::fs::fake::FakeFs;

    #[test]
    fn the_hostname_is_read_without_its_line_ending() {
        let fake = FakeFs::new();
        fake.add_file(HOSTNAME_FILE, b"mint\n", SystemTime::UNIX_EPOCH);

        assert_eq!(hostname(&fake).unwrap(), "mint");
    }

    #[test]
    fn this_computer_has_a_hostname() {
        assert!(!hostname(&super::super::RealFs).unwrap().is_empty());
    }

    #[test]
    fn the_boot_id_is_read_without_its_line_ending() {
        let fake = FakeFs::new();
        fake.add_file(
            BOOT_ID_FILE,
            b"0b5c4a2e-1d1f-4e0a-9a51-2f8f0c9d7e61\n",
            SystemTime::UNIX_EPOCH,
        );

        assert_eq!(
            boot_id(&fake).unwrap(),
            "0b5c4a2e-1d1f-4e0a-9a51-2f8f0c9d7e61"
        );
    }
}
