//! Waits for the image one image workflow pushed for a commit, and prints its digest (ADR 0106,
//! .github/workflows/release.yml).
//!
//! `ci wait-for-image <orchestrator.yml|web.yml> <image> <commit> [seconds]`
//!
//! The registry decides, not the run's conclusion: `<image>:sha-<7 of commit>` there means the run
//! pushed it. While that commit's run on main is still going, the job waits (60 s between looks,
//! at most `seconds`, default 9600). It stops with exit 1 as soon as the run is over and the tag
//! is missing (a red check, a cancelled run), or when no run exists after 20 minutes. A `gh` call
//! that fails is no news: the wait goes on until `seconds` are over. Release pull
//! requests use it so that their check is pending while the image builds and red only when the
//! image will not come.
//!
//! Needs docker buildx and gh (GH_TOKEN, `actions: read`). GITHUB_REPOSITORY names the repository.

use anyhow::{Context, Result, bail};

use crate::util::Cmd;

const LOOK_EVERY: u64 = 60;
const NO_RUN_FOR: u64 = 1200;
pub const DEFAULT_SECONDS: u64 = 9600;

/// The newest push run of the workflow for the commit.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub id: String,
    pub status: String,
    pub conclusion: String,
}

/// What the wait asks of the world, so the loop can be tested without a registry or a clock.
pub trait World {
    /// The digest of `reference`, or what the registry said when it has none.
    fn digest_of(&mut self, reference: &str) -> Result<String, String>;
    fn latest_run(&mut self, workflow: &str, commit: &str) -> Result<Option<Run>>;
    /// Seconds since the wait began.
    fn elapsed(&self) -> u64;
    fn sleep(&mut self, secs: u64);
}

/// `<image>:sha-<first 7 of the commit>`.
pub fn image_ref(image: &str, commit: &str) -> String {
    let short: String = commit.chars().take(7).collect();
    format!("{image}:sha-{short}")
}

/// The string at the top level of a JSON object under `key`: the `digest` of a manifest, not the
/// `digest` of a layer or of a manifest it lists.
pub fn top_level_string(json: &str, key: &str) -> Option<String> {
    let b = json.as_bytes();
    let mut i = 0;
    let mut depth = 0usize;
    let mut last: Option<String> = None; // the string just read at depth 1, a candidate key
    while i < b.len() {
        match b[i] {
            b'{' | b'[' => {
                depth += 1;
                last = None;
                i += 1;
            }
            b'}' | b']' => {
                depth = depth.saturating_sub(1);
                last = None;
                i += 1;
            }
            b'"' => {
                let (s, next) = read_string(json, i)?;
                i = next;
                if depth == 1 {
                    let mut j = i;
                    while j < b.len() && b[j].is_ascii_whitespace() {
                        j += 1;
                    }
                    if b.get(j) == Some(&b':') {
                        last = Some(s);
                    } else if last.as_deref() == Some(key) {
                        return Some(s);
                    } else {
                        last = None;
                    }
                }
            }
            b':' | b' ' | b'\t' | b'\r' | b'\n' => i += 1,
            b',' => {
                last = None;
                i += 1;
            }
            _ => {
                // a number, true, false or null: not a string value
                if depth == 1 && last.as_deref() == Some(key) {
                    return None;
                }
                i += 1;
            }
        }
    }
    None
}

/// The string literal that starts at `start` (a quote), and the index after it.
fn read_string(json: &str, start: usize) -> Option<(String, usize)> {
    let mut out = String::new();
    let mut chars = json[start + 1..].char_indices();
    while let Some((k, c)) = chars.next() {
        match c {
            '"' => return Some((out, start + 1 + k + 1)),
            '\\' => match chars.next()?.1 {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                e => out.push(e),
            },
            _ => out.push(c),
        }
    }
    None
}

/// The run line `gh` prints: `<id> <status> <conclusion>`; the conclusion is empty while it runs.
pub fn parse_run(line: &str) -> Option<Run> {
    let mut it = line.split_whitespace();
    Some(Run {
        id: it.next()?.to_string(),
        status: it.next()?.to_string(),
        conclusion: it.next().unwrap_or("").to_string(),
    })
}

fn timed_out(reference: &str, limit: u64) -> anyhow::Error {
    let why = format!("{reference} did not appear within {limit} seconds");
    eprintln!("::error::{why}");
    anyhow::anyhow!(why)
}

/// The wait itself. Returns the digest.
pub fn wait(
    world: &mut impl World,
    workflow: &str,
    image: &str,
    commit: &str,
    limit: u64,
) -> Result<String> {
    let reference = image_ref(image, commit);
    loop {
        if let Ok(d) = world.digest_of(&reference) {
            return Ok(d);
        }
        let now = world.elapsed();
        // A failed `gh` call is no news: it says nothing about the run, so only the limit ends a wait on it.
        let run = match world.latest_run(workflow, commit) {
            Ok(run) => run,
            Err(e) => {
                eprintln!("::warning::cannot look for the run of {workflow} ({e:#})");
                if now > limit {
                    return Err(timed_out(&reference, limit));
                }
                world.sleep(LOOK_EVERY);
                continue;
            }
        };
        match &run {
            None if now > NO_RUN_FOR => {
                eprintln!(
                    "::error::no run of {workflow} on a push of {commit} after 20 minutes: start it, then re-run this check"
                );
                bail!("no run of {workflow} for {commit}");
            }
            Some(r) if r.status == "completed" => {
                // The run may have pushed between the look above and its end.
                let err = match world.digest_of(&reference) {
                    Ok(d) => return Ok(d),
                    Err(e) => e,
                };
                eprintln!(
                    "::error::{workflow} run {} for {commit} ended '{}' and {reference} is not in the registry ({}). Re-run its failed jobs, then re-run this check. Do not merge the release before.",
                    r.id,
                    r.conclusion,
                    err.trim_end()
                );
                bail!("{reference} is not in the registry");
            }
            _ => {}
        }
        if now > limit {
            return Err(timed_out(&reference, limit));
        }
        let seen = match &run {
            Some(r) => format!("{} {} {}", r.id, r.status, r.conclusion),
            None => "no run yet".to_string(),
        };
        eprintln!("waiting for {reference} ({workflow}: {seen})");
        world.sleep(LOOK_EVERY);
    }
}

/// The real registry, GitHub and clock.
struct Live {
    repository: String,
    started: std::time::Instant,
}

impl World for Live {
    fn digest_of(&mut self, reference: &str) -> Result<String, String> {
        let (code, out, err) = Cmd::new("docker")
            .args([
                "buildx",
                "imagetools",
                "inspect",
                reference,
                "--format",
                "{{json .Manifest}}",
            ])
            .capture()
            .map_err(|e| format!("{e:#}"))?;
        if code != 0 {
            return Err(err);
        }
        top_level_string(&out, "digest").ok_or(err)
    }

    fn latest_run(&mut self, workflow: &str, commit: &str) -> Result<Option<Run>> {
        let out = Cmd::new("gh")
            .args([
                "run",
                "list",
                "--repo",
                &self.repository,
                "--workflow",
                workflow,
                "--commit",
                commit,
            ])
            .args([
                "--event",
                "push",
                "--limit",
                "1",
                "--json",
                "databaseId,status,conclusion",
            ])
            .args([
                "--jq",
                r#".[0] | select(.) | "\(.databaseId) \(.status) \(.conclusion)""#,
            ])
            .output()?;
        Ok(parse_run(out.trim()))
    }

    fn elapsed(&self) -> u64 {
        self.started.elapsed().as_secs()
    }

    fn sleep(&mut self, secs: u64) {
        std::thread::sleep(std::time::Duration::from_secs(secs));
    }
}

pub fn run(workflow: &str, image: &str, commit: &str, seconds: u64) -> Result<()> {
    let repository = std::env::var("GITHUB_REPOSITORY")
        .ok()
        .filter(|r| !r.is_empty())
        .context("GITHUB_REPOSITORY is not set")?;
    let mut live = Live {
        repository,
        started: std::time::Instant::now(),
    };
    let digest = wait(&mut live, workflow, image, commit, seconds)?;
    println!("{digest}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scripted world: the digest answers, the runs seen and a clock that sleeping advances.
    struct Fake {
        digests: Vec<Result<String, String>>,
        runs: Vec<Option<Run>>,
        now: u64,
        asked: Vec<String>,
        /// How many of the next looks at the runs fail, as a `gh` call does.
        failures: u64,
    }

    impl Fake {
        fn new(digests: Vec<Result<String, String>>, runs: Vec<Option<Run>>) -> Self {
            Fake {
                digests,
                runs,
                now: 0,
                asked: vec![],
                failures: 0,
            }
        }
    }

    impl World for Fake {
        fn digest_of(&mut self, reference: &str) -> Result<String, String> {
            self.asked.push(reference.to_string());
            if self.digests.len() > 1 {
                self.digests.remove(0)
            } else {
                self.digests[0].clone()
            }
        }
        fn latest_run(&mut self, _: &str, _: &str) -> Result<Option<Run>> {
            if self.failures > 0 {
                self.failures -= 1;
                bail!("gh failed (exit 1)");
            }
            Ok(if self.runs.len() > 1 {
                self.runs.remove(0)
            } else {
                self.runs[0].clone()
            })
        }
        fn elapsed(&self) -> u64 {
            self.now
        }
        fn sleep(&mut self, secs: u64) {
            self.now += secs;
        }
    }

    fn run_of(status: &str, conclusion: &str) -> Option<Run> {
        Some(Run {
            id: "7".into(),
            status: status.into(),
            conclusion: conclusion.into(),
        })
    }

    fn miss() -> Result<String, String> {
        Err("not found".to_string())
    }

    const D: &str = "sha256:1111111111111111111111111111111111111111111111111111111111111111";

    #[test]
    fn the_tag_is_the_first_seven_of_the_commit() {
        assert_eq!(
            image_ref("ghcr.io/x/web", "0123456789abcdef"),
            "ghcr.io/x/web:sha-0123456"
        );
    }

    #[test]
    fn an_image_that_is_there_returns_at_once() {
        let mut w = Fake::new(vec![Ok(D.to_string())], vec![None]);
        assert_eq!(wait(&mut w, "web.yml", "i", "abcdef0123", 100).unwrap(), D);
        assert_eq!(w.now, 0);
    }

    #[test]
    fn a_run_still_going_is_waited_for() {
        let mut w = Fake::new(
            vec![miss(), miss(), Ok(D.to_string())],
            vec![run_of("in_progress", "")],
        );
        assert_eq!(wait(&mut w, "web.yml", "i", "abcdef0123", 9600).unwrap(), D);
        assert_eq!(w.now, 120);
    }

    #[test]
    fn a_finished_run_with_no_image_fails_at_once() {
        let mut w = Fake::new(vec![miss()], vec![run_of("completed", "failure")]);
        let e = wait(&mut w, "web.yml", "i", "abcdef0123", 9600).unwrap_err();
        assert!(
            e.to_string()
                .contains("i:sha-abcdef0 is not in the registry"),
            "{e}"
        );
        assert_eq!(w.now, 0);
    }

    #[test]
    fn a_run_that_finishes_after_pushing_is_a_success() {
        // The first look misses, the run is over, and the second look finds the tag.
        let mut w = Fake::new(
            vec![miss(), Ok(D.to_string())],
            vec![run_of("completed", "success")],
        );
        assert_eq!(wait(&mut w, "web.yml", "i", "abcdef0123", 9600).unwrap(), D);
    }

    #[test]
    fn no_run_after_twenty_minutes_fails() {
        let mut w = Fake::new(vec![miss()], vec![None]);
        let e = wait(&mut w, "web.yml", "i", "abcdef0123", 9600).unwrap_err();
        assert!(e.to_string().contains("no run of web.yml"), "{e}");
        assert_eq!(w.now, 1260);
    }

    #[test]
    fn the_limit_ends_the_wait() {
        let mut w = Fake::new(vec![miss()], vec![run_of("queued", "")]);
        let e = wait(&mut w, "web.yml", "i", "abcdef0123", 130).unwrap_err();
        assert!(
            e.to_string().contains("did not appear within 130 seconds"),
            "{e}"
        );
        assert_eq!(w.now, 180);
    }

    #[test]
    fn a_failed_gh_call_is_no_news() {
        let mut w = Fake::new(
            vec![miss(), miss(), miss(), Ok(D.to_string())],
            vec![run_of("in_progress", "")],
        );
        w.failures = 2;
        assert_eq!(wait(&mut w, "web.yml", "i", "abcdef0123", 9600).unwrap(), D);
        assert_eq!(w.now, 180);
    }

    /// Past the twenty minutes a failed call still says nothing about whether a run exists.
    #[test]
    fn calls_that_keep_failing_end_at_the_limit_and_no_sooner() {
        let mut w = Fake::new(vec![miss()], vec![None]);
        w.failures = u64::MAX;
        let e = wait(&mut w, "web.yml", "i", "abcdef0123", 1500).unwrap_err();
        assert!(
            e.to_string().contains("did not appear within 1500 seconds"),
            "{e}"
        );
        assert_eq!(w.now, 1560);
    }

    #[test]
    fn the_run_line_is_read() {
        assert_eq!(
            parse_run("42 completed failure"),
            run_of_id("42", "completed", "failure")
        );
        assert_eq!(
            parse_run("42 in_progress "),
            run_of_id("42", "in_progress", "")
        );
        assert_eq!(parse_run(""), None);
    }

    fn run_of_id(id: &str, status: &str, conclusion: &str) -> Option<Run> {
        Some(Run {
            id: id.into(),
            status: status.into(),
            conclusion: conclusion.into(),
        })
    }

    #[test]
    fn the_digest_is_the_manifests_own() {
        let index = r#"{"mediaType":"application/vnd.oci.image.index.v1+json","digest":"sha256:aaa","size":1,
            "manifests":[{"digest":"sha256:bbb","platform":{"os":"linux"}}]}"#;
        assert_eq!(
            top_level_string(index, "digest").as_deref(),
            Some("sha256:aaa")
        );
        // The nested digest comes first in the text; the top-level one is still the answer.
        let nested = r#"{"config":{"digest":"sha256:ccc"},"layers":[{"digest":"sha256:ddd"}],"digest":"sha256:eee"}"#;
        assert_eq!(
            top_level_string(nested, "digest").as_deref(),
            Some("sha256:eee")
        );
        assert_eq!(
            top_level_string(r#"{"x":"digest","y":"z"}"#, "digest"),
            None
        );
        assert_eq!(top_level_string(r#"{"digest":null}"#, "digest"), None);
        assert_eq!(top_level_string("not json", "digest"), None);
        // `docker buildx imagetools inspect` pretty-prints.
        let pretty = "{\n  \"schemaVersion\": 2,\n  \"digest\": \"sha256:aaa\",\n  \"size\": 856,\n  \"manifests\": [\n    {\n      \"digest\": \"sha256:bbb\"\n    }\n  ]\n}";
        assert_eq!(
            top_level_string(pretty, "digest").as_deref(),
            Some("sha256:aaa")
        );
        assert_eq!(
            top_level_string(r#"{"a":"q\"digest","digest":"sha256:f"}"#, "digest").as_deref(),
            Some("sha256:f")
        );
    }
}
