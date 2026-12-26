//! The title a thread starts with: the first line of its first message in plain words.
//!
//! An app's message box may write Markdown, and a title is one line of plain text, so the signs are taken off and
//! the words stay. This reads the parts of CommonMark a first line can hold (headings, quotes, lists, emphasis, code, links
//! and images), and leaves everything else as it was written: `2 * 3` and `snake_case` are no formatting.

/// Most characters of the message that are read for its first line, so that no message costs more than a short one.
const MAX_READ_CHARS: usize = 2_000;

/// How deep a link's text is read: an image in a link is the deepest that means anything.
const MAX_DEPTH: u8 = 2;

/// The words of the first line of `text` that has any, without the signs of Markdown, at most `max` characters. The first
/// line as it stands when it is nothing but signs; empty for an empty message.
pub fn first_words(text: &str, max: usize) -> String {
    let end = text.trim_start().char_indices().nth(MAX_READ_CHARS);
    let read = text.trim_start();
    let read = end.map_or(read, |(end, _)| &read[..end]);
    let words = words_of(read).unwrap_or_else(|| {
        let first = read.lines().next().unwrap_or_default();
        one_line(first)
    });
    words
        .chars()
        .take(max)
        .collect::<String>()
        .trim()
        .to_owned()
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn words_of(text: &str) -> Option<String> {
    let mut lines = text.lines().peekable();
    let mut code: Option<&str> = None;
    while let Some(line) = lines.next() {
        if let Some(open) = code {
            if closes(line, open) {
                code = None;
            } else if !line.trim().is_empty() {
                return Some(one_line(line));
            }
            continue;
        }
        if let Some(open) = fence(line) {
            code = Some(open);
            continue;
        }
        if is_rule(line) {
            continue;
        }
        let block = Block::of(line);
        let mut paragraph = block.text.to_owned();
        // What is bold may go on in the next line of the paragraph.
        while let Some(next) = lines.peek().filter(|_| !block.heading) {
            let ends = next.trim().is_empty() || fence(next).is_some() || is_rule(next);
            if ends || Block::of(next).marked {
                break;
            }
            paragraph.push('\n');
            paragraph.push_str(next);
            lines.next();
        }
        let plain = plain(&paragraph.chars().collect::<Vec<_>>(), 0);
        if let Some(words) = plain.lines().map(one_line).find(|l| !l.is_empty()) {
            return Some(words);
        }
    }
    None
}

/// The run of backticks or tildes that opens a block of code.
fn fence(line: &str) -> Option<&str> {
    let line = line.trim_start();
    let sign = line.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let run = line.len() - line.trim_start_matches(sign).len();
    let info = &line[run..];
    (run >= 3 && !(sign == '`' && info.contains('`'))).then(|| &line[..run])
}

fn closes(line: &str, open: &str) -> bool {
    let line = line.trim();
    line.starts_with(open) && line.trim_start_matches(&open[..1]).is_empty()
}

/// `---`, `***` or `___`, spaces between them or not.
fn is_rule(line: &str) -> bool {
    let mut signs = line.chars().filter(|c| !c.is_whitespace());
    let Some(first) = signs.next().filter(|c| matches!(c, '-' | '*' | '_')) else {
        return false;
    };
    let mut more = 0;
    signs.all(|c| {
        more += 1;
        c == first
    }) && more >= 2
}

/// A line without what makes it a heading, a quote or an item of a list.
struct Block<'a> {
    text: &'a str,
    marked: bool,
    heading: bool,
}

impl<'a> Block<'a> {
    fn of(line: &'a str) -> Self {
        let mut block = Block {
            text: line.trim(),
            marked: false,
            heading: false,
        };
        while let Some(rest) = after_marker(block.text) {
            block.text = rest.trim_start();
            block.marked = true;
        }
        if let Some(rest) = after_hashes(block.text) {
            // the signs that may close a heading
            let open = rest.trim_end_matches('#');
            let closed = open.is_empty() || open.ends_with(char::is_whitespace);
            block.text = if closed { open.trim() } else { rest.trim() };
            block.marked = true;
            block.heading = true;
        }
        block
    }
}

/// What follows the sign of a quote or of a list's item, with the box of a task.
fn after_marker(line: &str) -> Option<&str> {
    if let Some(rest) = line.strip_prefix('>') {
        return Some(rest);
    }
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    let rest = if digits == 0 {
        line.strip_prefix(['-', '*', '+'])?
    } else if digits <= 9 {
        line[digits..].strip_prefix(['.', ')'])?
    } else {
        return None;
    };
    let item = spaced(rest)?;
    let task = ["[ ]", "[x]", "[X]"]
        .iter()
        .find_map(|b| item.trim_start().strip_prefix(b))
        .and_then(spaced);
    Some(task.unwrap_or(item))
}

fn after_hashes(line: &str) -> Option<&str> {
    let rest = line.trim_start_matches('#');
    let level = line.len() - rest.len();
    (1..=6).contains(&level).then(|| spaced(rest)).flatten()
}

/// `rest` when a space or nothing separates it from the sign before it.
fn spaced(rest: &str) -> Option<&str> {
    (rest.is_empty() || rest.starts_with(char::is_whitespace)).then_some(rest)
}

/// A piece of a line: words, or a run of a sign that may mark some.
enum Piece {
    Words(String),
    Signs(Signs),
}

struct Signs {
    sign: char,
    count: usize,
    left: usize,
    opens: bool,
    closes: bool,
}

/// `text` without the signs of emphasis, code, links and images.
fn plain(text: &[char], depth: u8) -> String {
    let mut pieces = Vec::new();
    let mut words = String::new();
    let mut at = 0;
    while let Some(&c) = text.get(at) {
        let next = text.get(at + 1).copied();
        let (read, said) = match c {
            // a line may end in a sign that says "break here"
            '\\' if next == Some('\n') => (1, String::new()),
            '\\' if next.is_some_and(|n| n.is_ascii_punctuation()) => {
                (2, next.into_iter().collect())
            }
            '`' => code_at(text, at),
            '!' if next == Some('[') && depth < MAX_DEPTH => {
                link_at(text, at + 1, depth).map_or_else(|| (1, c.into()), |(n, s)| (n + 1, s))
            }
            '[' if depth < MAX_DEPTH => link_at(text, at, depth).unwrap_or_else(|| (1, c.into())),
            '<' => address_at(text, at).unwrap_or_else(|| (1, c.into())),
            '*' | '_' | '~' => {
                let signs = signs_at(text, at);
                at += signs.count;
                pieces.push(Piece::Words(std::mem::take(&mut words)));
                pieces.push(Piece::Signs(signs));
                continue;
            }
            _ => (1, c.into()),
        };
        words.push_str(&said);
        at += read;
    }
    pieces.push(Piece::Words(words));
    pair(&mut pieces);
    pieces
        .into_iter()
        .map(|piece| match piece {
            Piece::Words(words) => words,
            Piece::Signs(s) => String::from(s.sign).repeat(s.left),
        })
        .collect()
}

fn run_of(text: &[char], at: usize) -> usize {
    text[at..].iter().take_while(|c| **c == text[at]).count()
}

/// Code between two runs of as many backticks, as it stands: how much was read, and the code.
fn code_at(text: &[char], at: usize) -> (usize, String) {
    let run = run_of(text, at);
    let mut end = at + run;
    while end < text.len() {
        if text[end] != '`' {
            end += 1;
            continue;
        }
        let closing = run_of(text, end);
        if closing == run {
            let code: String = text[at + run..end].iter().collect();
            return (end + run - at, code.trim_matches(' ').to_owned());
        }
        end += closing;
    }
    (run, "`".repeat(run))
}

/// The end of what the bracket at `at` opens.
fn closing(text: &[char], at: usize, open: char, close: char) -> Option<usize> {
    let mut depth = 0_usize;
    let mut i = at;
    while let Some(&c) = text.get(i) {
        match c {
            '\\' => i += 1,
            _ if c == open => depth += 1,
            _ if c == close => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// The words of `[words](address)`.
fn link_at(text: &[char], at: usize, depth: u8) -> Option<(usize, String)> {
    let words_end = closing(text, at, '[', ']')?;
    if text.get(words_end + 1) != Some(&'(') {
        return None;
    }
    let end = closing(text, words_end + 1, '(', ')')?;
    Some((end + 1 - at, plain(&text[at + 1..words_end], depth + 1)))
}

/// The address of `<https://…>` or `<mailto:…>`.
fn address_at(text: &[char], at: usize) -> Option<(usize, String)> {
    let inner = &text[at + 1..];
    let end = inner.iter().position(|c| c.is_whitespace() || *c == '>')?;
    let address: String = inner[..end].iter().collect();
    let known = ["http://", "https://", "mailto:"];
    let is_address = inner[end] == '>' && known.iter().any(|k| address.starts_with(k));
    is_address.then_some((end + 2, address))
}

/// The run of signs at `at`, and whether it may open or close emphasis: the flanking rules of CommonMark.
fn signs_at(text: &[char], at: usize) -> Signs {
    let (sign, count) = (text[at], run_of(text, at));
    let before = at.checked_sub(1).map(|i| text[i]);
    let after = text.get(at + count).copied();
    let space = |c: Option<char>| c.is_none_or(char::is_whitespace);
    let mark = |c: Option<char>| c.is_some_and(|c| !c.is_alphanumeric() && !c.is_whitespace());
    let left = !space(after) && (!mark(after) || space(before) || mark(before));
    let right = !space(before) && (!mark(before) || space(after) || mark(after));
    let (opens, closes) = match sign {
        '_' => (
            left && (!right || mark(before)),
            right && (!left || mark(after)),
        ),
        // one tilde says "about"
        '~' => (left && count == 2, right && count == 2),
        _ => (left, right),
    };
    Signs {
        sign,
        count,
        left: count,
        opens,
        closes,
    }
}

/// Takes the signs that mark something off both of its ends.
fn pair(pieces: &mut [Piece]) {
    let mut open: Vec<usize> = Vec::new();
    for at in 0..pieces.len() {
        let (before, rest) = pieces.split_at_mut(at);
        let Some(Piece::Signs(close)) = rest.first_mut() else {
            continue;
        };
        while close.closes && close.left > 0 {
            let found = open.iter().rposition(|i| match &before[*i] {
                Piece::Signs(o) => o.sign == close.sign && fits(o, close),
                Piece::Words(_) => false,
            });
            let Some(found) = found else { break };
            // what opened in between marks nothing
            open.truncate(found + 1);
            if let Piece::Signs(o) = &mut before[open[found]] {
                let taken = o.left.min(close.left);
                o.left -= taken;
                close.left -= taken;
                if o.left == 0 {
                    open.pop();
                }
            }
        }
        if close.opens && close.left > 0 {
            open.push(at);
        }
    }
}

/// The "rule of three" of CommonMark: `**a*b**` is one pair, with a star in it.
fn fits(open: &Signs, close: &Signs) -> bool {
    let both = open.closes || close.opens;
    let threes = open.count.is_multiple_of(3) && close.count.is_multiple_of(3);
    !both || !(open.count + close.count).is_multiple_of(3) || threes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(cases: &[(&str, &str)]) {
        for (message, title) in cases {
            assert_eq!(first_words(message, 80), *title, "{message:?}");
        }
    }

    #[test]
    fn the_signs_of_formatting_go_and_the_words_stay() {
        all(&[
            ("**Three days** in Rome", "Three days in Rome"),
            ("*soon* or __now__ or _then_", "soon or now or then"),
            ("***both*** and ~~gone~~", "both and gone"),
            ("**bold with *italic* in it**", "bold with italic in it"),
            ("**a*b**", "a*b"),
            ("# Plan", "Plan"),
            ("### The **big** plan ###", "The big plan"),
            ("- first\n- second", "first"),
            ("* one", "one"),
            ("1. one\n2. two", "one"),
            ("- [ ] buy milk", "buy milk"),
            ("- [x] done", "done"),
            ("> > quoted", "quoted"),
            ("> - **deep**", "deep"),
            ("run `cargo test` now", "run cargo test now"),
            ("`` a`b ``", "a`b"),
            ("`**kept**`", "**kept**"),
            (
                "see [the *docs*](https://example.com/a_(b)) first",
                "see the docs first",
            ),
            ("**[Rome](https://example.com)**", "Rome"),
            ("![a cat](cat.png) what is it?", "a cat what is it?"),
            ("[![logo](a.png)](https://example.com)", "logo"),
            ("<https://example.com/x_y_z>", "https://example.com/x_y_z"),
            ("**Drei Tage**, *größer*", "Drei Tage, größer"),
            ("**三天**的计划", "三天的计划"),
        ]);
    }

    #[test]
    fn the_first_line_with_words_is_taken() {
        all(&[
            ("\n\n  hello  \nworld", "hello"),
            ("---\n\n# Plan", "Plan"),
            (
                "```rust\n\nfn main() { a * b * c }\n```\nwhy?",
                "fn main() { a * b * c }",
            ),
            ("```\n```\nwhy?", "why?"),
            ("#\n\nafter an empty heading", "after an empty heading"),
            ("**two\nlines** of bold", "two"),
            ("broken\\\nhere", "broken"),
            ("Title\n===", "Title"),
        ]);
    }

    #[test]
    fn what_is_no_formatting_stays() {
        all(&[
            ("2 * 3 * 4 = 24", "2 * 3 * 4 = 24"),
            ("fix snake_case_name", "fix snake_case_name"),
            ("**not closed", "**not closed"),
            ("#hashtag and C#", "#hashtag and C#"),
            ("-5 degrees, ~5 to ~10", "-5 degrees, ~5 to ~10"),
            ("3.5 litres", "3.5 litres"),
            ("a[0] and [note] (later)", "a[0] and [note] (later)"),
            ("if a < b > c", "if a < b > c"),
            ("a ` b", "a ` b"),
            (r"\*not bold\* and C:\dir", r"*not bold* and C:\dir"),
            ("[open](never", "[open](never"),
        ]);
    }

    #[test]
    fn a_message_of_signs_alone_keeps_them_and_an_empty_one_has_none() {
        all(&[("***", "***"), ("``` \n```", "```"), ("", ""), (" \n ", "")]);
    }

    #[test]
    fn the_place_suggested_for_a_message_has_plain_words_too() {
        let places = crate::settle("**Three days**\n- eat", &[], &[], &[]);
        assert_eq!(places[0].title, "Three days");
    }

    #[test]
    fn it_is_cut_after_the_signs_are_gone_and_a_long_message_costs_little() {
        assert_eq!(first_words("**é** é", 1), "é");
        assert_eq!(
            first_words(&format!("**{}**", "é".repeat(90)), 80),
            "é".repeat(80)
        );
        for sign in ["[", "*", "`", "_a", "![", "> ", "\\", "(", "[a]("] {
            let long = sign.repeat(200_000);
            assert!(first_words(&long, 80).chars().count() <= 80, "{sign}");
        }
    }
}
