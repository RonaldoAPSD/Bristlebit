// editor/script_help.rs — what the script reference says about a function, for
// the Inspector beside a script.
//
// ONE lookup, from a name to its text. It reads docs/bristlebit-scripting-api.md,
// which is built into the program (`REFERENCE`). Step 3-1 describes each function
// in one place and replaces this file (docs/design.md, "Pages").
//
// The document is written for people, so this takes only what it can be sure of:
//
//   - Only section 3, "The live surface": the rest is history and plans.
//   - Only paragraphs and list items that BEGIN with a call in `code`.
//   - Several calls in one paragraph each get the part that follows them, as in
//     `set_camera_target(id)` follows ...; `clear_camera_target()` returns ...
//
// So a function never shows the text of another one. When there is no text about
// it, there is none.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use super::impl_state::REFERENCE;

/// One way to call it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Way {
    /// What to give it, as the reference names it: `x1`, `mask`.
    pub inputs: Vec<String>,
    /// What comes back. Empty when the reference does not say.
    pub gives: String,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Help {
    pub ways: Vec<Way>,
    pub text: Vec<String>,
}

/// What the reference says about the engine's function `name`.
pub fn help_for(name: &str) -> Option<&'static Help> {
    static ALL: OnceLock<BTreeMap<String, Help>> = OnceLock::new();
    ALL.get_or_init(|| read(REFERENCE)).get(name)
}

fn read(reference: &str) -> BTreeMap<String, Help> {
    let mut all = BTreeMap::new();
    let mut words = String::new();
    let (mut in_section, mut in_code) = (false, false);
    // One line more, to end the last paragraph.
    for line in reference.lines().chain([""]) {
        let line = line.trim();
        in_code ^= line.starts_with("```");
        if line.starts_with("## ") {
            in_section = line.starts_with("## 3.");
        }
        // Quotes tell how something came to be, and tables compare.
        let is_other = in_code || line.starts_with("```") || line.starts_with(['#', '>', '|']);
        if line.is_empty() || line.starts_with("- ") || is_other {
            read_paragraph(&std::mem::take(&mut words), &mut all);
        }
        if in_section && !is_other {
            words.push_str(line.strip_prefix("- ").unwrap_or(line));
            words.push(' ');
        }
    }
    all
}

/// A call at `at`: its name, its inputs, and where it ends. `text` begins with the
/// ` there.
fn call_at(text: &str) -> Option<(String, Vec<String>, usize)> {
    let code = text.strip_prefix('`')?;
    let end = code.find('`')?;
    let code = &code[..end];
    let name_end = code.find('(')?;
    let name = &code[..name_end];
    let good = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
    if name.is_empty()
        || !name.starts_with(|c: char| c.is_ascii_lowercase())
        || !name.chars().all(good)
    {
        return None;
    }
    let inputs = split_inputs(code[name_end + 1..].strip_suffix(')')?);
    Some((name.to_string(), inputs, end + 2))
}

/// `a, [x, y], b` has three.
fn split_inputs(text: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut deep = 0;
    for c in text.chars() {
        match c {
            '[' | '{' | '(' => deep += 1,
            ']' | '}' | ')' => deep -= 1,
            _ => {}
        }
        if c == ',' && deep == 0 {
            out.push(String::new());
        } else if let Some(last) = out.last_mut() {
            last.push(c);
        }
    }
    out.iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

fn read_paragraph(words: &str, all: &mut BTreeMap<String, Help>) {
    // `Mouse: `, `**Sprites** (Step 9-7): ` and the like before a list of calls.
    let first = words.find('`').unwrap_or(0);
    let lead = words[..first].trim_end();
    if !(lead.is_empty() || lead.ends_with(':') && words.contains(" · ")) {
        return;
    }
    let words = &words[first..];

    // Where each call begins that something is said about, how it is joined to the
    // one before it, and where what is said begins.
    let mut calls: Vec<(usize, &str, String, Vec<String>, usize)> = Vec::new();
    for (at, _) in words.match_indices('`') {
        let join = [" · ", " / ", "; ", ". "].into_iter().find(|j| words[..at].ends_with(j));
        let join = if at == 0 { "" } else { join.unwrap_or("no") };
        let is_inside = calls.last().is_some_and(|c| at < c.4);
        if join == "no" || is_inside {
            continue;
        }
        let Some((name, inputs, long)) = call_at(&words[at..]) else {
            if at == 0 {
                return; // it is about something else
            }
            continue;
        };
        calls.push((at, join, name, inputs, at + long));
    }

    let ends: Vec<usize> =
        calls.iter().skip(1).map(|c| c.0 - c.1.len()).chain([words.len()]).collect();
    // From the last one to the first: calls with a / between them share the text
    // after the last, and so does a list that ends in a dash.
    let mut shared: Option<String> = None;
    let mut found = Vec::new();
    for ((_, join, name, inputs, from), to) in calls.into_iter().zip(ends).rev() {
        let said = words[from..to.max(from)].trim();
        let (gives, text) = split_gives(said);
        let is_for_all = text.starts_with('—');
        let text = tidy(text);
        let mine = if text.is_empty() { shared.clone().unwrap_or_default() } else { text.clone() };
        shared = match join {
            " / " => Some(mine.clone()),
            " · " if is_for_all || shared.is_some() && text.is_empty() => Some(mine.clone()),
            _ => None,
        };
        // `act()` in the middle of a sentence only names it.
        let is_named = matches!(join, "; " | ". ") && inputs.is_empty();
        found.push((name, Way { inputs, gives: tidy_code(gives) }, mine, is_named));
    }
    for (name, way, text, is_named) in found.into_iter().rev() {
        let help: &mut Help = all.entry(name).or_default();
        if let Some(known) = help.ways.iter_mut().find(|w| w.inputs == way.inputs) {
            if known.gives.is_empty() {
                known.gives = way.gives;
            }
        } else if !is_named || help.ways.is_empty() {
            help.ways.push(way);
        }
        if !text.is_empty() && !help.text.contains(&text) {
            help.text.push(text);
        }
    }
}

/// `→ [x,y] or []. The rest.`: what it gives, and the rest.
fn split_gives(said: &str) -> (&str, &str) {
    // `get_mouse_x()` (cells)
    if let Some(unit) = said.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
        if unit.chars().all(|c| c.is_ascii_lowercase()) {
            return (unit, "");
        }
    }
    let Some(gives) = said.strip_prefix('→') else { return ("", said) };
    let mut in_code = false;
    for (at, c) in gives.char_indices() {
        in_code ^= c == '`';
        let rest = &gives[at..];
        let goes_on = [", `", ", or ", " (`"].iter().any(|part| rest.starts_with(part));
        let ends = [" —", " (", ". ", ", ", ": "].iter().any(|part| rest.starts_with(part));
        if !in_code && ends && !goes_on {
            return (&gives[..at], rest.trim_start_matches([' ', '.', ',', ':']));
        }
    }
    (gives, "")
}

fn tidy_code(text: &str) -> String {
    text.replace(['`', '*'], "").trim().trim_end_matches('.').to_string()
}

/// Without the marks of the document, and without the steps and files in brackets
/// that say when something came.
fn tidy(text: &str) -> String {
    let mut plain = text.replace("**", "").replace("\\*", "*").replace('`', "");
    // The tests are not in what a user of the program has.
    if let Some(from) = plain.find("See bristlebit/tests/") {
        plain.truncate(from);
    }
    for mark in ["(Step ", "(step ", "(since step ", "(R1", "(D1", "(docs/"] {
        while let Some(from) = plain.find(mark) {
            let Some(long) = plain[from..].find(')') else { break };
            plain.replace_range(from..=from + long, "");
        }
    }
    let words: Vec<&str> = plain.split_whitespace().collect();
    let plain = words.join(" ").replace(" ,", ",").replace(" .", ".").replace(" ;", ";");
    let plain = plain.trim_matches(|c: char| " —:;,.".contains(c));
    let plain = plain.strip_prefix('(').and_then(|p| p.strip_suffix(')')).unwrap_or(plain);
    let mut letters = plain.chars();
    match letters.next() {
        Some(first) => {
            let end = if plain.ends_with(['?', '!']) { "" } else { "." };
            format!("{}{}{end}", first.to_uppercase(), letters.as_str())
        }
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(name: &str) -> &'static [String] {
        &help_for(name).unwrap_or_else(|| panic!("nothing about {name}")).text
    }

    #[test]
    fn a_function_has_what_the_reference_says_about_it() {
        let help = help_for("get_path").unwrap();
        let inputs: Vec<String> = help.ways.iter().map(|w| w.inputs.join(" ")).collect();
        assert_eq!(inputs, ["x1 y1 x2 y2 mask", "x1 y1 x2 y2 mask diagonal"]);
        assert_eq!(help.ways[0].gives, "[[x,y],…]");
        assert!(help.text[0].starts_with("A* on the integer grid, 4-directional"), "{help:?}");
        // The steps in brackets are for whoever builds the engine.
        assert_eq!(help_for("is_tilemap").unwrap().ways[0].gives, "bool");
        assert!(texts("is_tilemap")[0].starts_with("True for the tilemap entity"));
        assert_eq!(help_for("get_angle_to").unwrap().ways[0].gives, "radians");
        assert_eq!(help_for("command_action").unwrap().ways[0].gives.split(',').count(), 2);
    }

    #[test]
    fn a_function_never_has_the_text_of_another() {
        // Three in one item of a list, each with its own part of the sentence.
        assert!(texts("set_camera_target")[0].starts_with("Follows an entity"));
        assert_eq!(
            texts("clear_camera_target"),
            ["Returns to following the level's camera-follow actor."]
        );
        // Named in a list, and nothing is said about them.
        for name in ["get_x", "set_velocity", "find_by_tag", "set_global"] {
            assert!(texts(name).is_empty(), "{name}: {:?}", texts(name));
        }
        // Two that share a line share what it says.
        assert_eq!(texts("get_level_width"), texts("get_level_height"));
    }

    #[test]
    fn what_is_no_function_has_no_help() {
        for name in ["", "attack", "false", "action", "opts", "on_turn", "len", "trigger_turn"] {
            assert_eq!(help_for(name), None, "{name}");
        }
    }

    /// Nothing in the document may give a text that ends in the middle, or with
    /// its marks still in it.
    #[test]
    fn every_text_can_be_read() {
        let all = read(REFERENCE);
        assert!(all.len() > 190, "{}", all.len());
        for (name, help) in &all {
            assert!(!help.ways.is_empty(), "{name}");
            for text in help.text.iter().chain(help.ways.iter().map(|w| &w.gives)) {
                let marks = ["**", "`", "\\", "(Step", "Phase ", "bristlebit/tests"];
                assert!(!marks.iter().any(|m| text.contains(m)), "{name}: {text}");
            }
        }
    }
}
