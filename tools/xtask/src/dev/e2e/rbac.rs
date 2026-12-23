//! Who may do what (ADR 0033, plan 10 section 3.4, and ADR 0039: nobody reads another person's
//! thread): the stack signs people in at a mock issuer behind a real oauth2-proxy, the orchestrator
//! is an OAuth2 resource server (`auth.mode: jwt`), and the roles of the token
//! (dev/mock-oidc/users.json) decide what each person may do (`auth.roles` of dev/orchestrator.yaml).
//!
//! It needs only the `chat` agent of the app profile for its threads (and the refusals name `adam`
//! and `researcher`). It starts one thread as each of `dev@example.com`, `chat-only@example.com` and
//! `admin@example.com`, then asserts:
//! * getMe, for each of the four users: the user, the roles that count, what they grant and the
//!   agents they are about (admin: `thread.read`, `thread.write` and `artifact.read` are `own` for it
//!   as for everyone; guest: no role in the token, so the default role);
//! * a token for another audience, no token, a bad token and only the old identity header are 401;
//! * a user sees only their own threads, and so does the administrator;
//! * the administrator is a user over their own thread and gets 404 for every read and act on
//!   another's; a user reading another's thread gets 404;
//! * `chat-only` may use the agent `chat` and no other.
//!
//! Variables: `BASE_URL` (http://127.0.0.1:${EDGE_PORT:-8080}), `TIMEOUT` (120, the seconds to
//! wait for a thread to stop), `OIDC_URL`, `RPC_TIMEOUT`.

use std::time::Duration;

use anyhow::Result;

use super::rpc::{Arg, Reply, Rpc, auth_header, error_code, frames_code};
use super::{Env, Sheet, finished, jq, of, run_message, taken, uuid, wait_state};

const DEV: &str = "dev@example.com";
const ADMIN: &str = "admin@example.com";
const CHAT_ONLY: &str = "chat-only@example.com";
const GUEST: &str = "guest@example.com";

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, sheet);
    finished(sheet, body, "rbac e2e")
}

/// `ok name: want`, else what came instead.
fn expect(sheet: &mut Sheet, name: &str, got: &str, want: &str) {
    sheet.check(
        got == want,
        &format!("{name}: {want}"),
        &format!("{name}: got '{got}', want '{want}'"),
    );
}

struct Stack<'a> {
    env: &'a Env,
    base: String,
    timeout: u64,
}

impl Stack<'_> {
    /// Calls with the header line `header`; an empty one is no credential at all.
    fn with(&self, header: &str) -> Result<Rpc> {
        let header = if header.is_empty() {
            "X-No-Credential: none"
        } else {
            header
        };
        Rpc::new(self.env, &self.base, header.into())
    }

    /// One run on `thread`: what `rpc_frames_code` printed, and the answer.
    fn run(&self, person: &Rpc, agent: &str, thread: &str, text: &str) -> Result<(String, Reply)> {
        run_message(person, agent, thread, text, "{}", self.timeout)
    }

    fn stopped(&self, person: &Rpc, thread: &str) -> Result<String> {
        wait_state(person, thread, Duration::from_secs(1), self.timeout)
    }
}

fn thread_call(person: &Rpc, procedure: &str, thread: &str) -> Result<Reply> {
    person.call(procedure, &[Arg::Text("threadId", thread)])
}

fn thread_with(person: &Rpc, procedure: &str, thread: &str, body: &str) -> Result<Reply> {
    person.call(
        procedure,
        &[Arg::Text("threadId", thread), Arg::Json("body", body)],
    )
}

fn threads(person: &Rpc) -> Result<Reply> {
    person.call("listThreads", &[Arg::Json("limit", "100")])
}

/// What jq printed of two filters, one line each, the newlines as spaces.
fn pair(input: &str, args: &[&str]) -> Result<String> {
    let out = of(input, args)?;
    Ok(if out.is_empty() {
        out
    } else {
        format!("{} ", out.replace('\n', " "))
    })
}

struct People {
    dev: Rpc,
    admin: Rpc,
    chat_only: Rpc,
    guest: Rpc,
}

fn body(env: &Env, sheet: &mut Sheet) -> Result<()> {
    let edge = format!("http://127.0.0.1:{}", env.or("EDGE_PORT", "8080"));
    let stack = Stack {
        env,
        base: env.url("BASE_URL", &edge),
        timeout: env.seconds("TIMEOUT", 120)?,
    };
    let mut headers = Vec::new();
    for email in [DEV, ADMIN, CHAT_ONLY, GUEST] {
        match auth_header(env, email) {
            Ok(header) => headers.push(header),
            Err(error) => {
                eprintln!("{error}");
                let default = format!("http://127.0.0.1:{}", env.or("MOCK_OIDC_PORT", "8099"));
                sheet.bad(&format!(
                    "a token for {email} from the mock issuer (is mock-oidc up? OIDC_URL={})",
                    env.or("OIDC_URL", &default)
                ));
                return Ok(());
            }
        }
    }
    sheet.ok("the mock issuer gave a token to each of the four users");
    let people = People {
        dev: stack.with(&headers[0])?,
        admin: stack.with(&headers[1])?,
        chat_only: stack.with(&headers[2])?,
        guest: stack.with(&headers[3])?,
    };
    get_me(sheet, &people)?;
    no_entry(&stack, sheet)?;
    let threads = one_thread_each(&stack, sheet, &people)?;
    own_threads(sheet, &people, &threads)?;
    the_administrator(&stack, sheet, &people, &threads)?;
    another_persons(sheet, &people, &threads)?;
    chat_only(&stack, sheet, &people, &threads)
}

fn get_me(sheet: &mut Sheet, people: &People) -> Result<()> {
    let own = r#"["agent.read","agent.invoke","thread.read:own","thread.write:own","thread.share","thread.delete","artifact.read:own"]"#;
    let admins = r#"["agent.read","agent.invoke","thread.read:own","thread.write:own","thread.share","thread.delete","artifact.read:own","admin"]"#;
    let all = r#"["*"]"#;
    for (who, person, email, roles, permissions, agents) in [
        ("dev (a user)", &people.dev, DEV, r#"["user"]"#, own, all),
        (
            "admin (a user who also holds admin: own threads only, ADR 0039)",
            &people.admin,
            ADMIN,
            r#"["admin"]"#,
            admins,
            all,
        ),
        (
            "chat-only (the agent chat alone)",
            &people.chat_only,
            CHAT_ONLY,
            r#"["chat-only"]"#,
            own,
            r#"["chat"]"#,
        ),
        (
            "guest (no role in the token: the default role)",
            &people.guest,
            GUEST,
            r#"["user"]"#,
            own,
            all,
        ),
    ] {
        let reply = person.call("getMe", &[])?;
        expect(
            sheet,
            &format!("getMe as {who}: status"),
            &reply.status,
            "200",
        );
        let want = of(
            "",
            &[
                "-cnS",
                "--arg",
                "user",
                email,
                "--argjson",
                "roles",
                roles,
                "--argjson",
                "perms",
                permissions,
                "--argjson",
                "read",
                agents,
                "--argjson",
                "invoke",
                agents,
                "{user: $user, roles: $roles, permissions: $perms, agents: {read: $read, invoke: $invoke}}",
            ],
        )?;
        // What a client needs of the answer, compactly: the permissions as "permission:scope".
        let (ok, shape) = jq(
            &[
                "-cS",
                r#"{user, roles, permissions: [.permissions[] | .permission + (if .scope then ":" + .scope else "" end)], agents}"#,
            ],
            &reply.body,
        )?;
        let shape = if ok {
            shape
        } else {
            format!("{shape}\nunreadable")
                .trim_start_matches('\n')
                .into()
        };
        expect(sheet, &format!("getMe as {who} says"), &shape, &want);
    }
    let reply = people.admin.call("getMe", &[])?;
    expect(
        sheet,
        "getMe names the person the token names",
        &of(&reply.body, &["-r", r#"[.email, .name] | join(" / ")"#])?,
        &format!("{ADMIN} / Admin User"),
    );
    Ok(())
}

/// What is not a token, or not for this API: 401.
fn no_entry(stack: &Stack, sheet: &mut Sheet) -> Result<()> {
    let status =
        |header: &str| -> Result<String> { Ok(stack.with(header)?.call("getMe", &[])?.status) };
    expect(sheet, "getMe with no credential", &status("")?, "401");
    expect(
        sheet,
        "getMe with a bearer that is not a token",
        &status("Authorization: Bearer not.a.token")?,
        "401",
    );
    expect(
        sheet,
        "getMe with only the old identity header (a client's X-Auth-Request-Email is no identity)",
        &status(&format!("X-Auth-Request-Email: {ADMIN}"))?,
        "401",
    );
    match auth_header(&stack.env.with("OIDC_AUDIENCE", "someone-else"), DEV) {
        Ok(wrong) => {
            expect(
                sheet,
                "getMe with a token signed by the issuer for another audience",
                &status(&wrong)?,
                "401",
            );
            let (code, _) = stack.run(&stack.with(&wrong)?, "chat", &uuid()?, "hi")?;
            expect(sheet, "runAgent chat with that token", &code, "401");
        }
        Err(error) => {
            eprintln!("{error}");
            sheet.bad(
                "a token for another audience from the mock issuer (OIDC_AUDIENCE=someone-else)",
            );
        }
    }
    Ok(())
}

struct Threads {
    dev: String,
    chat_only: String,
    admin: String,
}

/// One thread each, on the agent every role may use.
fn one_thread_each(stack: &Stack, sheet: &mut Sheet, people: &People) -> Result<Threads> {
    let threads = Threads {
        dev: uuid()?,
        chat_only: uuid()?,
        admin: uuid()?,
    };
    for (who, person, thread) in [
        ("dev", &people.dev, &threads.dev),
        ("chat-only", &people.chat_only, &threads.chat_only),
        ("admin", &people.admin, &threads.admin),
    ] {
        let (code, _) = stack.run(person, "chat", thread, "hi")?;
        expect(
            sheet,
            &format!("{who} starts a thread on chat"),
            &code,
            "200",
        );
        let state = stack.stopped(person, thread)?;
        expect(sheet, &format!("{who}'s thread ends"), &state, "done");
    }
    Ok(threads)
}

const COUNT: &str = "[.[] | select(.id == $t)] | length";

/// A user sees only their own threads.
fn own_threads(sheet: &mut Sheet, people: &People, mine: &Threads) -> Result<()> {
    let reply = threads(&people.dev)?;
    expect(sheet, "listThreads as dev: status", &reply.status, "200");
    let count = |thread: &str| of(&reply.body, &["-r", "--arg", "t", thread, COUNT]);
    expect(
        sheet,
        "dev's list holds dev's thread",
        &count(&mine.dev)?,
        "1",
    );
    expect(
        sheet,
        "dev's list holds no thread of chat-only",
        &count(&mine.chat_only)?,
        "0",
    );
    expect(
        sheet,
        "every thread of dev's list is dev's",
        &of(
            &reply.body,
            &[
                "-r",
                "--arg",
                "u",
                DEV,
                "[.[] | select(.owner != $u)] | length",
            ],
        )?,
        "0",
    );
    let reply = threads(&people.chat_only)?;
    let got = pair(
        &reply.body,
        &[
            "-r",
            "--arg",
            "a",
            &mine.chat_only,
            "--arg",
            "b",
            &mine.dev,
            "[.[] | select(.id == $a)] | length, ([.[] | select(.id == $b)] | length)",
        ],
    )?;
    expect(
        sheet,
        "chat-only's list holds chat-only's thread and not dev's",
        &got,
        "1 0 ",
    );
    Ok(())
}

/// The administrator is a user over their own threads, and reads nobody else's.
fn the_administrator(
    stack: &Stack,
    sheet: &mut Sheet,
    people: &People,
    mine: &Threads,
) -> Result<()> {
    let (admin, dev) = (&people.admin, &people.dev);
    let reply = threads(admin)?;
    expect(sheet, "listThreads as admin: status", &reply.status, "200");
    let got = pair(
        &reply.body,
        &[
            "-r",
            "--arg",
            "a",
            &mine.admin,
            "--arg",
            "b",
            &mine.dev,
            "--arg",
            "c",
            &mine.chat_only,
            "[.[] | select(.id == $a)] | length, ([.[] | select(.id == $b or .id == $c)] | length)",
        ],
    )?;
    expect(
        sheet,
        "admin's list holds admin's thread and neither dev's nor chat-only's",
        &got,
        "1 0 ",
    );
    expect(
        sheet,
        "every thread of admin's list is admin's",
        &of(
            &reply.body,
            &[
                "-r",
                "--arg",
                "u",
                ADMIN,
                "[.[] | select(.owner != $u)] | length",
            ],
        )?,
        "0",
    );
    let own = thread_call(admin, "getThread", &mine.admin)?;
    expect(sheet, "admin reads their own thread", &own.status, "200");
    expect(
        sheet,
        "  the thread says its owner",
        &of(&own.body, &["-r", ".owner"])?,
        ADMIN,
    );
    expect(
        sheet,
        "admin exports their own thread",
        &admin.export_coded(&mine.admin)?.0,
        "200",
    );
    let renamed = thread_with(admin, "patchThread", &mine.admin, r#"{"title": "mine"}"#)?;
    expect(
        sheet,
        "admin renames their own thread",
        &renamed.status,
        "200",
    );

    // Another person's thread does not exist for the administrator: 404 on every read and act.
    let before = thread_call(dev, "getThread", &mine.dev)?;
    let dev_seq = taken(&before.body, &["-r", ".lastSeq"])?;
    for thread in [&mine.dev, &mine.chat_only, &uuid()?] {
        expect(
            sheet,
            &format!("admin reads thread {thread} (getThread)"),
            &thread_call(admin, "getThread", thread)?.status,
            "404",
        );
    }
    expect(
        sheet,
        "admin exports dev's thread",
        &admin.export_coded(&mine.dev)?.0,
        "404",
    );
    expect(
        sheet,
        "admin reads dev's branches",
        &thread_call(admin, "listBranches", &mine.dev)?.status,
        "404",
    );
    let followed = admin.frames(
        "connectThread",
        &[Arg::Text("threadId", &mine.dev)],
        Some(30),
    )?;
    expect(
        sheet,
        "admin follows dev's thread over AG-UI (connectThread): refused",
        &frames_code(&followed),
        "refused",
    );
    let (code, _) = stack.run(admin, "chat", &mine.dev, "hello from the administrator")?;
    expect(
        sheet,
        "admin sends dev's thread a message (runAgent chat): refused",
        &code,
        "refused",
    );
    let patched = thread_with(
        admin,
        "patchThread",
        &mine.dev,
        r#"{"title": "taken over"}"#,
    )?;
    expect(
        sheet,
        "admin renames dev's thread (PATCH): refused",
        &patched.status,
        "404",
    );
    expect(
        sheet,
        "admin cancels dev's thread: refused",
        &thread_call(admin, "cancelThread", &mine.dev)?.status,
        "404",
    );
    expect(
        sheet,
        "admin forks dev's thread: refused",
        &thread_with(admin, "forkThread", &mine.dev, r#"{"after": 1}"#)?.status,
        "404",
    );
    let after = thread_call(dev, "getThread", &mine.dev)?;
    expect(
        sheet,
        "dev's thread was left as it was (still done, not retitled)",
        &of(
            &after.body,
            &["-r", r#"[.state, (.title == "taken over")] | join(" ")"#],
        )?,
        "done false",
    );
    expect(
        sheet,
        "  and its log is as long as before",
        &of(&after.body, &["-r", ".lastSeq"])?,
        &dev_seq,
    );
    Ok(())
}

/// A user reading another user's thread: 404, as for a thread that does not exist.
fn another_persons(sheet: &mut Sheet, people: &People, mine: &Threads) -> Result<()> {
    let nothing = uuid()?;
    for (name, person, thread) in [
        ("chat-only reads dev's thread", &people.chat_only, &mine.dev),
        ("dev reads admin's thread", &people.dev, &mine.admin),
        ("dev reads chat-only's thread", &people.dev, &mine.chat_only),
        (
            "dev reads a thread that does not exist",
            &people.dev,
            &nothing,
        ),
    ] {
        let reply = thread_call(person, "getThread", thread)?;
        expect(sheet, name, &reply.status, "404");
    }
    Ok(())
}

/// `chat-only`: the agent chat and no other.
fn chat_only(stack: &Stack, sheet: &mut Sheet, people: &People, mine: &Threads) -> Result<()> {
    let person = &people.chat_only;
    let (code, reply) = stack.run(person, "adam", &uuid()?, "hi")?;
    expect(
        sheet,
        "chat-only starts a thread on adam (runAgent adam): refused",
        &code,
        "refused",
    );
    expect(sheet, "  the code", &error_code(&reply.body)?, "forbidden");
    let (code, _) = stack.run(person, "researcher", &uuid()?, "hi")?;
    expect(
        sheet,
        "chat-only starts a thread on researcher: refused",
        &code,
        "refused",
    );
    let (code, _) = stack.run(person, "chat", &mine.chat_only, "hi again")?;
    expect(
        sheet,
        "chat-only goes on in its own thread on chat",
        &code,
        "200",
    );
    let listed = person.call("listAgents", &[])?;
    expect(
        sheet,
        "listAgents as chat-only: status",
        &listed.status,
        "200",
    );
    expect(
        sheet,
        "chat-only is listed the agent chat and no other",
        &of(&listed.body, &["-r", r#"[.[].id] | join(" ")"#])?,
        "chat",
    );
    let listed = people.dev.call("listAgents", &[])?;
    expect(
        sheet,
        "listAgents as dev lists adam, the chat and the researcher",
        &of(
            &listed.body,
            &[
                "-r",
                r#"[.[].id] | map(select(. == "adam" or . == "chat" or . == "researcher")) | join(" ")"#,
            ],
        )?,
        "adam chat researcher",
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::super::testing::answering;
    use super::*;

    fn scenario(base: &str, sheet: &mut Sheet) -> Result<i32> {
        let env = Env::of(&[
            ("BASE_URL", base),
            ("OIDC_URL", base),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "1"),
        ]);
        run(&env, sheet)
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = answering(|_, path| {
            let body = if path == "/token" {
                r#"{"access_token":"t"}"#
            } else {
                r#"{"state":"done"}"#
            };
            (200, body.to_string())
        })?;
        let mut sheet = Sheet::new();
        assert_eq!(scenario(&base, &mut sheet)?, 1);
        assert!(
            sheet
                .lines
                .iter()
                .any(|l| l == "FAIL getMe with no credential: got '200', want '401'"),
            "{:?}",
            sheet.lines
        );
        assert_eq!(
            sheet.lines.last().map(String::as_str),
            Some("rbac e2e FAILED")
        );
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_fails_at_the_time_limit() -> Result<()> {
        // connectThread has 30 s of its own, so it alone is answered.
        let base = answering(|_, path| {
            if !path.ends_with("connectThread") {
                std::thread::sleep(Duration::from_secs(120));
            }
            (403, "{}".to_string())
        })?;
        let env = Env::of(&[
            ("BASE_URL", &base),
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "1"),
        ]);
        let mut sheet = Sheet::new();
        let started = Instant::now();
        assert_ne!(run(&env, &mut sheet)?, 0);
        assert!(sheet.failed);
        assert!(
            started.elapsed() < Duration::from_secs(70),
            "{:?}",
            started.elapsed()
        );
        Ok(())
    }

    #[test]
    fn an_issuer_that_never_answers_is_a_failure() -> Result<()> {
        let mut sheet = Sheet::new();
        assert_eq!(scenario("http://127.0.0.1:1", &mut sheet)?, 1);
        assert!(sheet.lines[0].starts_with("FAIL a token for dev@example.com"));
        Ok(())
    }
}
