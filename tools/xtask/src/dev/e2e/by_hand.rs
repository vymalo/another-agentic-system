//! The chat API by hand, as the scenarios speak it: `cargo xtask dev auth-header` prints the
//! sign-in, and `cargo xtask dev rpc` calls one procedure (orchestrator/schema/chat.cstack).
//!
//!   cargo xtask dev rpc getMe
//!   cargo xtask dev rpc getThread threadId="$id"
//!   cargo xtask dev rpc createTeam body:=@preset.json
//!   cargo xtask dev rpc --events connectThread threadId="$id" mode=run
//!
//! The arguments of a procedure are one JSON object (ADR 0125), one member a word:
//!
//!   name=text     a text member                       threadId="$id"
//!   name:=JSON    a member of any type                limit:=100   body:='{"cancel":false}'
//!   name:=@FILE   a member that is the JSON in FILE   body:=@run.json
//!
//! A file procedure (`exportThread`) is not for this: `cargo xtask dev export-thread` reads it.
//!
//! Environment: `BASE_URL`, or `EDGE_PORT` on this machine; `AUTH_EMAIL`, the user
//! (dev@example.com), and the other variables of the sign-in ([`rpc::auth_header`]);
//! `RPC_TIMEOUT`, the seconds a call may take (60). Needs curl and jq.

use std::fs;

use anyhow::{Context, Result};

use super::rpc::{Arg, Rpc, auth_header, events_of};
use super::scene::edge;
use super::{Env, require_tools};
use crate::util::refuse;

/// The header line that signs `email` in, with the variables of this process.
pub(crate) fn auth_line(email: &str) -> Result<String> {
    auth_header(&Env::process(), email)
}

/// `cargo xtask dev auth-header [EMAIL]`.
pub(in crate::dev) fn print_auth_header(email: Option<String>) -> Result<()> {
    let env = Env::process();
    let email = email.unwrap_or_else(|| env.or("AUTH_EMAIL", "dev@example.com"));
    println!("{}", auth_header(&env, &email)?);
    Ok(())
}

/// The members the words write: the name, the value, and whether it is JSON.
fn members(words: &[String]) -> Result<Vec<(String, String, bool)>> {
    words
        .iter()
        .map(|word| {
            let Some((name, value)) = word.split_once('=') else {
                refuse!("'{word}' is no name=text or name:=JSON");
            };
            let (name, json) = name.strip_suffix(':').map_or((name, false), |n| (n, true));
            if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                refuse!("'{name}' is no name of an argument");
            }
            let value = match value.strip_prefix('@').filter(|_| json) {
                Some(file) => fs::read_to_string(file).with_context(|| format!("read {file}"))?,
                None => value.to_string(),
            };
            Ok((name.to_string(), value, json))
        })
        .collect()
}

/// `cargo xtask dev rpc [--events] PROCEDURE [ARGS]`: the answer on stdout. A refusal prints its
/// error there too, says why on stderr and exits 1.
pub(in crate::dev) fn call(procedure: &str, words: &[String], events: bool) -> Result<i32> {
    let env = Env::process();
    require_tools(&["curl", "jq"])?;
    let members = members(words)?;
    let args: Vec<Arg> = members
        .iter()
        .map(|(name, value, json)| {
            if *json {
                Arg::Json(name, value)
            } else {
                Arg::Text(name, value)
            }
        })
        .collect();
    let auth = auth_header(&env, &env.or("AUTH_EMAIL", "dev@example.com"))?;
    let rpc = Rpc::new(&env, &edge(&env), auth)?;
    let reply = if events {
        rpc.frames(procedure, &args, None)?
    } else {
        rpc.call(procedure, &args)?
    };
    if !reply.ok() {
        println!("{}", reply.body);
        eprintln!("{}", reply.error);
        return Ok(1);
    }
    let body = if events {
        events_of(&reply.body)?
    } else {
        reply.body
    };
    println!("{body}");
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::TempDir;

    fn words(words: &[&str]) -> Vec<String> {
        words.iter().map(|w| (*w).to_string()).collect()
    }

    #[test]
    fn a_word_is_a_text_a_value_or_a_file() -> Result<()> {
        let tmp = TempDir::new("by-hand-test")?;
        let file = tmp.path().join("body.json");
        fs::write(&file, r#"{"a":1}"#)?;
        let from_file = format!("body:=@{}", file.display());
        let got = members(&words(&["text=a=b", "limit:=100", "mail=@x", &from_file]))?;
        let want = [
            ("text", "a=b", false),
            ("limit", "100", true),
            ("mail", "@x", false),
            ("body", r#"{"a":1}"#, true),
        ];
        let want = want.map(|(n, v, j)| (n.to_string(), v.to_string(), j));
        assert_eq!(got, want);
        Ok(())
    }

    #[test]
    fn a_word_without_a_name_is_refused() {
        for word in ["getMe", "=x", ":=1", "a b=1"] {
            assert!(members(&words(&[word])).is_err(), "{word}");
        }
    }
}
