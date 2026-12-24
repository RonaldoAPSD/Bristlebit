// editor/script_code.rs — what the words of a script are: for the colours of the
// text, the list of its functions, the search, and the help about a word.
//
// Not Rhai's own reader, on purpose. That one stops at the first mistake, and a
// script that is being typed has one most of the time. This one goes from line to
// line, and a mistake in one leaves the others as they were. What is right and
// what is wrong is said by Rhai (`check_script_syntax`).

/// What a piece of a line is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Plain,
    Keyword,
    /// The name of a function, where it is called or made.
    Call,
    Text,
    Number,
    Comment,
}

/// What a line begins in: a comment and a text between ` can go on from the line
/// before it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Inside {
    #[default]
    Code,
    /// So many `/*` deep: Rhai counts them.
    Comment(u32),
    Text,
}

/// From one character to another, counted from 0, the second not in it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Piece {
    pub from: usize,
    pub to: usize,
    pub kind: Kind,
}

const KEYWORDS: [&str; 26] = [
    "let", "const", "fn", "if", "else", "while", "loop", "for", "in", "return", "break",
    "continue", "true", "false", "import", "as", "export", "switch", "do", "until", "throw", "try",
    "catch", "private", "global", "this",
];

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The pieces of a line, and what the next one begins in. Together they are the
/// whole line.
pub fn pieces(line: &[char], start: Inside) -> (Vec<Piece>, Inside) {
    let mut out: Vec<Piece> = Vec::new();
    let mut inside = start;
    let mut at = 0;
    let is = |n: usize, c: char| line.get(n) == Some(&c);
    while at < line.len() {
        let from = at;
        let kind = match inside {
            Inside::Comment(deep) => {
                let mut deep = deep;
                while at < line.len() && deep > 0 {
                    let step = match (line[at], line.get(at + 1)) {
                        ('*', Some('/')) => {
                            deep -= 1;
                            2
                        }
                        ('/', Some('*')) => {
                            deep += 1;
                            2
                        }
                        _ => 1,
                    };
                    at += step;
                }
                inside = if deep > 0 { Inside::Comment(deep) } else { Inside::Code };
                Kind::Comment
            }
            Inside::Text => {
                while at < line.len() && line[at] != '`' {
                    at += if line[at] == '\\' { 2 } else { 1 };
                }
                if at < line.len() {
                    at += 1; // the ` that ends it
                    inside = Inside::Code;
                }
                Kind::Text
            }
            Inside::Code => match line[at] {
                '/' if is(at + 1, '/') => {
                    at = line.len();
                    Kind::Comment
                }
                '/' if is(at + 1, '*') => {
                    inside = Inside::Comment(1);
                    at += 2;
                    Kind::Comment
                }
                '`' => {
                    inside = Inside::Text;
                    at += 1;
                    Kind::Text
                }
                // These end with their line, whether they are closed or not.
                quote @ ('"' | '\'') => {
                    at += 1;
                    while at < line.len() && line[at] != quote {
                        at += if line[at] == '\\' { 2 } else { 1 };
                    }
                    at += 1;
                    Kind::Text
                }
                c if c.is_ascii_digit() => {
                    // `0..5` is two numbers, and 1.5 is one.
                    while at < line.len()
                        && (is_word(line[at])
                            || line[at] == '.'
                                && line.get(at + 1).is_some_and(char::is_ascii_digit))
                    {
                        at += 1;
                    }
                    Kind::Number
                }
                c if is_word(c) => {
                    while at < line.len() && is_word(line[at]) {
                        at += 1;
                    }
                    let word: String = line[from..at].iter().collect();
                    let next = line[at..].iter().find(|c| !c.is_whitespace());
                    // `path.len()` is Rhai's own, and stays plain.
                    let is_part = from > 0 && line[from - 1] == '.' && !is_after_ctx(line, from);
                    if KEYWORDS.contains(&word.as_str()) {
                        Kind::Keyword
                    } else if next == Some(&'(') && !is_part {
                        Kind::Call
                    } else {
                        Kind::Plain
                    }
                }
                _ => {
                    at += 1;
                    Kind::Plain
                }
            },
        };
        at = at.min(line.len());
        out.push(Piece { from, to: at, kind });
    }
    (out, inside)
}

/// Whether the word that begins at `from` is asked of the engine: `ctx.get_x`.
fn is_after_ctx(line: &[char], from: usize) -> bool {
    from >= 4
        && line[from - 4..from] == ['c', 't', 'x', '.']
        && (from == 4 || !is_word(line[from - 5]))
}

/// What each line begins in.
pub fn starts(buffer: &[String]) -> Vec<Inside> {
    let mut inside = Inside::Code;
    let mut out = Vec::with_capacity(buffer.len());
    for line in buffer {
        out.push(inside);
        inside = pieces(&line.chars().collect::<Vec<_>>(), inside).1;
    }
    out
}

/// The script's own functions: the name of each, and its line from 0.
pub fn functions(buffer: &[String]) -> Vec<(String, usize)> {
    let mut found = Vec::new();
    let mut inside = Inside::Code;
    // Where the comment or text began that is still open.
    let mut open_since = 0;
    let mut at = 0;
    while at < buffer.len() {
        let line: Vec<char> = buffer[at].chars().collect();
        let (parts, next) = pieces(&line, inside);
        for part in parts.iter().filter(|p| p.kind == Kind::Keyword) {
            if line[part.from..part.to] == ['f', 'n'] {
                let name = line[part.to..].iter().skip_while(|c| c.is_whitespace());
                let name: String = name.take_while(|c| is_word(**c)).collect();
                if !name.is_empty() {
                    found.push((name, at));
                }
            }
        }
        if next != Inside::Code && (inside == Inside::Code || parts.len() > 1) {
            open_since = at;
        }
        inside = next;
        at += 1;
        if at == buffer.len() && inside != Inside::Code {
            // It never ends: somebody is typing it. The functions under it are
            // still there, so go on right after the line it began in.
            at = open_since + 1;
            inside = Inside::Code;
        }
    }
    found
}

/// The word at a place in the script, `(character, line)`, if it is code and not a
/// comment, a text or one of the words of the language. The second says whether it
/// is asked of the engine, as in `ctx.get_x`.
pub fn word_at(buffer: &[String], (col, row): (usize, usize)) -> Option<(String, bool)> {
    let line: Vec<char> = buffer.get(row)?.chars().collect();
    let start = starts(&buffer[..=row]).pop()?;
    let parts = pieces(&line, start).0;
    // Right after a word counts as on it: that is where the cursor is while it is
    // typed.
    let word = |p: &&Piece| {
        matches!(p.kind, Kind::Plain | Kind::Call) && is_word(line[p.from]) && p.from <= col
    };
    let part = parts.iter().filter(word).find(|p| col <= p.to)?;
    Some((line[part.from..part.to].iter().collect(), is_after_ctx(&line, part.from)))
}

/// Every place where `find` is: its line, and from which character to which. Only A
/// to Z match their small letters: what does more can change how many bytes a
/// letter takes, and then a place in one text is not one in the other (R208).
pub fn places_of(buffer: &[String], find: &str) -> Vec<(usize, usize, usize)> {
    let find: Vec<char> = find.chars().map(|c| c.to_ascii_lowercase()).collect();
    let mut out = Vec::new();
    if find.is_empty() {
        return out;
    }
    for (row, line) in buffer.iter().enumerate() {
        let line: Vec<char> = line.chars().map(|c| c.to_ascii_lowercase()).collect();
        let mut at = 0;
        while at + find.len() <= line.len() {
            if line[at..at + find.len()] == find[..] {
                out.push((row, at, at + find.len()));
                at += find.len();
            } else {
                at += 1;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.lines().map(str::to_string).collect()
    }

    fn kinds(text: &str) -> Vec<(String, Kind)> {
        let line: Vec<char> = text.chars().collect();
        let parts = pieces(&line, Inside::Code).0;
        let text = |p: &Piece| line[p.from..p.to].iter().collect::<String>();
        parts.iter().filter(|p| text(p) != " ").map(|p| (text(p), p.kind)).collect()
    }

    #[test]
    fn every_word_of_a_line_has_its_kind() {
        use Kind::*;
        let want = |list: &[(&str, Kind)]| -> Vec<(String, Kind)> {
            list.iter().map(|(t, k)| (t.to_string(), *k)).collect()
        };
        assert_eq!(
            kinds(r#"let a = ctx.get_var(id, "h\"p") // x"#),
            want(&[
                ("let", Keyword),
                ("a", Plain),
                ("=", Plain),
                ("ctx", Plain),
                (".", Plain),
                ("get_var", Call),
                ("(", Plain),
                ("id", Plain),
                (",", Plain),
                (r#""h\"p""#, Text),
                (")", Plain),
                ("// x", Comment),
            ])
        );
        assert_eq!(
            kinds("0..5 1.5 path.len() \"open"),
            want(&[
                ("0", Number),
                (".", Plain),
                (".", Plain),
                ("5", Number),
                ("1.5", Number),
                ("path", Plain),
                (".", Plain),
                ("len", Plain),
                ("(", Plain),
                (")", Plain),
                ("\"open", Text),
            ])
        );
    }

    #[test]
    fn comments_and_texts_go_on_over_lines() {
        use Inside::*;
        let of = |text: &str| starts(&lines(text));
        assert_eq!(of("a\n/* b\nc */\nd"), [Code, Code, Comment(1), Code]);
        assert_eq!(of("/* a /* b */\nc */ d\ne"), [Code, Comment(1), Code]);
        assert_eq!(of("let s = `a\nfn no() {`;\nb"), [Code, Text, Code]);
        assert_eq!(of("// a /* b\nc"), [Code, Code]);
        assert_eq!(of("let s = \"/*\";\nb"), [Code, Code], "in a text it means nothing");
        assert_eq!(of("let s = \"open\nb"), [Code, Code], "a \" ends with its line");
    }

    #[test]
    fn the_functions_are_found_with_their_lines() {
        let text = "// fn no() {}\nfn on_turn(id, ctx) {\n}\nlet s = \"fn no()\";\n\
                    private fn say(a) {}\n/* fn no() */ fn last() {}";
        let want = [("on_turn", 1), ("say", 4), ("last", 5)].map(|(n, l)| (n.to_string(), l));
        assert_eq!(functions(&lines(text)), want);
    }

    #[test]
    fn a_mistake_does_not_hide_the_functions_after_it() {
        for broken in ["let a = (;", "}}}", "let s = \"open", "/* open", "let s = `open", "fn ("] {
            let text = format!("fn a() {{}}\n{broken}\nfn b() {{}}\nfn c() {{}}");
            let names: Vec<_> = functions(&lines(&text));
            let want = [("a", 0), ("b", 2), ("c", 3)].map(|(n, l)| (n.to_string(), l));
            assert_eq!(names, want, "{broken}");
        }
        // One that does end is a comment, and what is in it is not a function.
        assert!(functions(&lines("/*\nfn a() {}\n*/")).is_empty());
    }

    #[test]
    fn the_word_the_cursor_is_on() {
        let text = lines("let p = ctx.get_path(a, len); // get_x\nmyctx.get_x(\"get_y\")");
        let at = |col, row| word_at(&text, (col, row)).map(|(w, e)| format!("{w} {e}"));
        assert_eq!(at(12, 0).as_deref(), Some("get_path true"));
        assert_eq!(at(20, 0).as_deref(), Some("get_path true"), "right behind it");
        assert_eq!(at(24, 0).as_deref(), Some("len false"));
        assert_eq!(at(1, 0), None, "a word of the language");
        assert_eq!(at(35, 0), None, "a comment");
        assert_eq!(at(8, 1).as_deref(), Some("get_x false"), "that is not ctx");
        assert_eq!(at(15, 1), None, "a text");
        assert_eq!(at(99, 7), None);
    }

    #[test]
    fn the_search_finds_every_place_once() {
        let text = lines("aXa\naaa \u{130}ax");
        assert_eq!(places_of(&text, "AX"), [(0, 0, 2), (1, 5, 7)]);
        assert_eq!(places_of(&text, "aa"), [(1, 0, 2)], "and not one inside another");
        assert!(places_of(&text, "").is_empty());
    }
}
