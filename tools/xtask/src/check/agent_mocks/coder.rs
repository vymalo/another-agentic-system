//! The coder's model, `mock-coder` on `mock-openai`: `[mock:share]` (dev/wiremock/coder-share, ours;
//! the other scripts of that mock are adam-rs's, vendored: the coder makes three files, shares them
//! and places two of them in a surface, and what it writes is compared with
//! dev/wiremock/coder-share/files/, the one source of the bytes), `[mock:tier]`
//! (cargo xtask dev e2e tier-real), `[mock:person]` (cargo xtask dev e2e person), `[mock:upload]` (`ci upload-e2e`) and `[mock:commands]`
//! (cargo xtask dev e2e commands). It speaks the Responses wire (adam-rs 0.24.0), so it has its own helpers;
//! each turn is told by the call ids of the history, and each has an SSE twin.

use std::path::Path;

use anyhow::Result;

use super::{Run, curl, exec, jq, jqc, jqr, must_curl, pipe, text};
use crate::util::{Cmd, root};

/// An item of the `input` of a request.
fn ruser(content: &str) -> Result<String> {
    pipe(
        "jq",
        &[
            "-cn",
            "--arg",
            "t",
            content,
            r#"{type: "message", role: "user", content: $t}"#,
        ],
        "",
    )
}

fn rcall(id: &str, name: &str) -> Result<String> {
    pipe(
        "jq",
        &[
            "-cn",
            "--arg",
            "id",
            id,
            "--arg",
            "n",
            name,
            r#"{type: "function_call", call_id: $id, name: $n, arguments: "{}"}"#,
        ],
        "",
    )
}

fn rresult(id: &str, output: &str) -> Result<String> {
    pipe(
        "jq",
        &[
            "-cn",
            "--arg",
            "id",
            id,
            "--arg",
            "o",
            output,
            r#"{type: "function_call_output", call_id: $id, output: $o}"#,
        ],
        "",
    )
}

/// The input after the results of the calls `prefix-1` to `prefix-n`.
fn history(prefix: &str, words: &str, n: u32) -> Result<String> {
    let mut items = words.to_string();
    for i in 1..=n {
        let id = format!("{prefix}-{i}");
        items = format!(
            "{items}, {}, {}",
            rcall(&id, "some_tool")?,
            rresult(&id, "ok")?
        );
    }
    Ok(format!("[{items}]"))
}

fn rbody(input: &str) -> Result<String> {
    pipe(
        "jq",
        &[
            "-cn",
            "--argjson",
            "input",
            input,
            r#"{model: "mock-coder", instructions: "You are the coder.", input: $input}"#,
        ],
        "",
    )
}

/// `[.type, .call_id, .name]` of a turn.
fn tool_of(turn: &str) -> Result<String> {
    jqr(turn, r#"[.type, .call_id, .name] | join(" | ")"#)
}

/// The arguments of a turn's call.
fn args_of(turn: &str) -> Result<String> {
    jqc(turn, ".arguments | fromjson")
}

/// The base64 of the command `printf '%s' '<base64>' | base64 -d > square.png`, line by line.
fn png_payload(command: &str) -> String {
    let lines: Vec<&str> = command
        .lines()
        .filter_map(|l| {
            let data = l
                .strip_prefix("printf '%s' '")?
                .strip_suffix("' | base64 -d > square.png")?;
            data.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b))
                .then_some(data)
        })
        .collect();
    lines.join("\n")
}

/// `jq -j <filter>`: the bytes of a string, nothing added.
fn jq_bytes(input: &str, filter: &str) -> Result<Vec<u8>> {
    Ok(exec("jq", &["-j", filter], input.as_bytes())?.1)
}

/// `same` when the bytes are those of the file.
fn compared(bytes: &[u8], file: &Path) -> &'static str {
    if std::fs::read(file).is_ok_and(|f| f == bytes) {
        "same"
    } else {
        "different"
    }
}

impl Run {
    /// The turn the coder's model answers for that input: `.output[0]`.
    fn rturn(&self, input: &str) -> Result<String> {
        jqc(&self.rsend(&rbody(input)?)?, ".output[0]")
    }

    fn rsend(&self, body: &str) -> Result<String> {
        let url = format!("{}/v1/responses", self.coder);
        curl(
            &[
                "-sS",
                "-X",
                "POST",
                &url,
                "-H",
                "content-type: application/json",
                "--data-binary",
                "@-",
            ],
            body,
        )
    }

    fn rstream(&self, input: &str) -> Result<String> {
        self.rsend(&jqc(&rbody(input)?, ". + {stream: true}")?)
    }

    fn rcode(&self, body: &str) -> Result<String> {
        let url = format!("{}/v1/responses", self.coder);
        super::http_code(
            &[
                "-X",
                "POST",
                &url,
                "-H",
                "content-type: application/json",
                "--data-binary",
                body,
            ],
            "",
        )
    }

    /// The stream's last event, `response.completed`, holds the same output as the plain answer.
    fn rtwin(&mut self, what: &str, input: &str) -> Result<()> {
        let stream = super::events(&self.rstream(input)?);
        let got = jq(
            &["-sc"],
            r#"[.[] | select(.type == "response.completed")] | last | .response.output"#,
            &stream,
        )?;
        let want = jqc(&self.rsend(&rbody(input)?)?, ".output")?;
        self.check(
            &format!("twin, {what}: the stream completes with the plain answer"),
            &got,
            &want,
        );
        Ok(())
    }

    /// The SHA-256 of a file, in hex.
    fn sha256_of_file(&self, file: &Path) -> Result<String> {
        let bytes = std::fs::read(file)?;
        let (_, out) = exec(self.sha256[0], &self.sha256[1..], &bytes)?;
        Ok(text(&out).split(' ').next().unwrap_or_default().to_string())
    }

    /// The code of a request nobody scripted, with the ids of a script in its history.
    fn off_script(&self, prefix: &str) -> Result<String> {
        let input = format!(
            "[{}, {}, {}]",
            ruser("something nobody scripted")?,
            rcall(&format!("{prefix}-1"), "x")?,
            rresult(&format!("{prefix}-1"), "ok")?
        );
        self.rcode(&rbody(&input)?)
    }
}

pub(super) fn run(r: &mut Run) -> Result<()> {
    let coder = r.coder.clone();
    let health_url = format!("{coder}/__admin/health");
    println!("== {coder} (the coder's model mock: the [mock:share] script)");
    if r.coder_optional
        && !Cmd::new("curl")
            .args(["-fsS", "--max-time", "5", &health_url])
            .capture()
            .is_ok_and(|(code, _, _)| code == 0)
    {
        println!(
            "skip  the [mock:share] script: nothing answers at {coder} (and no CODER_MODEL_URL was given)"
        );
        return Ok(());
    }
    let health = curl(
        &["-sS", "-o", "/dev/null", "-w", "%{http_code}", &health_url],
        "",
    )?;
    r.check("coder model mock: health", &health, "200");
    let requests = format!("{coder}/__admin/requests");
    let empty = || must_curl(&["-sS", "-X", "DELETE", &requests, "-o", "/dev/null"]);
    empty()?;

    share(r)?;
    tier(r)?;
    person(r)?;
    upload(r)?;
    commands(r)?;
    let answer = jqr(
        &curl(&["-fsS", &format!("{requests}/unmatched")], "")?,
        ".requests | length",
    )?;
    r.check(
        "the coder's mock matched every request of these checks",
        &answer,
        "0",
    );
    empty()
}

fn share(r: &mut Run) -> Result<()> {
    let files = root().join("dev/wiremock/coder-share/files");
    let words = ruser("[mock:share] make me a chart, a picture and a report, and show them")?;
    let input = |n: u32| history("sh-call", &words, n);
    let turn = |r: &Run, n: u32| r.rturn(&input(n)?);

    let t0 = turn(r, 0)?;
    r.check(
        "mock-coder [mock:share]: the first turn starts a scratch project (sh-call-1)",
        &tool_of(&t0)?,
        "function_call | sh-call-1 | start_scratch",
    );
    let t1 = turn(r, 1)?;
    r.check(
        "mock-coder [mock:share]: then it writes chart.svg (sh-call-2)",
        &tool_of(&t1)?,
        "function_call | sh-call-2 | write_file",
    );
    let svg = jq_bytes(&args_of(&t1)?, ".content")?;
    let path = jqr(&args_of(&t1)?, ".path")?;
    r.check(
        "mock-coder [mock:share]: chart.svg is the fixture file byte for byte (an SVG with a script and two handlers)",
        &format!("{} {path}", compared(&svg, &files.join("chart.svg"))),
        "same chart.svg",
    );
    let t2 = turn(r, 2)?;
    r.check(
        "mock-coder [mock:share]: then report.json (sh-call-3)",
        &tool_of(&t2)?,
        "function_call | sh-call-3 | write_file",
    );
    let report = jq_bytes(&args_of(&t2)?, ".content")?;
    let path = jqr(&args_of(&t2)?, ".path")?;
    r.check(
        "mock-coder [mock:share]: report.json is the fixture file byte for byte",
        &format!("{} {path}", compared(&report, &files.join("report.json"))),
        "same report.json",
    );
    let t3 = turn(r, 3)?;
    r.check(
        "mock-coder [mock:share]: then it makes square.png with a command (run, sh-call-4)",
        &tool_of(&t3)?,
        "function_call | sh-call-4 | run",
    );
    let payload = png_payload(&jqr(&args_of(&t3)?, ".command")?);
    let (_, png) = exec("base64", &["-d"], payload.as_bytes())?;
    r.check(
        "mock-coder [mock:share]: the command decodes to the fixture PNG byte for byte",
        compared(&png, &files.join("square.png")),
        "same",
    );
    for (n, id, file, name) in [
        (4, "sh-call-5", "chart.svg", "Chart"),
        (5, "sh-call-6", "square.png", "Square"),
        (6, "sh-call-7", "report.json", "Report"),
    ] {
        let answer = jqr(
            &turn(r, n)?,
            r#"[.call_id, .name, (.arguments | fromjson | .path + " " + .name)] | join(" | ")"#,
        )?;
        r.check(
            &format!("mock-coder [mock:share]: it shares {file} as {name} ({id})"),
            &answer,
            &format!("{id} | share_file | {file} {name}"),
        );
    }
    let t7 = turn(r, 7)?;
    r.check(
        "mock-coder [mock:share]: then it reads which components the screen has (ui_catalog, sh-call-8)",
        &tool_of(&t7)?,
        "function_call | sh-call-8 | ui_catalog",
    );
    let t8 = turn(r, 8)?;
    let answer = jqr(
        &t8,
        r#"[.type, .call_id, .name, (.arguments | fromjson | [.blocks[].component] | join("+"))] | join(" | ")"#,
    )?;
    r.check(
        "mock-coder [mock:share]: then it shows (sh-call-9): a Text and two Images",
        &answer,
        "function_call | sh-call-9 | show | Text+Image+Image",
    );
    let svg_sha = r.sha256_of_file(&files.join("chart.svg"))?;
    let png_sha = r.sha256_of_file(&files.join("square.png"))?;
    let answer = jqr(
        &args_of(&t8)?,
        r#"[.blocks[] | select(.component == "Image") | .artifact + ":" + ((.alt | length > 0) | tostring)] | join(" ")"#,
    )?;
    r.check(
        "mock-coder [mock:share]: the Images name the files by the SHA-256 of the fixtures (the SVG, then the PNG), each with an alt",
        &answer,
        &format!("{svg_sha}:true {png_sha}:true"),
    );
    let answer = jqr(
        &turn(r, 9)?,
        r#"[.type, (.content[0].text | contains("chart.svg") and contains("square.png") and contains("report.json") | tostring)] | join(" | ")"#,
    )?;
    r.check(
        "mock-coder [mock:share]: once show is answered it says what it made, in words",
        &answer,
        "message | true",
    );
    let answer = r.off_script("sh-call")?;
    r.check(
        "mock-coder [mock:share]: a conversation without the keyword never gets this script (the vendored 404 stays for an off-script request)",
        &answer,
        "404",
    );
    // The twins: the stream completes with the plain answer, the arguments of a long call arrive in
    // pieces.
    for n in 0..=9 {
        r.rtwin(&format!("mock-coder [mock:share], turn {n}"), &input(n)?)?;
    }
    let stream = r.rstream(&input(8)?)?;
    let deltas = stream
        .lines()
        .filter(|l| l.starts_with("event: response.function_call_arguments.delta"))
        .count();
    r.check(
        "twin, mock-coder [mock:share], show: the arguments of the call arrive in several deltas",
        &(deltas > 2).to_string(),
        "true",
    );
    Ok(())
}

/// `[mock:tier]` (dev/wiremock/coder-tier): start_scratch, write_file note.txt, an answer. The same
/// whatever the tier of the message: it is the coder, not the script, that refuses the write at
/// `plan`.
fn tier(r: &mut Run) -> Result<()> {
    let words = ruser("[mock:tier] write note.txt")?;
    let input = |n: u32| history("tier-call", &words, n);
    let turn = |r: &Run, n: u32| r.rturn(&input(n)?);
    r.check(
        "mock-coder [mock:tier]: the first turn starts a scratch project (tier-call-1)",
        &tool_of(&turn(r, 0)?)?,
        "function_call | tier-call-1 | start_scratch",
    );
    let answer = jqr(
        &turn(r, 1)?,
        r#"[.type, .call_id, .name, (.arguments | fromjson | .path)] | join(" | ")"#,
    )?;
    r.check(
        "mock-coder [mock:tier]: then it writes note.txt (tier-call-2)",
        &answer,
        "function_call | tier-call-2 | write_file | note.txt",
    );
    let answer = jqr(
        &turn(r, 2)?,
        r#"[.type, (.content[0].text | length > 0 | tostring)] | join(" | ")"#,
    )?;
    r.check(
        "mock-coder [mock:tier]: then it answers in words, whatever the two results said",
        &answer,
        "message | true",
    );
    let answer = r.off_script("tier-call")?;
    r.check(
        "mock-coder [mock:tier]: a conversation without the keyword never gets this script",
        &answer,
        "404",
    );
    for n in 0..=2 {
        r.rtwin(&format!("mock-coder [mock:tier], turn {n}"), &input(n)?)?;
    }
    Ok(())
}

/// `[mock:person]` (dev/wiremock/coder-person): prepare_workspace, write_file, run_checks,
/// commit_and_push, open_pull_request, an answer. What a refusal of the coder says turns it: a
/// refused clone or push is answered in words, a rejected token is tried once more.
fn person(r: &mut Run) -> Result<()> {
    /// What it does, the calls so far (an id and what its tool answered), and the turn wanted.
    type Turn<'a> = (&'a str, &'a [(&'a str, &'a str)], &'a str);
    const NOT: &str = "Not done for http://git-server:8080/local/sandbox.git: ";
    let words = ruser(
        "[mock:person] In http://git-server:8080/local/sandbox.git, add hello.txt containing hello.",
    )?;
    // The input after `calls`, each an id and what its tool answered.
    let input = |calls: &[(&str, &str)]| -> Result<String> {
        let mut items = words.clone();
        for (id, said) in calls {
            items = format!(
                "{items}, {}, {}",
                rcall(id, "some_tool")?,
                rresult(id, said)?
            );
        }
        Ok(format!("[{items}]"))
    };
    let rejected = format!("{NOT}GitHub does not accept the person's token.");
    let unlinked = format!("{NOT}the person has not linked a GitHub account.");
    let read_only = format!("{NOT}the person may not write this repository.");
    let ready = ("person-call-1", "Worktree ready.");
    let pushed = [
        ready,
        ("person-call-2", "ok"),
        ("person-call-3", "ok"),
        ("person-call-4", "pushed"),
        ("person-call-5", "opened"),
    ];
    let not_pushed = [
        pushed[0],
        pushed[1],
        pushed[2],
        ("person-call-4", &*read_only),
    ];
    let again = ("person-call-1", &*rejected);
    let turns: [Turn; 10] = [
        (
            "first it prepares the workspace",
            &[],
            "function_call | person-call-1 | prepare_workspace",
        ),
        (
            "then it writes a file",
            &pushed[..1],
            "function_call | person-call-2 | write_file",
        ),
        (
            "then it runs the checks",
            &pushed[..2],
            "function_call | person-call-3 | run_checks",
        ),
        (
            "then it pushes",
            &pushed[..3],
            "function_call | person-call-4 | commit_and_push",
        ),
        (
            "then it opens a pull request",
            &pushed[..4],
            "function_call | person-call-5 | open_pull_request",
        ),
        ("then it answers in words", &pushed, "message |  | "),
        (
            "a refused clone is answered in words",
            &[("person-call-1", &unlinked)],
            "message |  | ",
        ),
        (
            "a refused push is answered in words",
            &not_pushed,
            "message |  | ",
        ),
        (
            "a rejected token is tried again",
            &[again],
            "function_call | person-again-1 | prepare_workspace",
        ),
        (
            "and only once",
            &[again, ("person-again-1", &rejected)],
            "message |  | ",
        ),
    ];
    for (what, calls, want) in turns {
        let input = input(calls)?;
        let answer = tool_of(&r.rturn(&input)?)?;
        r.check(&format!("mock-coder [mock:person]: {what}"), &answer, want);
        r.rtwin(&format!("mock-coder [mock:person], {what}"), &input)?;
    }
    let answer = r.off_script("person-call")?;
    r.check(
        "mock-coder [mock:person]: a conversation without the keyword never gets this script",
        &answer,
        "404",
    );
    Ok(())
}

/// `[mock:upload]` (dev/wiremock/coder-upload): start_scratch, run (makes big.bin, 11 MiB),
/// share_file, an answer.
fn upload(r: &mut Run) -> Result<()> {
    let words = ruser("[mock:upload] make an 11 MiB file and share it with me")?;
    let input = |n: u32| history("uc-call", &words, n);
    let turn = |r: &Run, n: u32| r.rturn(&input(n)?);
    r.check(
        "mock-coder [mock:upload]: the first turn starts a scratch project (uc-call-1)",
        &tool_of(&turn(r, 0)?)?,
        "function_call | uc-call-1 | start_scratch",
    );
    r.check(
        "mock-coder [mock:upload]: then it makes big.bin with a command (run, uc-call-2)",
        &tool_of(&turn(r, 1)?)?,
        "function_call | uc-call-2 | run",
    );
    // The command writes the bytes the scenario computes the hash of: 11 MiB of 0xff.
    let answer = jqr(&turn(r, 1)?, ".arguments | fromjson | .command")?;
    r.check(
        "mock-coder [mock:upload]: the command is the one cargo xtask ci upload-e2e repeats (11534336 bytes of 0xff)",
        &answer,
        r"head -c 11534336 /dev/zero | tr '\0' '\377' > big.bin",
    );
    let answer = jqr(
        &turn(r, 2)?,
        r#"[.call_id, .name, (.arguments | fromjson | .path + " " + .name)] | join(" | ")"#,
    )?;
    r.check(
        "mock-coder [mock:upload]: then it shares big.bin as Big file (uc-call-3)",
        &answer,
        "uc-call-3 | share_file | big.bin Big file",
    );
    let answer = jqr(
        &turn(r, 3)?,
        r#"[.type, (.content[0].text | contains("big.bin") | tostring)] | join(" | ")"#,
    )?;
    r.check(
        "mock-coder [mock:upload]: then it answers in words, naming the file",
        &answer,
        "message | true",
    );
    let answer = r.off_script("uc-call")?;
    r.check(
        "mock-coder [mock:upload]: a conversation without the keyword never gets this script",
        &answer,
        "404",
    );
    for n in 0..=3 {
        r.rtwin(&format!("mock-coder [mock:upload], turn {n}"), &input(n)?)?;
    }
    Ok(())
}

/// `[mock:commands]` (dev/wiremock/coder-commands, ours): one plain answer to a first turn.
fn commands(r: &mut Run) -> Result<()> {
    let input = format!("[{}]", ruser("/explain acme/app [mock:commands] nonce")?);
    let answer = jqr(
        &r.rturn(&input)?,
        r#"[.type, (.content[0].text | startswith("Done:") | tostring)] | join(" | ")"#,
    )?;
    r.check(
        "mock-coder [mock:commands]: a first turn is answered in words and stops, no tool is called",
        &answer,
        "message | true",
    );
    r.rtwin("mock-coder [mock:commands]", &input)
}

#[cfg(test)]
mod tests {
    use super::{compared, png_payload};

    #[test]
    fn the_png_payload_is_read_from_the_command_only() {
        let command = "printf '%s' 'QUJD+/=' | base64 -d > square.png";
        assert_eq!(png_payload(command), "QUJD+/=");
        assert_eq!(
            png_payload("printf '%s' 'a b' | base64 -d > square.png"),
            ""
        );
        assert_eq!(png_payload("echo"), "");
    }

    #[test]
    fn a_file_that_differs_or_is_gone_is_different() {
        let dir = crate::util::scratch("agent-mocks-compare");
        let file = dir.join("f");
        std::fs::write(&file, "abc").unwrap();
        assert_eq!(compared(b"abc", &file), "same");
        assert_eq!(compared(b"abd", &file), "different");
        assert_eq!(compared(b"abc", &dir.join("none")), "different");
    }
}
