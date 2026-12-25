// editor/projects/names.rs — the folder a project gets for its name: `Lantern
// Run` goes in `lantern_run`, or in `lantern_run_2` if there is one already.
//
// Letters stay what they are, also é and 猫: every system today can have them in
// a name. Everything else becomes `_`, and that leaves none of what Windows
// refuses, such as `?` or a dot at the end.

use std::path::Path;

/// Longer than this and the path of a file inside may be too long for Windows.
const LONGEST: usize = 60;
/// For a name with nothing in it that could be a folder: `!!!`.
const NAMELESS: &str = "project";

/// The folder for a project called `name`, free or not.
pub fn folder_name(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_alphanumeric() {
            // A few letters become two, and the second may be only an accent.
            out.extend(c.to_lowercase().filter(|c| c.is_alphanumeric()));
        } else if !is_accent(c) && !out.is_empty() && !out.ends_with('_') {
            out.push('_');
        }
    }
    let out: String = out.chars().take(LONGEST).collect();
    let out = out.trim_end_matches('_');
    if out.is_empty() {
        NAMELESS.to_string()
    } else if is_a_device(out) {
        format!("{out}_game")
    } else {
        out.to_string()
    }
}

/// An accent that is written after its letter, as some keyboards and macOS do.
fn is_accent(c: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&c)
}

/// The names Windows keeps for itself, with or without anything after a dot.
fn is_a_device(name: &str) -> bool {
    if ["con", "prn", "aux", "nul"].contains(&name) {
        return true;
    }
    let number = name.strip_prefix("com").or_else(|| name.strip_prefix("lpt"));
    number.is_some_and(|n| n.chars().count() == 1 && n.contains(|c| "0123456789¹²³".contains(c)))
}

/// Whether a file or a folder can be called `name` on every system, and stays where
/// it is put: no `..`, no other folder in it, and nothing that Windows refuses.
pub fn is_a_file_name(name: &str) -> bool {
    let bad = |c: char| c.is_control() || "/\\:*?\"<>|".contains(c);
    let stem = name.split('.').next().unwrap_or_default().to_lowercase();
    !name.is_empty()
        && !name.starts_with('.')
        && !name.ends_with(['.', ' '])
        && !name.contains(bad)
        && !is_a_device(&stem)
}

/// The same for a name with folders of the project in front of it: `caves/deep`.
pub fn is_a_path_inside(path: &str) -> bool {
    path.split('/').all(is_a_file_name)
}

/// Whether a project can be made at `folder`: nothing is there, or an empty
/// folder. What cannot be looked into counts as used.
pub fn is_free(folder: &Path) -> bool {
    match std::fs::read_dir(folder) {
        Ok(mut entries) => entries.next().is_none(),
        Err(_) => std::fs::symlink_metadata(folder)
            .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound),
    }
}

/// The folder for a new project, and the one that was wanted if that is used.
#[derive(Debug, Clone, PartialEq)]
pub struct FreeName {
    pub name: String,
    pub used: Option<String>,
}

/// The first free one for `name` in `parent`: with `_2` behind it, or `_3`.
pub fn free_name(parent: &Path, name: &str) -> FreeName {
    let wanted = folder_name(name);
    if is_free(&parent.join(&wanted)) {
        return FreeName { name: wanted, used: None };
    }
    if std::fs::read_dir(parent).is_err() {
        // Nothing in there can be looked at, so no number would help. Making the
        // project will say why.
        return FreeName { name: wanted, used: None };
    }
    let mut numbered = (2..10_000).map(|n| format!("{wanted}_{n}"));
    let free = numbered.find(|name| is_free(&parent.join(name)));
    FreeName { name: free.unwrap_or_else(|| wanted.clone()), used: Some(wanted) }
}

#[cfg(test)]
mod tests {
    use super::super::test_folder;
    use super::*;

    #[test]
    fn r236_a_file_name_never_leads_anywhere_else() {
        for good in ["town", "Town 2", "caves/deep", "Café", "v1.5", "console"] {
            assert!(is_a_path_inside(good), "{good}");
        }
        let bad = ["", "..", "../a", "a/../b", "/a", "a/", "C:/a", "C:a", "a\\b", "nul", "a/CON.x"];
        for bad in bad.into_iter().chain(["a.", "a ", ".hidden", "a?b"]) {
            assert!(!is_a_path_inside(bad), "{bad}");
        }
    }

    #[test]
    fn every_name_becomes_a_folder_that_windows_takes() {
        for (name, folder) in [
            ("Lantern Run", "lantern_run"),
            ("  My -- Game!  ", "my_game"),
            ("The End.", "the_end"),
            ("...", "project"),
            ("!?*", "project"),
            ("CON", "con_game"),
            ("nul", "nul_game"),
            ("Com1", "com1_game"),
            ("LPT²", "lpt²_game"),
            ("Console", "console"),
            ("Com10", "com10"),
            ("Café É", "café_é"),
            // The same é in two parts.
            ("Cafe\u{301}", "cafe"),
            ("猫の冒険", "猫の冒険"),
            ("a/b\\c:d", "a_b_c_d"),
            ("..\\..\\Windows", "windows"),
        ] {
            assert_eq!(folder_name(name), folder, "{name}");
        }
        assert!(folder_name(&"long ".repeat(100)).chars().count() <= LONGEST);
    }

    /// The system itself is asked, not only the list above.
    #[test]
    fn the_folders_can_really_be_made() {
        let dir = test_folder("made");
        for name in ["CON", "aux.", "Café", "...", "LPT1", "COM¹", "a?b", "猫", "x. "] {
            let folder = dir.join(folder_name(name));
            std::fs::create_dir(&folder).unwrap_or_else(|e| panic!("{name}: {e}"));
            std::fs::write(folder.join("project.ron"), "x").unwrap();
            assert!(!is_free(&folder), "{name}");
        }
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 9, "nine different ones");
    }

    #[test]
    fn a_used_name_gets_the_next_free_number() {
        let dir = test_folder("free");
        assert_eq!(free_name(&dir, "Lantern Run").name, "lantern_run");
        assert_eq!(free_name(&dir, "Lantern Run").used, None);
        for used in ["lantern_run", "lantern_run_2"] {
            std::fs::create_dir(dir.join(used)).unwrap();
            assert!(is_free(&dir.join(used)), "an empty folder is free");
            std::fs::write(dir.join(used).join("x"), "").unwrap();
        }
        let free = free_name(&dir, "Lantern Run");
        assert_eq!(free.name, "lantern_run_3");
        assert_eq!(free.used.as_deref(), Some("lantern_run"));
        // A file with that name is in the way too.
        std::fs::write(dir.join("notes"), "").unwrap();
        assert_eq!(free_name(&dir, "Notes").name, "notes_2");
    }
}
