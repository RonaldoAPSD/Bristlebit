// editor/impl_state/script_functions.rs — Help > Script Functions: the script
// reference (docs/bristlebit-scripting-api.md) as a page in the browser.
//
// The reference is built into the program, so it is there wherever Bristlebit
// was put, and always the one for this version (R99). It is written to a file in
// the system's temporary folder, because a browser opens files.
//
// Only what that document uses is understood: headings, code, tables, lists,
// `code` and **bold**.

use super::super::EditorState;
use bristlebit_sim::scripting::LogEntry;
use std::path::{Path, PathBuf};
use std::process::Command;

pub(in crate::editor) const REFERENCE: &str =
    include_str!("../../../../docs/bristlebit-scripting-api.md");

const HEAD: &str = r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8">
<title>Bristlebit script functions</title><style>
body{margin:0 auto;max-width:60em;padding:1.5em;background:#1b1e24;color:#d9dae0;font:16px/1.5 sans-serif}
h1,h2,h3,h4{color:#e8a33d}a{color:#e8a33d}pre,code{font-family:"Cascadia Mono",Consolas,monospace;background:#14171c}
pre{padding:.8em;overflow-x:auto}td{padding:.3em .8em .3em 0;vertical-align:top;border-bottom:1px solid #343a45}
nav a{display:block}nav .h3{padding-left:1.5em}.li{margin:.3em 0 .3em 1.2em}</style></head><body>
"#;

impl EditorState {
    pub(in crate::editor) fn open_script_functions(&mut self) {
        let dir = std::env::temp_dir().join("bristlebit");
        match write_page(&dir).and_then(|page| open_in_browser(&page)) {
            Ok(()) => self.say("The script functions are open in your browser."),
            Err(why) => {
                self.say("The script functions could not be opened. The Console says why.");
                self.console_log.push(LogEntry::error(format!("Script Functions: {why}")));
            }
        }
    }
}

fn write_page(dir: &Path) -> Result<PathBuf, String> {
    let page = dir.join("script-functions.html");
    std::fs::create_dir_all(dir)
        .and_then(|()| std::fs::write(&page, to_html(REFERENCE)))
        .map_err(|e| format!("{} can't be written: {e}", page.display()))?;
    Ok(page)
}

fn open_in_browser(page: &Path) -> Result<(), String> {
    let mut command = if cfg!(target_os = "windows") {
        // The first text after `start` in quotes is a window title.
        let mut c = Command::new("cmd");
        c.args(["/C", "start", ""]);
        c
    } else if cfg!(target_os = "macos") {
        Command::new("open")
    } else {
        Command::new("xdg-open")
    };
    command.arg(page).spawn().map(|_| ()).map_err(|e| format!("no program opened it: {e}"))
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

fn to_html(text: &str) -> String {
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
        let kind = match trimmed {
            "" | "---" => Block::None,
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
                Block::Item => "<p class=\"li\">• ",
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
            Block::Item => words.push_str(&trimmed[2..]),
            Block::Text => {
                words.push_str(trimmed);
                words.push('\n');
            }
            Block::None | Block::Code => {}
        }
    }
    end(&mut body, &mut words, now);
    format!("{HEAD}<nav>{contents}</nav>\n{body}</body></html>\n")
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

/// Text with `code` and **bold** in it. There may be code inside the bold.
fn inline(text: &str) -> String {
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
        let page = write_page(&dir).expect("the page is written");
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
        let html = to_html("## A `b`\ntext **bold** & <x>\n\n- one\n  more\n- two\n\n**a `b`\nc** d\n\n| h | i |\n|---|---|\n| `a|b` | c |\n```rhai\nif a < b {}\n```\n");
        for part in [
            "<h2 id=\"h1\">A <code>b</code></h2>",
            "<p>text <b>bold</b> &amp; &lt;x&gt;",
            "<p class=\"li\">• one more</p>",
            "<p><b>a <code>b</code>\nc</b> d",
            "<tr><td>h</td><td>i</td></tr>",
            "<tr><td><code>a|b</code></td><td>c</td></tr>",
            "<pre>if a &lt; b {}\n</pre>",
        ] {
            assert!(html.contains(part), "{part} is not in {html}");
        }
        assert!(!html.contains("---"));
    }
}
