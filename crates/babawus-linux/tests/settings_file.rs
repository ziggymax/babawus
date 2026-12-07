//! The settings file on a real file system.

use babawus_core::log::new_run_id;
use babawus_core::ports::fake::RANDOMNESS;
use babawus_core::settings::Settings;
use babawus_linux::RealFs;

fn chosen(code: &str) -> Settings {
    Settings {
        language: Some(code.to_owned()),
    }
}

#[test]
fn saving_works_on_a_real_file_system() {
    let folder = std::env::temp_dir().join(format!("babawus-settings-{}", new_run_id(&RANDOMNESS)));
    let path = folder.join("deep/er/babawus/settings.toml");

    chosen("de").save(&RealFs, &path).unwrap();
    chosen("en").save(&RealFs, &path).unwrap();

    let settings = Settings::load(&RealFs, &path);
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(settings, chosen("en"));
}
