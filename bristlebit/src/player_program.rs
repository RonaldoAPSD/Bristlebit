// player_program.rs — how the editor knows that a player program fits it.
//
// Export copies `bristlebit-player`, which was built separately. One from another
// version could read the project's files wrongly, or not at all, and nobody would
// notice until somebody plays the game. So the player carries a stamp: a few bytes
// that say what it was built from. The editor reads them in the file. It does not start
// the player for that, so a file that is not one does no harm.

use bristlebit_sim::level::LEVEL_FORMAT_VERSION;
use bristlebit_sim::save::SAVE_FORMAT_VERSION;
use bristlebit_sim::scripting::API_VERSION;

/// What the program is called, without the `.exe` of Windows.
pub const PLAYER_NAME: &str = "bristlebit-player";

/// The file it is in.
pub fn player_file_name() -> String {
    format!("{PLAYER_NAME}{}", std::env::consts::EXE_SUFFIX)
}

/// What a program was built from, as far as a game's files care.
#[derive(Debug, Clone, PartialEq)]
pub struct Build {
    pub version: String,
    pub level_format: u32,
    pub save_format: u32,
    pub script_api: u32,
    /// Built for developers, so its games run slowly.
    pub is_debug: bool,
}

impl Build {
    /// That of the program this runs in.
    pub fn of_this_program() -> Self {
        Build {
            version: env!("CARGO_PKG_VERSION").to_string(),
            level_format: LEVEL_FORMAT_VERSION,
            save_format: SAVE_FORMAT_VERSION,
            script_api: API_VERSION as u32,
            is_debug: cfg!(debug_assertions),
        }
    }

    /// What differs in a way that matters to a game, in words. Empty when they fit.
    pub fn differences(&self, other: &Build) -> Vec<String> {
        let mut found = Vec::new();
        if self.version != other.version {
            found.push(format!("version {} and not {}", self.version, other.version));
        }
        for (what, mine, others) in [
            ("level format", self.level_format, other.level_format),
            ("save format", self.save_format, other.save_format),
            ("script API", self.script_api, other.script_api),
        ] {
            if mine != others {
                found.push(format!("{what} {mine} and not {others}"));
            }
        }
        found
    }
}

/// How a stamp begins and ends. The editor has these words in it as well, because it
/// looks for them, but never with a whole stamp in between.
const START: &[u8; 24] = b"<bristlebit-player-stamp";
const END: &[u8; 8] = b"stamp-->";
/// The longest version that fits, such as `10.12.103-beta.2`.
const VERSION_LEN: usize = 16;
const LEN: usize = START.len() + VERSION_LEN + 4 * 4 + END.len();

/// The stamp of a player built from this code. `bristlebit-player` puts it in its
/// program, and nothing else may.
pub const STAMP: [u8; LEN] = {
    let version = env!("CARGO_PKG_VERSION").as_bytes();
    assert!(version.len() <= VERSION_LEN);
    let stamp = put([0; LEN], 0, START);
    let stamp = put(stamp, START.len(), version);
    let at = START.len() + VERSION_LEN;
    let stamp = put(stamp, at, &LEVEL_FORMAT_VERSION.to_le_bytes());
    let stamp = put(stamp, at + 4, &SAVE_FORMAT_VERSION.to_le_bytes());
    let stamp = put(stamp, at + 8, &(API_VERSION as u32).to_le_bytes());
    let stamp = put(stamp, at + 12, &(cfg!(debug_assertions) as u32).to_le_bytes());
    put(stamp, at + 16, END)
};

/// `bytes` written into `stamp`, while the program is being compiled.
const fn put(mut stamp: [u8; LEN], at: usize, bytes: &[u8]) -> [u8; LEN] {
    let mut n = 0;
    while n < bytes.len() {
        stamp[at + n] = bytes[n];
        n += 1;
    }
    stamp
}

/// Reads the stamp in the bytes of a program. `None` is a file that is no player.
pub fn read_stamp(program: &[u8]) -> Option<Build> {
    program
        .windows(LEN)
        .filter(|w| w[0] == START[0] && w.starts_with(START) && w.ends_with(END))
        .find_map(|stamp| {
            let (version, rest) = stamp[START.len()..].split_at(VERSION_LEN);
            let number =
                |n: usize| Some(u32::from_le_bytes(rest.get(n * 4..n * 4 + 4)?.try_into().ok()?));
            Some(Build {
                version: std::str::from_utf8(version).ok()?.trim_end_matches('\0').to_string(),
                level_format: number(0)?,
                save_format: number(1)?,
                script_api: number(2)?,
                is_debug: number(3)? != 0,
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stamp_in_a_program_says_what_it_was_built_from() {
        let mut program = vec![7u8; 5000];
        assert_eq!(read_stamp(&program), None);
        // The words alone, as they are in the editor.
        program.extend_from_slice(START);
        program.extend_from_slice(END);
        assert_eq!(read_stamp(&program), None);
        program.extend_from_slice(&STAMP);
        assert_eq!(read_stamp(&program), Some(Build::of_this_program()));
        assert_eq!(read_stamp(&program[..program.len() - 1]), None, "cut off");
        assert_eq!(read_stamp(&[]), None);
    }

    #[test]
    fn each_difference_that_matters_is_named() {
        let mine = Build::of_this_program();
        assert!(mine.differences(&mine).is_empty());
        let other = Build { is_debug: !mine.is_debug, ..mine.clone() };
        assert!(other.differences(&mine).is_empty(), "it plays the same, only slower");
        let old = Build {
            version: "0.5.1".to_string(),
            level_format: 10,
            save_format: 3,
            script_api: 9,
            is_debug: false,
        };
        let said = old.differences(&mine).join(", ");
        for what in ["version 0.5.1", "level format 10", "save format 3", "script API 9"] {
            assert!(said.contains(what), "{said}");
        }
    }
}
