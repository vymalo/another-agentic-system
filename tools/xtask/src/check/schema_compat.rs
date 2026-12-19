//! An incompatible change to the chat API's schemas or to the AG-UI goldens needs a version note
//! (owner decision of 2026-12-19, roadmap/r1-more.md).
//!
//! Incompatible, in the schemas under `orchestrator/schema/` (`chat.cstack`, its parts and imports,
//! and `public.cstack`, read as one set of declarations so that moving a declaration between files
//! is no change):
//! - a procedure that is gone (a rename is a removal plus an addition);
//! - an argument that is gone, that is new and required, or whose type changed;
//! - an argument or field that went from optional to required;
//! - a field that is gone, or whose type changed (a required field made optional included);
//! - a procedure's output type that changed;
//! - a type or an enum that is gone, or an enum member that is gone.
//!
//! Incompatible, in the AG-UI goldens (`docs/api/examples/agui/*.agui.json`, read together): an
//! event kind (`type`) or a field path of a kind that the base's goldens held and the head's do
//! not, or a field whose JSON type is no longer one the base held. Values are not compared.
//!
//! Everything else is an addition and passes. A version note lets an incompatible change pass:
//! a `BREAKING CHANGE:` footer in a commit of the change, or a `!` in the PR title or in the type
//! of a commit subject (`feat!: ...`), which release-please reads too.
//!
//! `check schema-compat <base-ref> [--title <PR title>]` (CI: `origin/<base branch>`). It compares
//! the working tree with the merge base of the ref and HEAD.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, bail};

use crate::util::{Cmd, root};

pub const SCHEMA_DIR: &str = "orchestrator/schema";
pub const GOLDEN_DIR: &str = "docs/api/examples/agui";

// ---------------------------------------------------------------- the schema

#[derive(Debug, Default, PartialEq)]
pub struct Schema {
    procs: BTreeMap<String, Proc>,
    types: BTreeMap<String, BTreeMap<String, String>>,
    enums: BTreeMap<String, BTreeSet<String>>,
}

#[derive(Debug, PartialEq)]
struct Proc {
    args: Vec<(String, String)>,
    output: String,
}

/// Splits `a: T, b: Map<K, V>?` at the commas outside `<>` and `()`.
fn split_args(list: &str) -> Vec<String> {
    let (mut out, mut depth, mut cur) = (Vec::new(), 0i32, String::new());
    for c in list.chars() {
        match c {
            '<' | '(' => depth += 1,
            '>' | ')' => depth -= 1,
            ',' if depth == 0 => {
                out.push(std::mem::take(&mut cur));
                continue;
            }
            _ => {}
        }
        cur.push(c);
    }
    out.push(cur);
    out.into_iter()
        .map(|a| a.trim().to_string())
        .filter(|a| !a.is_empty())
        .collect()
}

fn squash(t: &str) -> String {
    t.split_whitespace().collect()
}

/// `procedure name(args): Out` or `mutation procedure name(args): Out`. Anything else that starts
/// like one is an error, so a grammar change cannot slip past as "not a procedure".
fn parse_proc(line: &str) -> Result<(String, Proc), String> {
    let rest = line.strip_prefix("mutation ").unwrap_or(line);
    let rest = rest
        .strip_prefix("procedure ")
        .ok_or_else(|| format!("not a procedure: {line}"))?;
    let open = rest.find('(').ok_or_else(|| format!("no '(' in: {line}"))?;
    let name = rest[..open].trim().to_string();
    let (mut depth, mut close) = (0i32, None);
    for (i, c) in rest.char_indices().skip(open) {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(i);
                    break;
                }
            }
            _ => {}
        }
    }
    let close = close.ok_or_else(|| format!("unbalanced '(' in: {line}"))?;
    let output = rest[close + 1..]
        .trim()
        .strip_prefix(':')
        .ok_or_else(|| format!("no ': <output>' in: {line}"))?;
    let mut args = Vec::new();
    for a in split_args(&rest[open + 1..close]) {
        let (n, t) = a
            .split_once(':')
            .ok_or_else(|| format!("argument without ': <type>' in: {line}"))?;
        args.push((n.trim().to_string(), squash(t)));
    }
    Ok((
        name,
        Proc {
            args,
            output: squash(output),
        },
    ))
}

/// Reads the schema files (name, text). The grammar is the subset the repository uses: top-level
/// `type`, `enum` and `procedure` declarations, `import` and `part` lines, and blocks of other
/// kinds (`datasource`, `auth`, `transport`) that are skipped. A line outside it is an error.
pub fn parse(files: &[(String, String)]) -> Result<Schema, String> {
    let mut s = Schema::default();
    for (file, text) in files {
        // Block: None at top level, else (is it a type or enum, its name).
        let mut block: Option<(&str, String)> = None;
        let mut skipping = false;
        for (n, raw) in text.lines().enumerate() {
            let at = |m: String| format!("{file}:{}: {m}", n + 1);
            let line = raw.split("//").next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            if skipping {
                skipping = line != "}";
                continue;
            }
            if let Some((kind, name)) = &block {
                if line == "}" {
                    block = None;
                } else if line.starts_with('@') {
                } else if *kind == "type" {
                    let (f, t) = line
                        .split_once(char::is_whitespace)
                        .ok_or_else(|| at(format!("field without a type: {line}")))?;
                    s.types
                        .get_mut(name)
                        .expect("inserted when the block opened")
                        .insert(f.to_string(), squash(t));
                } else {
                    s.enums
                        .get_mut(name)
                        .expect("inserted when the block opened")
                        .insert(line.to_string());
                }
                continue;
            }
            if line.starts_with('@') {
                continue; // an attribute of the procedure above
            }
            let head = line.split_whitespace().next().unwrap_or("");
            match head {
                "type" | "enum" => {
                    let name = line
                        .split_whitespace()
                        .nth(1)
                        .ok_or_else(|| at(format!("no name: {line}")))?
                        .trim_end_matches('{')
                        .to_string();
                    if !line.ends_with('{') {
                        return Err(at(format!("expected '{{' at the end of: {line}")));
                    }
                    let kind = if head == "type" { "type" } else { "enum" };
                    if kind == "type" {
                        s.types.entry(name.clone()).or_default();
                    } else {
                        s.enums.entry(name.clone()).or_default();
                    }
                    block = Some((kind, name));
                }
                "procedure" | "mutation" => {
                    let (name, p) = parse_proc(line).map_err(at)?;
                    s.procs.insert(name, p);
                }
                "import" | "part" | "transport" => {}
                _ if line.ends_with('{') => skipping = true,
                _ => return Err(at(format!("a line the guard does not read: {line}"))),
            }
        }
        if block.is_some() || skipping {
            return Err(format!("{file}: a block is not closed"));
        }
    }
    Ok(s)
}

/// One side of `T` / `T?`: the type without its optional mark, and whether it had one.
fn optional(t: &str) -> (&str, bool) {
    t.strip_suffix('?').map_or((t, false), |b| (b, true))
}

pub fn schema_breaks(old: &Schema, new: &Schema) -> Vec<String> {
    let mut out = Vec::new();
    for (name, o) in &old.procs {
        let Some(n) = new.procs.get(name) else {
            out.push(format!("procedure {name} is removed or renamed"));
            continue;
        };
        for (arg, ot) in &o.args {
            match n.args.iter().find(|(a, _)| a == arg) {
                None => out.push(format!(
                    "procedure {name}: argument {arg} is removed or renamed"
                )),
                Some((_, nt)) if nt == ot => {}
                Some((_, nt)) => {
                    let ((ob, oo), (nb, no)) = (optional(ot), optional(nt));
                    if ob == nb && oo && !no {
                        out.push(format!(
                            "procedure {name}: argument {arg} is now required ({ot} -> {nt})"
                        ));
                    } else if ob == nb && !oo && no {
                        // required -> optional: every old caller still sends it.
                    } else {
                        out.push(format!(
                            "procedure {name}: argument {arg} changed type ({ot} -> {nt})"
                        ));
                    }
                }
            }
        }
        for (arg, nt) in &n.args {
            if !o.args.iter().any(|(a, _)| a == arg) && !optional(nt).1 {
                out.push(format!(
                    "procedure {name}: new argument {arg} is required ({nt})"
                ));
            }
        }
        if o.output != n.output {
            out.push(format!(
                "procedure {name}: output changed ({} -> {})",
                o.output, n.output
            ));
        }
    }
    for (name, o) in &old.types {
        let Some(n) = new.types.get(name) else {
            out.push(format!("type {name} is removed or renamed"));
            continue;
        };
        for (f, ot) in o {
            match n.get(f) {
                None => out.push(format!("type {name}: field {f} is removed or renamed")),
                Some(nt) if nt == ot => {}
                Some(nt) => {
                    let ((ob, oo), (nb, no)) = (optional(ot), optional(nt));
                    if ob == nb && oo && !no {
                        out.push(format!(
                            "type {name}: field {f} is now required ({ot} -> {nt})"
                        ));
                    } else {
                        out.push(format!(
                            "type {name}: field {f} changed type ({ot} -> {nt})"
                        ));
                    }
                }
            }
        }
    }
    for (name, o) in &old.enums {
        let Some(n) = new.enums.get(name) else {
            out.push(format!("enum {name} is removed or renamed"));
            continue;
        };
        for m in o.difference(n) {
            out.push(format!("enum {name}: member {m} is removed or renamed"));
        }
    }
    out
}

// ---------------------------------------------------------------- the goldens

#[derive(Debug, PartialEq)]
enum Json {
    Null,
    Bool,
    Num,
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

struct P<'a> {
    s: &'a [u8],
    i: usize,
}

impl P<'_> {
    fn ws(&mut self) {
        while self.s.get(self.i).is_some_and(u8::is_ascii_whitespace) {
            self.i += 1;
        }
    }
    fn eat(&mut self, c: u8) -> Result<(), String> {
        self.ws();
        if self.s.get(self.i) == Some(&c) {
            self.i += 1;
            Ok(())
        } else {
            Err(format!("expected '{}' at byte {}", c as char, self.i))
        }
    }
    fn string(&mut self) -> Result<String, String> {
        self.eat(b'"')?;
        let mut out = Vec::new();
        loop {
            let c = *self.s.get(self.i).ok_or("unterminated string")?;
            self.i += 1;
            match c {
                b'"' => return String::from_utf8(out).map_err(|e| e.to_string()),
                b'\\' => {
                    let e = *self.s.get(self.i).ok_or("unterminated escape")?;
                    self.i += 1;
                    if e == b'u' {
                        // Keys and values are compared by shape, so the code point's text is not needed.
                        self.i += 4;
                        out.push(b'?');
                    } else {
                        out.push(match e {
                            b'n' => b'\n',
                            b't' => b'\t',
                            b'r' => b'\r',
                            b'b' => 8,
                            b'f' => 12,
                            other => other,
                        });
                    }
                }
                _ => out.push(c),
            }
        }
    }
    fn value(&mut self) -> Result<Json, String> {
        self.ws();
        match self.s.get(self.i).copied().ok_or("unexpected end")? {
            b'{' => {
                self.i += 1;
                let mut m = Vec::new();
                self.ws();
                if self.s.get(self.i) == Some(&b'}') {
                    self.i += 1;
                    return Ok(Json::Obj(m));
                }
                loop {
                    self.ws();
                    let k = self.string()?;
                    self.eat(b':')?;
                    m.push((k, self.value()?));
                    self.ws();
                    match self.s.get(self.i) {
                        Some(b',') => self.i += 1,
                        Some(b'}') => {
                            self.i += 1;
                            return Ok(Json::Obj(m));
                        }
                        _ => return Err(format!("expected ',' or '}}' at byte {}", self.i)),
                    }
                }
            }
            b'[' => {
                self.i += 1;
                let mut v = Vec::new();
                self.ws();
                if self.s.get(self.i) == Some(&b']') {
                    self.i += 1;
                    return Ok(Json::Arr(v));
                }
                loop {
                    v.push(self.value()?);
                    self.ws();
                    match self.s.get(self.i) {
                        Some(b',') => self.i += 1,
                        Some(b']') => {
                            self.i += 1;
                            return Ok(Json::Arr(v));
                        }
                        _ => return Err(format!("expected ',' or ']' at byte {}", self.i)),
                    }
                }
            }
            b'"' => self.string().map(Json::Str),
            b't' | b'f' | b'n' => {
                for (word, v) in [
                    ("true", Json::Bool),
                    ("false", Json::Bool),
                    ("null", Json::Null),
                ] {
                    if self.s[self.i..].starts_with(word.as_bytes()) {
                        self.i += word.len();
                        return Ok(v);
                    }
                }
                Err(format!("bad literal at byte {}", self.i))
            }
            _ => {
                let start = self.i;
                while self
                    .s
                    .get(self.i)
                    .is_some_and(|c| matches!(c, b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E'))
                {
                    self.i += 1;
                }
                if start == self.i {
                    return Err(format!("unexpected byte at {start}"));
                }
                Ok(Json::Num)
            }
        }
    }
}

fn parse_json(text: &str) -> Result<Json, String> {
    let mut p = P {
        s: text.as_bytes(),
        i: 0,
    };
    let v = p.value()?;
    p.ws();
    if p.i != p.s.len() {
        return Err(format!("trailing text at byte {}", p.i));
    }
    Ok(v)
}

/// What the frames of the goldens hold: for each event kind, each field path and the JSON types
/// seen there. A path through an array element ends in `[]`. The frame's own `id` is under `(frame)`.
pub type Shapes = BTreeMap<String, BTreeMap<String, BTreeSet<&'static str>>>;

fn walk(v: &Json, path: &str, into: &mut BTreeMap<String, BTreeSet<&'static str>>) {
    let t = match v {
        Json::Null => "null",
        Json::Bool => "boolean",
        Json::Num => "number",
        Json::Str(_) => "string",
        Json::Arr(_) => "array",
        Json::Obj(_) => "object",
    };
    if !path.is_empty() {
        into.entry(path.to_string()).or_default().insert(t);
    }
    match v {
        Json::Obj(m) => {
            for (k, c) in m {
                let p = if path.is_empty() {
                    k.clone()
                } else {
                    format!("{path}.{k}")
                };
                walk(c, &p, into);
            }
        }
        Json::Arr(a) => {
            for c in a {
                walk(c, &format!("{path}[]"), into);
            }
        }
        _ => {}
    }
}

pub fn golden_shapes(files: &[(String, String)]) -> Result<Shapes, String> {
    let mut shapes = Shapes::new();
    for (name, text) in files {
        let Json::Arr(frames) = parse_json(text).map_err(|e| format!("{name}: {e}"))? else {
            return Err(format!("{name}: a golden is an array of frames"));
        };
        for f in &frames {
            let Json::Obj(fields) = f else {
                return Err(format!("{name}: a frame is an object"));
            };
            for (k, v) in fields {
                if k != "event" {
                    walk(v, k, shapes.entry("(frame)".into()).or_default());
                    continue;
                }
                let Json::Obj(ev) = v else {
                    return Err(format!("{name}: a frame's event is an object"));
                };
                let Some(kind) = ev.iter().find_map(|(k, v)| match v {
                    Json::Str(s) if k == "type" => Some(s.clone()),
                    _ => None,
                }) else {
                    return Err(format!("{name}: an event has no string `type`"));
                };
                let into = shapes.entry(kind).or_default();
                for (k, v) in ev {
                    walk(v, k, into);
                }
            }
        }
    }
    Ok(shapes)
}

pub fn golden_breaks(old: &Shapes, new: &Shapes) -> Vec<String> {
    let mut out = Vec::new();
    for (kind, paths) in old {
        let Some(np) = new.get(kind) else {
            out.push(format!("frame kind {kind} is no longer in any golden"));
            continue;
        };
        for (path, types) in paths {
            match np.get(path) {
                None => out.push(format!("{kind}: field {path} is no longer in any golden")),
                Some(nt) => {
                    for t in types.difference(nt) {
                        out.push(format!("{kind}: field {path} is no longer of type {t}"));
                    }
                }
            }
        }
    }
    out
}

// ---------------------------------------------------------------- the version note

/// `type(scope)!: description`: a `!` before the colon of a Conventional Commit subject.
pub fn has_bang(subject: &str) -> bool {
    let Some((head, _)) = subject.split_once(": ") else {
        return false;
    };
    head.strip_suffix('!').is_some_and(|h| {
        let kind = h.split('(').next().unwrap_or("");
        !kind.is_empty() && kind.chars().all(|c| c.is_ascii_lowercase())
    })
}

/// A `BREAKING CHANGE:` (or `BREAKING-CHANGE:`) footer line of a commit message.
pub fn has_breaking_footer(message: &str) -> bool {
    message
        .lines()
        .skip(1)
        .any(|l| l.starts_with("BREAKING CHANGE:") || l.starts_with("BREAKING-CHANGE:"))
}

/// Where the version note is, when there is one.
pub fn version_note(title: Option<&str>, messages: &[String]) -> Option<String> {
    if let Some(t) = title.filter(|t| has_bang(t)) {
        return Some(format!("the PR title ({t})"));
    }
    messages.iter().find_map(|m| {
        let subject = m.lines().next().unwrap_or("");
        if has_bang(subject) {
            Some(format!("a commit subject ({subject})"))
        } else if has_breaking_footer(m) {
            Some(format!("a BREAKING CHANGE footer ({subject})"))
        } else {
            None
        }
    })
}

/// The verdict over the breaks and the note: the line to print, or the error text.
pub fn verdict(breaks: &[String], note: Option<&str>) -> Result<String, String> {
    match (breaks.is_empty(), note) {
        (true, _) => Ok("schema compat: no incompatible change.".into()),
        (false, Some(n)) => Ok(format!(
            "schema compat: {} incompatible change(s), allowed by {n}:\n  {}",
            breaks.len(),
            breaks.join("\n  ")
        )),
        (false, None) => Err(format!(
            "::error::an incompatible change to the chat API schema or the AG-UI goldens has no version note. Add a `BREAKING CHANGE:` footer to a commit, or a `!` to the PR title (`feat!: ...`), or undo the change:\n  {}",
            breaks.join("\n  ")
        )),
    }
}

// ---------------------------------------------------------------- the run

fn git_files(rev: &str, dir: &str, suffix: &str) -> Result<Vec<(String, String)>> {
    let list = Cmd::new("git")
        .args(["ls-tree", "-r", "--name-only", rev, "--", dir])
        .output()?;
    let mut out = Vec::new();
    for name in list.lines().filter(|n| n.ends_with(suffix)) {
        let text = Cmd::new("git")
            .args(["show", &format!("{rev}:{name}")])
            .output()?;
        out.push((name.to_string(), text));
    }
    Ok(out)
}

fn disk_files(dir: &str, suffix: &str) -> Result<Vec<(String, String)>> {
    fn walk(dir: &std::path::Path, suffix: &str, out: &mut Vec<std::path::PathBuf>) -> Result<()> {
        for e in std::fs::read_dir(dir).with_context(|| format!("read {}", dir.display()))? {
            let p = e?.path();
            if p.is_dir() {
                walk(&p, suffix, out)?;
            } else if p.to_string_lossy().ends_with(suffix) {
                out.push(p);
            }
        }
        Ok(())
    }
    let base = root();
    let mut paths = Vec::new();
    walk(&base.join(dir), suffix, &mut paths)?;
    paths.sort();
    paths
        .into_iter()
        .map(|p| {
            let name = p.strip_prefix(&base).unwrap_or(&p).display().to_string();
            let text = std::fs::read_to_string(&p).with_context(|| format!("read {name}"))?;
            Ok((name, text))
        })
        .collect()
}

pub fn run(base: &str, title: Option<&str>) -> Result<()> {
    let merge_base = Cmd::new("git")
        .args(["merge-base", base, "HEAD"])
        .output()
        .with_context(|| format!("no merge base of {base} and HEAD (is the history fetched?)"))?;
    let merge_base = merge_base.trim();
    let old_schema = parse(&git_files(merge_base, SCHEMA_DIR, ".cstack")?)
        .map_err(|e| anyhow::anyhow!("schema at {base}: {e}"))?;
    let new_schema = parse(&disk_files(SCHEMA_DIR, ".cstack")?)
        .map_err(|e| anyhow::anyhow!("schema in the working tree: {e}"))?;
    let old_goldens = golden_shapes(&git_files(merge_base, GOLDEN_DIR, ".agui.json")?)
        .map_err(|e| anyhow::anyhow!("goldens at {base}: {e}"))?;
    let new_goldens = golden_shapes(&disk_files(GOLDEN_DIR, ".agui.json")?)
        .map_err(|e| anyhow::anyhow!("goldens in the working tree: {e}"))?;
    // Both sides: a schema or golden folder that moved at the merge base would read as empty there,
    // and an empty base would let every removal pass.
    if old_schema.procs.is_empty() || old_goldens.is_empty() {
        bail!(
            "schema compat: no procedure or no golden frame was read at the merge base; the guard would pass on nothing"
        );
    }
    if new_schema.procs.is_empty() || new_goldens.is_empty() {
        bail!(
            "schema compat: no procedure or no golden frame was read; the guard would pass on nothing"
        );
    }

    let mut breaks = schema_breaks(&old_schema, &new_schema);
    breaks.extend(golden_breaks(&old_goldens, &new_goldens));

    let log = Cmd::new("git")
        .args(["log", "--format=%B%x00", &format!("{merge_base}..HEAD")])
        .output()?;
    let messages: Vec<String> = log
        .split('\0')
        .map(|m| m.trim().to_string())
        .filter(|m| !m.is_empty())
        .collect();
    let note = version_note(title, &messages);
    match verdict(&breaks, note.as_deref()) {
        Ok(line) => {
            println!("{line}");
            Ok(())
        }
        Err(text) => {
            eprintln!("{text}");
            bail!("schema-compat: an incompatible change has no version note")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "\
type Thing {
  id String
  note String?
  tags String[]
}
enum Mode {
  a
  b
}
/// doc
procedure getThing(id: String, mode: Mode?): Thing
  @allow(auth() != null)
mutation procedure putThing(id: String, body: Thing, tag: String?): NoContent
";

    fn schema(text: &str) -> Schema {
        parse(&[("t.cstack".into(), text.into())]).unwrap()
    }

    fn breaks(new: &str) -> Vec<String> {
        schema_breaks(&schema(BASE), &schema(new))
    }

    fn has(b: &[String], needle: &str) {
        assert!(
            b.iter().any(|l| l.contains(needle)),
            "{needle} not in {b:?}"
        );
    }

    #[test]
    fn the_parser_reads_procedures_types_and_enums() {
        let s = schema(BASE);
        assert_eq!(s.procs.len(), 2);
        assert_eq!(s.procs["putThing"].args[1], ("body".into(), "Thing".into()));
        assert_eq!(s.procs["getThing"].output, "Thing");
        assert_eq!(s.types["Thing"]["tags"], "String[]");
        assert_eq!(s.enums["Mode"].len(), 2);
    }

    #[test]
    fn the_parser_refuses_a_line_it_does_not_know() {
        assert!(parse(&[("t".into(), "frobnicate x\n".into())]).is_err());
        assert!(parse(&[("t".into(), "type A {\n  id String\n".into())]).is_err());
        assert!(parse(&[("t".into(), "procedure p(a String): X\n".into())]).is_err());
    }

    #[test]
    fn the_real_schema_parses() {
        let files = disk_files(SCHEMA_DIR, ".cstack").unwrap();
        let s = parse(&files).unwrap();
        assert!(s.procs.len() > 50 && s.types.len() > 100 && s.enums.len() > 20);
    }

    #[test]
    fn the_same_schema_is_compatible_and_a_move_between_files_is_no_change() {
        assert!(breaks(BASE).is_empty());
        let (a, b) = BASE.split_at(BASE.find("enum").unwrap());
        let moved = parse(&[("b.cstack".into(), b.into()), ("a.cstack".into(), a.into())]).unwrap();
        assert!(schema_breaks(&schema(BASE), &moved).is_empty());
    }

    #[test]
    fn additions_are_compatible() {
        let new = BASE
            .replace("  tags String[]\n", "  tags String[]\n  extra String\n")
            .replace("  b\n", "  b\n  c\n")
            .replace("tag: String?)", "tag: String?, more: Int?)")
            + "procedure another(x: String): Thing\ntype Fresh {\n  x Int\n}\n";
        assert!(breaks(&new).is_empty(), "{:?}", breaks(&new));
    }

    #[test]
    fn a_removed_or_renamed_procedure_breaks() {
        let b = breaks(&BASE.replace("procedure getThing", "procedure fetchThing"));
        has(&b, "procedure getThing is removed");
    }

    #[test]
    fn a_removed_argument_breaks() {
        has(
            &breaks(&BASE.replace("(id: String, mode: Mode?)", "(id: String)")),
            "argument mode is removed",
        );
    }

    #[test]
    fn a_renamed_argument_breaks() {
        has(
            &breaks(&BASE.replace("tag: String?", "label: String?")),
            "argument tag is removed",
        );
    }

    #[test]
    fn an_optional_argument_made_required_breaks() {
        has(
            &breaks(&BASE.replace("mode: Mode?", "mode: Mode")),
            "argument mode is now required",
        );
    }

    #[test]
    fn a_required_argument_made_optional_is_compatible() {
        assert!(breaks(&BASE.replace("(id: String, mode", "(id: String?, mode")).is_empty());
    }

    #[test]
    fn a_new_required_argument_breaks_but_an_optional_one_does_not() {
        has(
            &breaks(&BASE.replace("(id: String, mode", "(id: String, must: Int, mode")),
            "new argument must is required",
        );
    }

    #[test]
    fn a_changed_argument_type_breaks() {
        has(
            &breaks(&BASE.replace("id: String, mode", "id: Int, mode")),
            "argument id changed type",
        );
    }

    #[test]
    fn a_changed_output_breaks() {
        has(
            &breaks(&BASE.replace("mode: Mode?): Thing", "mode: Mode?): Thing[]")),
            "output changed",
        );
    }

    #[test]
    fn a_removed_field_breaks() {
        has(
            &breaks(&BASE.replace("  note String?\n", "")),
            "field note is removed",
        );
    }

    #[test]
    fn a_retyped_field_breaks_and_so_does_an_optional_made_required() {
        has(
            &breaks(&BASE.replace("id String", "id Int")),
            "field id changed type",
        );
        has(
            &breaks(&BASE.replace("note String?", "note String")),
            "field note is now required",
        );
        has(
            &breaks(&BASE.replace("tags String[]", "tags String")),
            "field tags changed type",
        );
    }

    #[test]
    fn a_required_field_made_optional_breaks_a_reader() {
        has(
            &breaks(&BASE.replace("id String", "id String?")),
            "field id changed type",
        );
    }

    #[test]
    fn a_removed_type_or_enum_or_member_breaks() {
        has(
            &breaks(&BASE.replace("type Thing", "type Other")),
            "type Thing is removed",
        );
        has(
            &breaks(&BASE.replace("enum Mode", "enum Kind")),
            "enum Mode is removed",
        );
        has(&breaks(&BASE.replace("  b\n", "")), "member b is removed");
    }

    fn goldens(text: &str) -> Shapes {
        golden_shapes(&[("g.agui.json".into(), text.into())]).unwrap()
    }

    const G: &str = r#"[
      {"id": "1", "event": {"type": "RUN_STARTED", "runId": "r", "meta": {"a": 1, "list": [{"k": "v"}]}}},
      {"event": {"type": "TEXT", "delta": "hi \u00e9 \"q\""}}
    ]"#;

    #[test]
    fn the_golden_reader_collects_kinds_paths_and_types() {
        let s = goldens(G);
        assert_eq!(s.len(), 3);
        assert!(s["RUN_STARTED"]["meta.list[].k"].contains("string"));
        assert!(s["(frame)"]["id"].contains("string"));
        assert!(s["TEXT"]["delta"].contains("string"));
    }

    #[test]
    fn the_golden_reader_refuses_bad_input() {
        for bad in [
            "{}",
            "[1]",
            "[{\"event\": 1}]",
            "[{\"event\": {}}]",
            "[{\"event\": {\"type\": \"A\"}",
            "[] x",
        ] {
            assert!(golden_shapes(&[("g".into(), bad.into())]).is_err(), "{bad}");
        }
    }

    #[test]
    fn golden_additions_and_changed_values_are_compatible() {
        let new = G
            .replace("\"runId\": \"r\"", "\"runId\": \"other\", \"extra\": true")
            .replace("]\n", ",{\"event\": {\"type\": \"NEW\"}}]\n");
        assert!(golden_breaks(&goldens(G), &goldens(&new)).is_empty());
    }

    #[test]
    fn a_removed_frame_kind_breaks() {
        let new = G.replace("\"TEXT\"", "\"TEXT_RENAMED\"");
        has(
            &golden_breaks(&goldens(G), &goldens(&new)),
            "frame kind TEXT is no longer",
        );
    }

    #[test]
    fn a_removed_or_retyped_frame_field_breaks() {
        let new = G.replace("\"runId\": \"r\",", "");
        has(
            &golden_breaks(&goldens(G), &goldens(&new)),
            "RUN_STARTED: field runId",
        );
        let new = G.replace("\"runId\": \"r\"", "\"runId\": 7");
        has(
            &golden_breaks(&goldens(G), &goldens(&new)),
            "runId is no longer of type string",
        );
        let new = G.replace("\"id\": \"1\", ", "");
        has(
            &golden_breaks(&goldens(G), &goldens(&new)),
            "frame kind (frame)",
        );
    }

    #[test]
    fn a_field_kept_in_another_golden_is_not_removed() {
        let a = golden_shapes(&[("a".into(), G.into()), ("b".into(), G.into())]).unwrap();
        let moved = golden_shapes(&[
            ("a".into(), G.replace("\"runId\": \"r\",", "")),
            ("c".into(), G.into()),
        ])
        .unwrap();
        assert!(golden_breaks(&a, &moved).is_empty());
    }

    #[test]
    fn a_bang_is_a_version_note() {
        for s in ["feat!: x", "fix(chat)!: x", "refactor(a/b)!: x"] {
            assert!(has_bang(s), "{s}");
        }
        for s in [
            "feat: x",
            "feat: a! b",
            "!: x",
            "Feat!: x",
            "feat(x): done!",
            "feat!x",
        ] {
            assert!(!has_bang(s), "{s}");
        }
    }

    #[test]
    fn a_breaking_footer_is_a_version_note_but_not_in_the_subject() {
        assert!(has_breaking_footer(
            "feat: x\n\nbody\n\nBREAKING CHANGE: the field is gone"
        ));
        assert!(has_breaking_footer("feat: x\n\nBREAKING-CHANGE: y"));
        assert!(!has_breaking_footer("BREAKING CHANGE: as subject"));
        assert!(!has_breaking_footer(
            "feat: x\n\nthis is not a BREAKING CHANGE: footer"
        ));
        assert!(!has_breaking_footer(
            "feat: x\n\nbreaking change: lowercase"
        ));
    }

    #[test]
    fn the_note_is_found_in_the_title_or_a_commit() {
        assert!(version_note(Some("feat!: x"), &[]).is_some());
        assert!(version_note(Some("feat: x"), &["fix: y\n\nBREAKING CHANGE: z".into()]).is_some());
        assert!(version_note(None, &["feat(a)!: y".into()]).is_some());
        assert!(version_note(Some("feat: x"), &["fix: y".into()]).is_none());
    }

    #[test]
    fn a_break_without_a_note_fails_and_with_one_passes() {
        let b = vec!["type A: field x is removed or renamed".to_string()];
        let err = verdict(&b, None).unwrap_err();
        assert!(
            err.contains("field x") && err.contains("BREAKING CHANGE"),
            "{err}"
        );
        assert!(
            verdict(&b, Some("the PR title"))
                .unwrap()
                .contains("allowed by the PR title")
        );
        assert!(verdict(&[], None).is_ok());
    }
}
