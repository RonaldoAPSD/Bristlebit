// editor/guides.rs — the documents that are read in the browser: the script
// reference (Help > Script Functions) and the tutorials (Learn on the start screen).
//
// Their text is built into the program, so it is there wherever Bristlebit was put,
// and always the one for this version (R99). It is written to a file in the
// system's temporary folder, because a browser opens files. The pictures of the
// tutorials are too big for that. They are shown if they are beside the program
// (`Places::guides`), and left out if not.
//
// Only what those documents use is understood: headings, code, tables, lists,
// links, pictures, `code` and **bold**.

use super::projects::{slashes, system::open_page};
use super::EditorState;
use bristlebit_sim::scripting::LogEntry;
use std::path::{Path, PathBuf};

pub(in crate::editor) const REFERENCE: &str =
    include_str!("../../../docs/bristlebit-scripting-api.md");

/// The tutorials, by the names of their files.
const TUTORIALS: [(&str, &str); 6] = [
    ("README", include_str!("../../../docs/tutorials/README.md")),
    ("first-project", include_str!("../../../docs/tutorials/first-project.md")),
    ("shooter", include_str!("../../../docs/tutorials/shooter.md")),
    ("roguelike", include_str!("../../../docs/tutorials/roguelike.md")),
    ("rpg", include_str!("../../../docs/tutorials/rpg.md")),
    ("tactics", include_str!("../../../docs/tutorials/tactics.md")),
];

/// What Learn offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Guide {
    FirstGame,
    Scripts,
    All,
}

impl Guide {
    pub const ALL: [Guide; 3] = [Guide::FirstGame, Guide::Scripts, Guide::All];

    pub fn name(self) -> &'static str {
        match self {
            Guide::FirstGame => "Make your first game",
            Guide::Scripts => "Writing scripts",
            Guide::All => "All the guides",
        }
    }

    /// Writes its page, and those it leads to, in `dir`. Returns the page.
    /// `pictures` is the folder that has `img/` in it.
    pub fn write(self, dir: &Path, pictures: Option<&Path>) -> Result<PathBuf, String> {
        let page = match self {
            Guide::Scripts => return write_reference(dir),
            Guide::FirstGame => "first-project",
            Guide::All => "README",
        };
        for (name, text) in TUTORIALS {
            let title = text.lines().next().unwrap_or_default().trim_start_matches("# ");
            write_page(dir, name, &to_html(title, text, pictures))?;
        }
        Ok(dir.join(format!("{page}.html")))
    }
}

/// Where the pages go.
pub fn pages_folder() -> PathBuf {
    std::env::temp_dir().join("bristlebit")
}

const STYLE: &str = r#"<style>
body{margin:0 auto;max-width:60em;padding:1.5em;background:#1b1e24;color:#d9dae0;font:16px/1.5 sans-serif}
h1,h2,h3,h4{color:#e8a33d}a{color:#e8a33d}pre,code{font-family:"Cascadia Mono",Consolas,monospace;background:#14171c}
pre{padding:.8em;overflow-x:auto}td{padding:.3em .8em .3em 0;vertical-align:top;border-bottom:1px solid #343a45}
img{max-width:100%}nav a{display:block}nav .h3{padding-left:1.5em}.li{margin:.3em 0 .3em 1.2em}</style></head><body>
"#;

impl EditorState {
    pub(in crate::editor) fn open_script_functions(&mut self) {
        match write_reference(&pages_folder()).and_then(|page| open_page(&page)) {
            Ok(()) => self.say("The script functions are open in your browser."),
            Err(why) => {
                self.say("The script functions could not be opened. The Console says why.");
                self.console_log.push(LogEntry::error(format!("Script Functions: {why}")));
            }
        }
    }
}

fn write_reference(dir: &Path) -> Result<PathBuf, String> {
    let html = to_html("Bristlebit script functions", REFERENCE, None);
    write_page(dir, "script-functions", &html)
}

fn write_page(dir: &Path, name: &str, html: &str) -> Result<PathBuf, String> {
    let page = dir.join(format!("{name}.html"));
    std::fs::create_dir_all(dir)
        .and_then(|()| std::fs::write(&page, html))
        .map_err(|e| format!("{} can't be written: {e}", page.display()))?;
    Ok(page)
}

/// A part of the text that is being collected, line by line.
#[derive(PartialEq, Clone, Copy)]
enum Block {
    None,
    Text,
    Item,
    Table,
    Code,
}

fn to_html(title: &str, text: &str, pictures: Option<&Path>) -> String {
    let (mut body, mut contents) = (String::new(), String::new());
    // The lines of a paragraph, until it ends: **bold** and `code` may go on from
    // one line to the next.
    let mut words = String::new();
    let mut now = Block::None;
    let end = |body: &mut String, words: &mut String, block: Block| {
        body.push_str(&inline(&std::mem::take(words)));
        body.push_str(match block {
            Block::None => "",
            Block::Text | Block::Item => "</p>\n",
            Block::Table => "</table>\n",
            Block::Code => "</pre>\n",
        });
    };
    let mut headings = 0;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            end(&mut body, &mut words, now);
            now = if now == Block::Code { Block::None } else { Block::Code };
            if now == Block::Code {
                body.push_str("<pre>");
            }
            continue;
        }
        if now == Block::Code {
            body.push_str(&escaped(line));
            body.push('\n');
            continue;
        }
        let level = trimmed.chars().take_while(|c| *c == '#').count();
        if (1..=4).contains(&level) && trimmed[level..].starts_with(' ') {
            end(&mut body, &mut words, now);
            now = Block::None;
            headings += 1;
            let title = inline(trimmed[level..].trim());
            body.push_str(&format!("<h{level} id=\"h{headings}\">{title}</h{level}>\n"));
            if (2..=3).contains(&level) {
                contents
                    .push_str(&format!("<a class=\"h{level}\" href=\"#h{headings}\">{title}</a>"));
            }
            continue;
        }
        if let Some((_, file)) = picture(trimmed) {
            end(&mut body, &mut words, now);
            now = Block::None;
            let file = pictures.map(|dir| dir.join(file)).filter(|file| file.is_file());
            if let Some(file) = file {
                body.push_str(&format!("<p><img src=\"{}\"></p>\n", address(&file)));
            }
            continue;
        }
        let number = list_number(trimmed);
        let kind = match trimmed {
            "" | "---" => Block::None,
            _ if number.is_some() => Block::Item,
            t if t.starts_with('|') => Block::Table,
            t if t.starts_with("- ") => Block::Item,
            // The next line of the same paragraph or list item.
            _ if now == Block::Item => {
                words.push(' ');
                words.push_str(trimmed);
                continue;
            }
            _ => Block::Text,
        };
        // Every list item is a paragraph of its own.
        if kind != now || kind == Block::Item {
            end(&mut body, &mut words, now);
            body.push_str(match kind {
                Block::Text => "<p>",
                Block::Item => "<p class=\"li\">",
                Block::Table => "<table>",
                Block::None | Block::Code => "",
            });
            now = kind;
        }
        match kind {
            Block::Table => {
                let cells = cells(trimmed);
                // The line between the heads and the rows.
                if !cells.iter().all(|c| c.chars().all(|c| "-: ".contains(c))) {
                    body.push_str("<tr>");
                    for cell in cells {
                        body.push_str(&format!("<td>{}</td>", inline(cell.trim())));
                    }
                    body.push_str("</tr>\n");
                }
            }
            Block::Item => words.push_str(&match number {
                Some(_) => trimmed.to_string(),
                None => format!("• {}", &trimmed[2..]),
            }),
            Block::Text => {
                words.push_str(trimmed);
                words.push('\n');
            }
            Block::None | Block::Code => {}
        }
    }
    end(&mut body, &mut words, now);
    let title = escaped(title);
    let head = "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\">";
    format!("{head}<title>{title}</title>{STYLE}<nav>{contents}</nav>\n{body}</body></html>\n")
}

/// The 3 of `3. Click it`.
fn list_number(line: &str) -> Option<u32> {
    line.split_once(". ").and_then(|(number, _)| number.parse().ok())
}

/// The words and the file of a line that is a picture: `![words](img/a.png)`.
fn picture(line: &str) -> Option<(&str, &str)> {
    line.strip_prefix("![")?.strip_suffix(')')?.split_once("](")
}

/// A file as a browser names it.
fn address(file: &Path) -> String {
    let mut out = "file:///".to_string();
    for byte in slashes(file).trim_start_matches('/').bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b':' | b'-' | b'_' | b'.' => {
                out.push(byte as char);
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// `text`, which is html already, with its `[words](place)` made into links. One to
/// a file that is not among the pages stays only words.
fn links(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, words, place, after)) = next_link(rest) {
        out.push_str(before);
        let page = place.strip_suffix(".md");
        let page = page.filter(|page| TUTORIALS.iter().any(|(name, _)| name == page));
        match page {
            Some(page) => out.push_str(&format!("<a href=\"{page}.html\">{words}</a>")),
            None if place.starts_with("https://") => {
                out.push_str(&format!("<a href=\"{place}\">{words}</a>"));
            }
            None => out.push_str(words),
        }
        rest = after;
    }
    out + rest
}
fn next_link(text: &str) -> Option<(&str, &str, &str, &str)> {
    let middle = text.find("](")?;
    let start = text[..middle].rfind('[')?;
    let end = middle + text[middle..].find(')')?;
    Some((&text[..start], &text[start + 1..middle], &text[middle + 2..end], &text[end + 1..]))
}

/// The cells of a table row. A `|` inside `code`, or after a `\`, is a letter.
fn cells(row: &str) -> Vec<String> {
    let inner = row.trim().trim_start_matches('|');
    let mut cells = vec![String::new()];
    let (mut in_code, mut after_slash) = (false, false);
    for c in inner.chars() {
        in_code ^= c == '`';
        if c == '|' && !in_code && !after_slash {
            cells.push(String::new());
        } else if let Some(cell) = cells.last_mut() {
            if c == '|' && after_slash {
                cell.pop();
            }
            cell.push(c);
        }
        after_slash = c == '\\';
    }
    // The row ends with a `|`, and nothing comes after it.
    if cells.last().is_some_and(|c| c.trim().is_empty()) {
        cells.pop();
    }
    cells
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Text with links, `code` and **bold** in it. There may be code inside the bold.
fn inline(text: &str) -> String {
    links(&without_links(text))
}
fn without_links(text: &str) -> String {
    let mut out = String::new();
    let mut bold = false;
    for (n, part) in text.split('`').enumerate() {
        if n % 2 == 1 {
            out.push_str(&format!("<code>{}</code>", escaped(part)));
            continue;
        }
        for (n, part) in escaped(part).split("**").enumerate() {
            if n > 0 {
                bold = !bold;
                out.push_str(if bold { "<b>" } else { "</b>" });
            }
            out.push_str(part);
        }
    }
    if bold {
        out.push_str("</b>");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r99_script_functions_opens_a_page_that_is_there() {
        let dir = std::env::temp_dir()
            .join(format!("bristlebit-{}", std::process::id()))
            .join("r99_script_functions");
        let page = write_reference(&dir).expect("the page is written");
        let html = std::fs::read_to_string(&page).expect("and is there to open");
        for function in ["get_path", "set_sprite", "on_update"] {
            assert!(html.contains(function), "{function}");
        }
        for tag in ["pre", "p", "table", "tr", "td", "b", "code"] {
            let opened = html.matches(&format!("<{tag}>")).count()
                + html.matches(&format!("<{tag} ")).count();
            assert_eq!(opened, html.matches(&format!("</{tag}>")).count(), "{tag}");
        }
        // Bold that never ends would make the rest of a paragraph bold.
        let longest = html.split("<b>").skip(1).filter_map(|b| b.split("</b>").next());
        assert!(longest.map(str::len).max().unwrap_or(0) < 400);
    }

    #[test]
    fn the_marks_of_the_document_become_html() {
        let html = to_html("T", "## A `b`\ntext **bold** & <x>\n\n- one\n  more\n- two\n\n**a `b`\nc** d\n\n| h | i |\n|---|---|\n| `a|b` | c |\n```rhai\nif a < b {}\n```\n3. go to\n   [it](rpg.md) or [no](x.md)\n", None);
        for part in [
            "<h2 id=\"h1\">A <code>b</code></h2>",
            "<p>text <b>bold</b> &amp; &lt;x&gt;",
            "<p class=\"li\">• one more</p>",
            "<p><b>a <code>b</code>\nc</b> d",
            "<tr><td>h</td><td>i</td></tr>",
            "<tr><td><code>a|b</code></td><td>c</td></tr>",
            "<pre>if a &lt; b {}\n</pre>",
            "<p class=\"li\">3. go to <a href=\"rpg.html\">it</a> or no</p>",
        ] {
            assert!(html.contains(part), "{part} is not in {html}");
        }
        assert!(!html.contains("---"));
    }
    /// Every tutorial is a page, its links lead to pages that are there, and its
    /// pictures are shown when they can be found.
    #[test]
    fn learn_opens_the_guides_that_exist() {
        let dir = std::env::temp_dir()
            .join(format!("bristlebit-{}", std::process::id()))
            .join("learn guides");
        let docs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/tutorials");
        for guide in Guide::ALL {
            let page = guide.write(&dir, Some(&docs)).expect("its page is written");
            assert!(page.is_file(), "{}", guide.name());
        }
        for (name, _) in TUTORIALS {
            let html = std::fs::read_to_string(dir.join(format!("{name}.html"))).unwrap();
            for link in html.split("<a href=\"").skip(1).filter_map(|l| l.split('"').next()) {
                let is_there = !link.ends_with(".html") || dir.join(link).is_file();
                assert!(is_there, "{name} leads to {link}");
            }
            assert!(!html.contains("]("), "{name} has a link left that is no link");
            assert_eq!(html.contains("<img"), name != "README", "{name}");
        }
        // Without the pictures the words are still there.
        let page = Guide::FirstGame.write(&dir, None).unwrap();
        assert!(!std::fs::read_to_string(page).unwrap().contains("<img"));
        assert_eq!(address(Path::new("/a b/ü#.png")), "file:///a%20b/%C3%BC%23.png");
    }
}
