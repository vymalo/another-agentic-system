//! A profile of the configuration (`--profile`, [ADR 0099] decision 2): a named set of defaults
//! for a way of running the same binary.
//!
//! `local` is a headless server on a person's own computer: one process (`server.role: all`), a
//! listener on the loopback only (`server.listen: 127.0.0.1:8080`), and no authenticator
//! (`auth.mode: internal`, which the configuration refuses on any other bind and in production).
//! It is the existing binary and not a second one: the profile sets three keys and nothing else,
//! so the person's own database, agents and models are their configuration's as they always were.
//!
//! The profile is a layer of defaults **under** the file: it fills a key the file leaves out, and
//! a file that names one of its keys with another value is **refused**, naming the key and both
//! values. A profile is a promise about the process, not a default a file changes silently.
//! Variables and flags (`LISTEN_ADDR`, `ORCH_ROLE`) stay process overrides, as they are beside a
//! file: they win, and the rules then refuse what the profile cannot be (a non-loopback bind with
//! no authenticator).
//!
//! [ADR 0099]: ../../../../docs/decisions/0099-a-tui-and-a-headless-server-are-thin-clients-of-the-one-api.md

use clap::ValueEnum;
use serde_json::{Map, Value};

use crate::config::ConfigError;

/// A named set of defaults for the process (`--profile NAME`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Profile {
    /// A headless server on a person's computer: the loopback only, one role, and no sign-in
    /// (ADR 0099 decision 2).
    Local,
}

/// One key the profile sets, as the path of its key in the tree, and the value it sets.
type Key = (&'static [&'static str], &'static str);

impl Profile {
    /// Its name, as `--profile` takes it.
    pub const fn name(self) -> &'static str {
        match self {
            Profile::Local => "local",
        }
    }

    /// The keys it sets and the values it sets them to. Exhaustive on purpose: a new default of
    /// the ADR is a line here, and nothing else in the loader changes.
    pub const fn keys(self) -> &'static [Key] {
        match self {
            Profile::Local => &[
                (&["server", "listen"], "127.0.0.1:8080"),
                (&["server", "role"], "all"),
                (&["auth", "mode"], "internal"),
            ],
        }
    }

    /// The profile in words, for the log line that says it is on: what it sets, and no value of a
    /// secret (it sets none).
    pub fn describe(self) -> String {
        let keys = self
            .keys()
            .iter()
            .map(|(key, value)| format!("{}: {value}", key.join(".")))
            .collect::<Vec<_>>()
            .join(", ");
        match self {
            Profile::Local => format!(
                "profile {} is on: {keys} (a loopback listener with no authenticator: every \
                 request is the one local user; the database and the agents are this \
                 configuration's)",
                self.name()
            ),
        }
    }

    /// Fills the tree — the configuration file as it was read, or `version: 1` when there is none
    /// — with the keys the file leaves out. A key the file names with another value is a
    /// conflict: the profile is refused, naming the key and both values, never a secret.
    ///
    /// A key whose value is not a string is left alone: the shape pass refuses it in the file's
    /// own words, which is a better message than a conflict.
    pub fn fill(self, tree: &mut Value) -> Result<(), ConfigError> {
        let mut conflicts = Vec::new();
        for (key, value) in self.keys() {
            match get(tree, key) {
                None => {
                    set(tree, key, Value::String((*value).to_owned()));
                }
                Some(Value::String(named)) if named == value => {}
                Some(Value::String(named)) => conflicts.push(format!(
                    "{}: --profile {} sets {value} and the configuration file sets {named}: a \
                     profile is a promise about the process, not a default the file changes \
                     silently; remove the key from the file, or drop --profile {}",
                    key.join("."),
                    self.name(),
                    self.name()
                )),
                // Not a string: the shape pass says so, naming the key.
                Some(_) => {}
            }
        }
        if conflicts.is_empty() {
            Ok(())
        } else {
            Err(ConfigError::Document(conflicts))
        }
    }
}

/// The value at `key` in `tree`, when every step of the path is a mapping.
fn get<'a>(tree: &'a Value, key: &[&str]) -> Option<&'a Value> {
    let mut node = tree;
    for name in key {
        node = node.as_object()?.get(*name)?;
    }
    Some(node)
}

/// Sets `key` in `tree`, making the mappings on the way. `false` when a step is not a mapping (the
/// shape pass refuses that, not this).
fn set(tree: &mut Value, key: &[&str], value: Value) -> bool {
    let Some((last, parents)) = key.split_last() else {
        return false;
    };
    let mut node = tree;
    for name in parents {
        let Value::Object(map) = node else {
            return false;
        };
        node = map
            .entry((*name).to_owned())
            .or_insert_with(|| Value::Object(Map::new()));
    }
    match node {
        Value::Object(map) => {
            map.insert((*last).to_owned(), value);
            true
        }
        _ => false,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn the_profile_fills_an_empty_tree_with_its_three_keys_and_nothing_else() {
        let mut tree = Value::Object(Map::new());
        Profile::Local.fill(&mut tree).unwrap();
        assert_eq!(
            tree,
            serde_json::json!({
                "server": { "listen": "127.0.0.1:8080", "role": "all" },
                "auth": { "mode": "internal" },
            })
        );
    }

    #[test]
    fn a_key_the_file_leaves_out_is_filled_and_the_others_are_left_alone() {
        let mut tree = serde_json::json!({
            "server": { "role": "all", "shutdownGraceSecs": 5 },
            "log": { "format": "text" },
        });
        Profile::Local.fill(&mut tree).unwrap();
        assert_eq!(tree["server"]["listen"], "127.0.0.1:8080");
        assert_eq!(tree["server"]["shutdownGraceSecs"], 5);
        assert_eq!(tree["log"]["format"], "text");
        assert_eq!(tree["auth"]["mode"], "internal");
    }

    #[test]
    fn a_key_the_file_names_another_value_for_is_a_conflict_naming_both() {
        let mut tree = serde_json::json!({ "server": { "listen": "0.0.0.0:9000" } });
        let Err(ConfigError::Document(lines)) = Profile::Local.fill(&mut tree) else {
            panic!("a conflicting key must be refused");
        };
        assert_eq!(lines.len(), 1, "{lines:?}");
        let line = &lines[0];
        assert!(line.starts_with("server.listen: "), "{line}");
        assert!(
            line.contains("127.0.0.1:8080") && line.contains("0.0.0.0:9000"),
            "{line}"
        );
        assert!(line.contains("--profile local"), "{line}");
    }

    #[test]
    fn a_key_that_is_not_a_string_is_left_to_the_shape_pass() {
        let mut tree = serde_json::json!({ "server": { "listen": ["127.0.0.1:8080"] } });
        Profile::Local.fill(&mut tree).unwrap();
        assert_eq!(
            tree["server"]["listen"],
            serde_json::json!(["127.0.0.1:8080"])
        );
        assert_eq!(tree["server"]["role"], "all");
    }

    #[test]
    fn the_note_says_what_it_sets_and_holds_no_value_of_a_secret() {
        let said = Profile::Local.describe();
        assert!(said.starts_with("profile local is on: "), "{said}");
        assert!(said.contains("server.listen: 127.0.0.1:8080"), "{said}");
        assert!(said.contains("auth.mode: internal"), "{said}");
        assert!(said.contains("no authenticator"), "{said}");
    }
}
