use std::{collections::HashSet, path::Path, process::Command};

use cosmic_text::{FontSystem, fontdb};

pub(super) fn load(family: &str, weight: u16) -> Option<FontSystem> {
    let mut pattern = String::from(":family=");
    for character in family.chars() {
        if matches!(character, '\\' | ':' | ',' | '-' | '=') {
            pattern.push('\\');
        }
        pattern.push(character);
    }
    let weight = match weight {
        0..=249 => "extralight",
        250..=349 => "light",
        350..=449 => "regular",
        450..=549 => "medium",
        550..=649 => "demibold",
        650..=799 => "bold",
        _ => "black",
    };
    pattern.push_str(":weight=");
    pattern.push_str(weight);
    let output = Command::new("fc-match")
        .args(["--sort", "--format", "%{file}\\n", &pattern])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }

    let files = std::str::from_utf8(&output.stdout).ok()?;
    let mut db = fontdb::Database::new();
    let mut loaded = HashSet::new();
    let mut primary = None;
    // Fontconfig trims fonts with redundant coverage. Keep the rest of the
    // list so a title with a different script or emoji still has fallback.
    for file in files.lines().filter(|file| !file.is_empty()) {
        if loaded.insert(file) && db.load_font_file(Path::new(file)).is_ok() && primary.is_none() {
            primary = db
                .faces()
                .next()
                .and_then(|face| face.families.first())
                .map(|family| family.0.clone());
        }
    }
    let primary = primary?;
    db.set_sans_serif_family(primary.clone());
    db.set_serif_family(primary.clone());
    db.set_monospace_family(primary);
    let locale = ["LC_ALL", "LC_CTYPE", "LANG"]
        .iter()
        .filter_map(|key| std::env::var(key).ok())
        .find(|value| !value.is_empty())
        .map(|value| {
            value
                .split(['.', '@'])
                .next()
                .unwrap_or("")
                .replace('_', "-")
        })
        .filter(|value| value != "C" && value != "POSIX")
        .unwrap_or_else(|| "en-US".to_owned());
    Some(FontSystem::new_with_locale_and_db(locale, db))
}
