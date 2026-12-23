//! The person's prompt envelope (ADR 0123): the orchestrator signs nothing. A prompt from a **signing
//! client** (a token whose `azp` is one of `auth.signingClients`) carries the person's envelope in the
//! header `Prompt-User-Signature`; the orchestrator recomputes `p` from the request as it arrived,
//! refuses a prompt that is not the one signed (403 `prompt_signature_invalid`), and sends the agent
//! `{user, binding}` under `prompt-statement/v1`, both or neither.
//!
//! The agent is `mock-coder`, whose request journal holds what it was sent. The signature is a
//! placeholder: nothing here verifies it. It signs in as `prompt-envelope@example.com`, ignores
//! `OIDC_ROLES`, `OIDC_AZP`, `OIDC_AUDIENCE` and `AUTH_BEARER` (any of them would change every
//! token), and EMPTIES the request journal of `mock-agent` first.
//!
//! What it checks: the two tokens (`azp` `dev-signing` and `dev-chat`, one person); a signed run is
//! accepted and the agent gets the envelope and its binding, which are in no export and no frame; the
//! signing client is refused with no envelope, with one over other words and with the old carrier,
//! and nothing is written or sent; a client that is not a signing client is accepted, and an envelope
//! over other words is dropped.
//!
//! Variables: `BASE_URL` (http://127.0.0.1:${EDGE_PORT:-8080}), `MOCK_AGENT_URL`
//! (http://127.0.0.1:${MOCK_AGENT_PORT:-8081}), `TIMEOUT` (120), `RPC_TIMEOUT`. Needs curl, jq,
//! python3 and base64.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use anyhow::{Context, Result};

use super::rpc::{Arg, Reply, Rpc, auth_header, error_code, frames_code};
use super::utility::envelope;
use super::{Env, Sheet, Stop, fetch_ok, jq, require_tools, reset_journal, uuid, wait_state};

const AGENT: &str = "mock-coder";
const EXT: &str = "https://agents.vymalo.com/a2a/extensions/prompt-statement/v1";
const EMAIL: &str = "prompt-envelope@example.com";

pub(super) fn run(env: &Env, root: &Path, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, root, sheet);
    if body.is_ok() {
        let count = |start: &str| sheet.lines.iter().filter(|l| l.starts_with(start)).count();
        let line = format!("{} ok, {} FAIL", count("ok "), count("FAIL "));
        sheet.say(line);
    }
    super::finished(sheet, body, "prompt envelope e2e")
}

/// One client of the person: the signing one, or the negative control.
struct Client {
    rpc: Rpc,
    header: String,
}

struct Stack<'a> {
    root: &'a Path,
    mock: String,
    timeout: u64,
}

/// A run and what it answered: `200` or `refused` (a refusal before the stream opens has no status
/// of its own).
struct Sent {
    code: String,
    reply: Reply,
}

/// The message of one run, and how its envelope travels.
struct Message<'a> {
    thread: &'a str,
    id: &'a str,
    text: &'a str,
    envelope: &'a str,
    /// The old carrier: the envelope in the message's metadata.
    in_metadata: bool,
}

impl Stack<'_> {
    fn run(&self, client: &Client, message: &Message) -> Result<Sent> {
        let mut written = jq(
            &[
                "-n",
                "--arg",
                "id",
                message.id,
                "--arg",
                "text",
                message.text,
                r#"{id: $id, role: "user", content: $text}"#,
            ],
            "",
        )?
        .1;
        if message.in_metadata {
            written = jq(
                &[
                    "--arg",
                    "e",
                    message.envelope,
                    r#". + {metadata: {"vymalo.promptSignature": $e}}"#,
                ],
                &written,
            )?
            .1;
        }
        let input = jq(
            &[
                "-n",
                "--arg",
                "thread",
                message.thread,
                "--arg",
                "run",
                &uuid()?,
                "--argjson",
                "message",
                &written,
                r#"{
    threadId: $thread, runId: $run, state: {}, tools: [], context: [],
    messages: [$message], forwardedProps: {}}"#,
            ],
            "",
        )?
        .1;
        let mut args = vec![Arg::Text("agentId", AGENT), Arg::Json("body", &input)];
        if !message.envelope.is_empty() && !message.in_metadata {
            args.push(Arg::Text("promptUserSignature", message.envelope));
        }
        let reply = client.rpc.frames("runAgent", &args, Some(self.timeout))?;
        Ok(Sent {
            code: frames_code(&reply),
            reply,
        })
    }

    fn state(&self, client: &Client, thread: &str) -> Result<String> {
        wait_state(&client.rpc, thread, Duration::from_secs(2), self.timeout)
    }

    /// The `SendStreamingMessage` requests of the journal whose text holds `text`, one JSON object
    /// per line, or `unreadable`.
    fn sends(&self, text: &str) -> Result<String> {
        let journal = fetch_ok(&format!("{}/__admin/requests", self.mock))?;
        let (ok, sends) = jq(
            &[
                "-c",
                "--arg",
                "t",
                text,
                r#".requests[] | .request.body | fromjson? // empty
    | select(.method == "SendStreamingMessage"
             and ([.params.message.parts[]?.text // ""] | join(" ") | contains($t)))"#,
            ],
            &journal,
        )?;
        Ok(if ok {
            sends
        } else {
            format!("{sends}\nunreadable")
                .trim_start_matches('\n')
                .to_string()
        })
    }

    /// The prompt-statement entry of the one message that holds `text`, as compact JSON, `none`
    /// when it has no entry, and `count:N` when N is not one. jq failing ends the scenario.
    fn entry_of(&self, text: &str) -> Result<String> {
        let sends = self.sends(text)?;
        let count = lines(&sends);
        if count != 1 {
            return Ok(format!("count:{count}"));
        }
        let (ok, entry) = jq(
            &[
                "-c",
                "--arg",
                "ext",
                EXT,
                r#".params.message.metadata[$ext] // "none""#,
            ],
            &sends,
        )?;
        if ok { Ok(entry) } else { Err(Stop(5).into()) }
    }
}

/// How many lines are not empty (`grep -c .`).
fn lines(text: &str) -> usize {
    text.lines().filter(|l| !l.is_empty()).count()
}

/// How many lines hold one of `words` (`grep -c -F -e`).
fn holding(text: &str, words: &[&str]) -> String {
    text.lines()
        .filter(|l| words.iter().any(|w| l.contains(w)))
        .count()
        .to_string()
}

/// The output of a program over `input`; a failure ends the scenario with its code, as `set -e`.
fn piped(command: &mut Command, input: &str) -> Result<(bool, i32, String)> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .context("run a program")?;
    let mut stdin = child.stdin.take().context("no stdin")?;
    // The program may stop reading early: that is its business.
    let _ = stdin.write_all(input.as_bytes());
    drop(stdin);
    let out = child.wait_with_output().context("wait for a program")?;
    Ok((
        out.status.success(),
        out.status.code().unwrap_or(1),
        String::from_utf8_lossy(&out.stdout)
            .trim_end_matches('\n')
            .to_string(),
    ))
}

fn python(program: &str, input: &str) -> Result<String> {
    let (ok, code, out) = piped(Command::new("python3").args(["-I", "-c", program]), input)?;
    if ok { Ok(out) } else { Err(Stop(code).into()) }
}

const PAYLOAD: &str = r#"
import base64, sys
s = sys.stdin.read().strip(); b = base64.urlsafe_b64decode(s + "=" * (-len(s) % 4))
i = b.index(b"\xa0\x58\x20") + 3
print(b[i:i + 32].hex())"#;

const HASH: &str = r#"
import base64, hashlib, sys
s = sys.stdin.read().strip(); print(hashlib.sha256(base64.urlsafe_b64decode(s + "=" * (-len(s) % 4))).hexdigest())"#;

/// The claims of the bearer token in `header`, as JSON (a JWT's payload is base64url, unpadded).
fn claims_of(header: &str) -> Result<String> {
    let token = header
        .strip_prefix("Authorization: Bearer ")
        .unwrap_or(header);
    let payload = token.split('.').nth(1).unwrap_or(token);
    let mut payload = payload.replace('_', "/").replace('-', "+");
    match payload.len() % 4 {
        2 => payload.push_str("=="),
        3 => payload.push('='),
        _ => {}
    }
    Ok(piped(
        Command::new("base64").arg("-d").stderr(Stdio::null()),
        &payload,
    )?
    .2)
}

fn claim(header: &str, name: &str) -> Result<String> {
    Ok(jq(&["-r", &format!(r#".{name} // "-""#)], &claims_of(header)?)?.1)
}

fn body(env: &Env, root: &Path, sheet: &mut Sheet) -> Result<()> {
    require_tools(&["curl", "jq", "python3", "base64"])?;
    let env = env.without(&["OIDC_ROLES", "OIDC_AZP", "OIDC_AUDIENCE", "AUTH_BEARER"]);
    let edge = format!("http://127.0.0.1:{}", env.or("EDGE_PORT", "8080"));
    let base = env.url("BASE_URL", &edge);
    let mock = format!("http://127.0.0.1:{}", env.or("MOCK_AGENT_PORT", "8081"));
    let stack = Stack {
        root,
        mock: env.url("MOCK_AGENT_URL", &mock),
        timeout: env.seconds("TIMEOUT", 120)?,
    };
    let client = |azp: &str, who: &str| -> Result<Client> {
        let header = auth_header(&env.with("OIDC_AZP", azp), EMAIL).map_err(|error| {
            eprintln!("{error}");
            let default = format!("http://127.0.0.1:{}", env.or("MOCK_OIDC_PORT", "8099"));
            eprintln!(
                "the mock issuer gave no token for {who} (is mock-oidc up? OIDC_URL={})",
                env.or("OIDC_URL", &default)
            );
            anyhow::Error::from(Stop(2))
        })?;
        Ok(Client {
            rpc: Rpc::new(&env, &base, header.clone())?,
            header,
        })
    };
    let signing = client("dev-signing", "the signing client")?;
    let control = client("dev-chat", "the negative control")?;
    sheet.expect(
        "the token the script signs with says azp dev-signing, the one client auth.signingClients names",
        &claim(&signing.header, "azp")?,
        "dev-signing",
    );
    sheet.expect(
        "the control's token says azp dev-chat, which the list does not name",
        &claim(&control.header, "azp")?,
        "dev-chat",
    );
    sheet.expect(
        "both tokens are the same person: only the azp changes",
        &claim(&signing.header, "sub")?,
        &claim(&control.header, "sub")?,
    );
    let status = reset_journal(&stack.mock)?;
    sheet.check(
        status == "200",
        "the journal of mock-coder is empty",
        &format!(
            "the journal of mock-coder could not be emptied: HTTP {status} at {}",
            stack.mock
        ),
    );
    signed(&stack, sheet, &signing)?;
    refused(&stack, sheet, &signing)?;
    control_client(&stack, sheet, &control)
}

/// The envelope and binding of a message of the run.
fn sign(stack: &Stack, thread: &str, id: &str, text: &str) -> Result<(String, String)> {
    let (envelope, binding) = envelope(stack.root, AGENT, thread, id, text)?;
    if envelope.is_empty() {
        // The script's redirect of a failed python ended it there.
        return Err(Stop(1).into());
    }
    Ok((envelope, binding))
}

fn signed(stack: &Stack, sheet: &mut Sheet, signing: &Client) -> Result<()> {
    sheet.say("== a signing client (azp dev-signing), signed");
    let nonce = format!("signed-{}", uuid()?);
    let text = format!("add a health endpoint ({nonce})");
    let (thread, id) = (uuid()?, uuid()?);
    let (envelope, binding) = sign(stack, &thread, &id, &text)?;
    let sent = stack.run(
        signing,
        &Message {
            thread: &thread,
            id: &id,
            text: &text,
            envelope: &envelope,
            in_metadata: false,
        },
    )?;
    sheet.expect(
        "a run signed over its own message is accepted",
        &sent.code,
        "200",
    );
    sheet.expect(
        "the thread ends done",
        &stack.state(signing, &thread)?,
        "done",
    );
    let entry = stack.entry_of(&nonce)?;
    let of = |program: &str| -> Result<String> { Ok(jq(&["-r", program], &entry)?.1) };
    sheet.expect(
        "mock-coder was sent the envelope byte for byte as user",
        &of(r#".user // "-""#)?,
        &envelope,
    );
    sheet.expect(
        "mock-coder was sent the binding the orchestrator recomputed",
        &of(r#".binding // "-""#)?,
        &binding,
    );
    sheet.expect(
        "the entry has these two members and no other",
        &of(r#"keys | join(",")"#)?,
        "binding,user",
    );
    // The binding is the preimage of the `p` the envelope signed: the envelope's payload is the 32
    // bytes after its empty unprotected map.
    let payload = python(PAYLOAD, &envelope)?;
    let hash = python(HASH, &of(r#".binding // """#)?)?;
    sheet.expect(
        "SHA-256 of the binding is the p the envelope signed",
        &hash,
        &payload,
    );
    let journal = fetch_ok(&format!("{}/__admin/requests", stack.mock))?;
    let (_, activated) = jq(
        &[
            "-r",
            "--arg",
            "ext",
            EXT,
            "--arg",
            "t",
            &nonce,
            r#"[.requests[] | select((.request.body | contains($t)) and ((.request.headers // {}) | to_entries | map(select((.key | ascii_downcase) == "a2a-extensions") | .value | tostring | contains($ext)) | any))] | length"#,
        ],
        &journal,
    )?;
    sheet.expect("the extension is activated on the request", &activated, "1");
    let export = signing.rpc.export_or(&thread, r#"{"events":[]}"#)?;
    let (ok, holds) = jq(
        &[
            "-r",
            "--arg",
            "t",
            &nonce,
            r#"[.events[] | select(.kind == "user_message" and ((.data.text // "") | contains($t)))] | length"#,
        ],
        &export,
    )?;
    sheet.expect(
        "the export holds the message (the checks below are not of an empty file)",
        if ok { &holds } else { "unreadable" },
        "1",
    );
    sheet.expect(
        "the envelope is in no export",
        &holding(&export, &[&envelope]),
        "0",
    );
    sheet.expect(
        "the binding is in no export",
        &holding(&export, &[&binding]),
        "0",
    );
    sheet.expect(
        "the envelope and the binding are in none of the run's own frames",
        &holding(&sent.reply.body, &[&envelope, &binding]),
        "0",
    );
    let replay = signing.rpc.log_of(&thread)?;
    sheet.expect(
        "the replay holds the message (the checks below are not of an empty stream)",
        if replay.contains(&nonce) { "yes" } else { "no" },
        "yes",
    );
    sheet.expect(
        "the envelope and the binding are in no replayed frame",
        &holding(&replay, &[&envelope, &binding]),
        "0",
    );
    Ok(())
}

/// A run of the signing client that is refused: the status of a refusal before a stream is not kept,
/// so it is `refused` and the code, and no thread is written.
fn check_refused(
    sheet: &mut Sheet,
    signing: &Client,
    what: &str,
    sent: &Sent,
    thread: &str,
) -> Result<()> {
    sheet.expect(&format!("{what} is refused"), &sent.code, "refused");
    sheet.expect(
        &format!("  its code is prompt_signature_invalid ({what})"),
        &error_code(&sent.reply.body)?,
        "prompt_signature_invalid",
    );
    sheet.expect(
        &format!("  no thread was written ({what})"),
        &signing
            .rpc
            .status("getThread", &[Arg::Text("threadId", thread)])?,
        "404",
    );
    Ok(())
}

fn refused(stack: &Stack, sheet: &mut Sheet, signing: &Client) -> Result<()> {
    sheet.say("== a signing client (azp dev-signing), refused");
    let refused = format!("refused-{}", uuid()?);
    let text = format!("add a health endpoint ({refused})");
    let other = "add a health endpoint (some other words)";
    for (what, signed_text, in_metadata) in [
        ("a run with no envelope", None, false),
        ("a run signed over other words", Some(other), false),
        (
            "a run with the envelope in the old carrier (the message's metadata)",
            Some(text.as_str()),
            true,
        ),
    ] {
        let (thread, id) = (uuid()?, uuid()?);
        let envelope = match signed_text {
            Some(signed_text) => sign(stack, &thread, &id, signed_text)?.0,
            None => String::new(),
        };
        let sent = stack.run(
            signing,
            &Message {
                thread: &thread,
                id: &id,
                text: &text,
                envelope: &envelope,
                in_metadata,
            },
        )?;
        check_refused(sheet, signing, what, &sent, &thread)?;
    }
    sheet.expect(
        "mock-coder was sent none of the refused prompts",
        &lines(&stack.sends(&refused)?).to_string(),
        "0",
    );
    Ok(())
}

fn control_client(stack: &Stack, sheet: &mut Sheet, control: &Client) -> Result<()> {
    sheet.say("== a client that is not a signing client (azp dev-chat)");
    let other = "add a health endpoint (some other words)";
    // One run of the control client, signed over `signed` when there is one.
    let case = |nonce: &str,
                signed: Option<Option<&str>>|
     -> Result<(String, String, (String, String), String)> {
        let nonce = format!("{nonce}-{}", uuid()?);
        let text = format!("add a health endpoint ({nonce})");
        let (thread, id) = (uuid()?, uuid()?);
        let envelope = match signed {
            Some(words) => sign(stack, &thread, &id, words.unwrap_or(&text))?,
            None => (String::new(), String::new()),
        };
        let sent = stack.run(
            control,
            &Message {
                thread: &thread,
                id: &id,
                text: &text,
                envelope: &envelope.0,
                in_metadata: false,
            },
        )?;
        Ok((nonce, thread, envelope, sent.code))
    };

    let (nonce, thread, _, code) = case("control", None)?;
    sheet.expect("an unsigned run is accepted", &code, "200");
    sheet.expect(
        "its thread ends done",
        &stack.state(control, &thread)?,
        "done",
    );
    sheet.expect(
        "mock-coder is sent no entry for it",
        &stack.entry_of(&nonce)?,
        r#""none""#,
    );

    let (nonce, thread, (envelope, binding), code) = case("control-signed", Some(None))?;
    sheet.expect("a signed run is accepted", &code, "200");
    sheet.expect(
        "its thread ends done",
        &stack.state(control, &thread)?,
        "done",
    );
    let sent = jq(&["-cS", "."], &stack.entry_of(&nonce)?)?.1;
    let want = jq(
        &[
            "-cnS",
            "--arg",
            "u",
            &envelope,
            "--arg",
            "b",
            &binding,
            "{user: $u, binding: $b}",
        ],
        "",
    )?
    .1;
    sheet.expect("mock-coder is sent the same {user, binding}", &sent, &want);

    let (nonce, thread, _, code) = case("control-other", Some(Some(other)))?;
    sheet.expect("a run signed over other words is accepted", &code, "200");
    sheet.expect(
        "its thread ends done",
        &stack.state(control, &thread)?,
        "done",
    );
    sheet.expect(
        "mock-coder is sent no entry: an envelope never goes without its binding",
        &stack.entry_of(&nonce)?,
        r#""none""#,
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::super::testing::{answering, silent};
    use super::*;
    use crate::util::root;

    fn scenario(base: &str, sheet: &mut Sheet) -> Result<i32> {
        let env = Env::of(&[
            ("BASE_URL", base),
            ("MOCK_AGENT_URL", base),
            ("OIDC_URL", base),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "1"),
        ]);
        run(&env, &root(), sheet)
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = answering(|_, path| {
            let body = if path == "/token" {
                r#"{"access_token":"t"}"#
            } else if path.ends_with("/__admin/requests") {
                r#"{"requests":[]}"#
            } else {
                r#"{"state":"done"}"#
            };
            (200, body.to_string())
        })?;
        let mut sheet = Sheet::new();
        assert_eq!(scenario(&base, &mut sheet)?, 1);
        assert!(
            sheet.lines.iter().any(|l| l
                == "FAIL mock-coder is sent no entry for it: expected '\"none\"', got 'count:0'"),
            "{:?}",
            sheet.lines
        );
        assert_eq!(
            sheet.lines.last().map(String::as_str),
            Some("prompt envelope e2e FAILED")
        );
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_fails_at_the_time_limit() -> Result<()> {
        let started = Instant::now();
        assert_eq!(scenario(&silent()?, &mut Sheet::new())?, 2);
        assert!(
            started.elapsed() < Duration::from_secs(40),
            "{:?}",
            started.elapsed()
        );
        Ok(())
    }

    #[test]
    fn a_line_is_counted_once_whatever_it_holds() {
        assert_eq!(holding("a b\nc\n", &["a", "b"]), "1");
    }
}
