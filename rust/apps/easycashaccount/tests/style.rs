//! Source rules that rustfmt does not check.

use std::{fs, path::Path};

fn check(folder: &Path, problems: &mut Vec<String>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            check(&path, problems);
        } else if path.extension().is_some_and(|e| e == "rs") {
            for (i, line) in fs::read_to_string(&path).unwrap().lines().enumerate() {
                if line.chars().count() > 100 {
                    problems.push(format!("{}:{}: over 100 columns", path.display(), i + 1));
                }
                if !line.is_ascii() {
                    problems.push(format!("{}:{}: not ASCII", path.display(), i + 1));
                }
            }
        }
    }
}

#[test]
fn lines_are_short_and_in_english() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut problems = Vec::new();
    check(&root.join("src"), &mut problems);
    check(&root.join("tests"), &mut problems);
    assert!(problems.is_empty(), "{problems:#?}");
}

fn sources(folder: &Path, text: &mut String) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, text);
        } else {
            text.push_str(&fs::read_to_string(&path).unwrap());
        }
    }
}

#[test]
fn every_text_has_all_languages() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let file = fs::read_to_string(root.join("locales/app.yml")).unwrap();
    let mut group = "";
    let mut keys = Vec::new();
    let mut languages = Vec::new();
    for line in file.lines().skip(1) {
        let indent = line.len() - line.trim_start().len();
        let (name, value) = line.trim().split_once(':').unwrap();
        match indent {
            0 => group = name,
            2 => keys.push(format!("{group}.{name}")),
            _ => {
                assert_ne!(value.trim(), "\"\"", "{keys:?}");
                languages.push(name);
            }
        }
    }
    assert_eq!(languages.len(), keys.len() * 3);
    assert!(languages.chunks(3).all(|c| c == ["en", "zh-TW", "zh-CN"]));

    let mut source = String::new();
    sources(&root.join("src"), &mut source);
    // The space or bracket in front keeps `format!` and the like out.
    let source = source.replace(['(', '\n'], " ");
    for part in source.split(" t! \"").skip(1) {
        let key = part.split('"').next().unwrap();
        assert!(keys.iter().any(|k| k == key), "{key} has no text");
    }
}
