use easycashaccount::{
    settings::{Appearance, Paths, Settings},
    sync::{Config, Method, config::Sftp, secret::Place},
};
use std::fs;

#[test]
fn settings_survive_a_restart_and_damage() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::new(&dir.path().join("data"), &dir.path().join("config"));
    assert_eq!(paths.databases, dir.path().join("data/databases"));
    assert_eq!(
        Settings::load(&paths),
        Settings {
            language: String::new(),
            appearance: Appearance::System,
            keep_adding: true,
            keep_adding_types: true,
            sync: Config::default(),
        }
    );

    let changed = Settings {
        language: "zh-TW".into(),
        appearance: Appearance::Dark,
        keep_adding: false,
        keep_adding_types: true,
        sync: Config {
            method: Method::Sftp,
            sftp: Sftp {
                host: "nas".into(),
                key: Some("/home/me/key".into()),
                ..Default::default()
            },
            secrets: Place::File,
            ..Default::default()
        },
    };
    changed.save(&paths).unwrap();
    assert_eq!(Settings::load(&paths), changed);

    let file = dir.path().join("config/settings.json");
    fs::write(&file, "{").unwrap();
    assert_eq!(Settings::load(&paths), Settings::default());
    fs::write(&file, r#"{"from_a_later_version": 1}"#).unwrap();
    assert_eq!(Settings::load(&paths), Settings::default());
}
