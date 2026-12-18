//! Diagnostics for the compose jobs of CI. Never fails: a diagnostic must not change a job's
//! result.
//!
//! - `ci compose-diag snapshot <label>`: save the logs and the health of every container of the
//!   project now
//! - `ci compose-diag health`: print the health of every container that has a healthcheck
//! - `ci compose-diag print`: print the saved snapshots
//!
//! A later step may recreate a container and its log goes with it, and `docker compose logs`
//! reads only the containers that exist at the end. A snapshot taken before that step keeps what
//! the old container said. Snapshots go to `$COMPOSE_DIAG_DIR` (default:
//! `$RUNNER_TEMP/compose-diag`, else `/tmp/compose-diag`). A step's `$COMPOSE_FILES` (its `-f`
//! overlays), when set, is passed to every `docker compose` call, so the services only an overlay
//! defines are read too.

use std::path::PathBuf;

use anyhow::Result;

use crate::util::Cmd;

/// The directory of the snapshots, from the three variables that name it (empty counts as unset).
pub fn diag_dir(get: impl Fn(&str) -> Option<String>) -> PathBuf {
    let set = |name: &str| get(name).filter(|v| !v.is_empty());
    match set("COMPOSE_DIAG_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => {
            PathBuf::from(set("RUNNER_TEMP").unwrap_or_else(|| "/tmp".into())).join("compose-diag")
        }
    }
}

/// A label as a file name: every byte outside `A-Za-z0-9._-` becomes `-` (`tr -c`, so a
/// multi-byte character becomes one `-` per byte). No label is `snapshot`.
pub fn sanitize(label: Option<&str>) -> String {
    let label = label.filter(|l| !l.is_empty()).unwrap_or("snapshot");
    label
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-') {
                b as char
            } else {
                '-'
            }
        })
        .collect()
}

/// `2026-12-18T01:02:03Z` for a Unix time.
pub fn utc_iso(secs: u64) -> String {
    let (days, rem) = (secs / 86_400, secs % 86_400);
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rem / 3_600,
        rem % 3_600 / 60,
        rem % 60
    )
}

/// One container's health block: its name and state, then the JSON of `.State.Health`. Nothing
/// for a container without a healthcheck (`null` or empty).
pub fn health_block(name_and_state: &str, health_json: &str) -> Option<String> {
    let health = health_json.trim_end_matches('\n');
    if health.is_empty() || health == "null" {
        return None;
    }
    Some(format!(
        "== health of {}\n{health}\n",
        name_and_state.trim_end_matches('\n')
    ))
}

/// `docker compose $COMPOSE_FILES <args>`; what it prints, standard output then standard error.
/// A docker that is missing or failing gives what it printed, never an error.
fn dc(args: &[&str]) -> (String, String) {
    let files = std::env::var("COMPOSE_FILES").unwrap_or_default();
    Cmd::new("docker")
        .arg("compose")
        .args(files.split_whitespace())
        .args(args)
        .capture()
        .map(|(_, out, err)| (out, err))
        .unwrap_or_default()
}

fn dc_all(args: &[&str]) -> String {
    let (out, err) = dc(args);
    out + &err
}

fn health() -> String {
    let (ids, _) = dc(&["ps", "--all", "-q"]);
    let inspect = |format: &str, id: &str| {
        Cmd::new("docker")
            .args(["inspect", "--format", format, id])
            .probe()
            .ok()
            .filter(|(code, _)| *code == 0)
            .map(|(_, out)| out)
    };
    let mut text = String::new();
    for id in ids.split_whitespace() {
        let Some(json) = inspect("{{json .State.Health}}", id) else {
            continue;
        };
        let name = inspect("{{.Name}} ({{.State.Status}})", id).unwrap_or_default();
        if let Some(block) = health_block(&name, &json) {
            text.push_str(&block);
        }
    }
    text
}

fn snapshot(dir: &std::path::Path, label: Option<&str>) {
    let label = sanitize(label);
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let text = format!(
        "# snapshot '{label}' at {}\n{}{}== logs\n{}",
        utc_iso(now),
        dc_all(&["ps", "--all"]),
        health(),
        dc_all(&["logs", "--no-color", "--timestamps"])
    );
    let _ = std::fs::write(dir.join(format!("{label}.log")), text);
}

fn print(dir: &std::path::Path, out: &mut impl std::io::Write) -> std::io::Result<()> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok(());
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e == "log"))
        .collect();
    files.sort();
    for file in files {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        writeln!(out, "::group::saved snapshot {name}")?;
        write!(
            out,
            "{}",
            std::fs::read_to_string(&file).unwrap_or_default()
        )?;
        writeln!(out, "::endgroup::")?;
    }
    Ok(())
}

/// Always `Ok`: a diagnostic must not change a job's result, a wrong word included.
pub fn run(args: &[String]) -> Result<()> {
    let dir = diag_dir(|name| std::env::var(name).ok());
    match args.first().map(String::as_str) {
        Some("snapshot") => snapshot(&dir, args.get(1).map(String::as_str)),
        Some("health") => print!("{}", health()),
        Some("print") => {
            let _ = print(&dir, &mut std::io::stdout());
        }
        _ => eprintln!("usage: cargo xtask ci compose-diag snapshot <label> | health | print"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_directory_follows_the_three_variables() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                pairs
                    .iter()
                    .find(|(k, _)| *k == name)
                    .map(|(_, v)| v.to_string())
            }
        };
        assert_eq!(diag_dir(env(&[])), PathBuf::from("/tmp/compose-diag"));
        assert_eq!(
            diag_dir(env(&[("RUNNER_TEMP", "/run/tmp")])),
            PathBuf::from("/run/tmp/compose-diag")
        );
        assert_eq!(
            diag_dir(env(&[
                ("RUNNER_TEMP", "/run/tmp"),
                ("COMPOSE_DIAG_DIR", "/d")
            ])),
            PathBuf::from("/d")
        );
        assert_eq!(
            diag_dir(env(&[("COMPOSE_DIAG_DIR", ""), ("RUNNER_TEMP", "")])),
            PathBuf::from("/tmp/compose-diag")
        );
    }

    #[test]
    fn a_label_is_a_safe_file_name() {
        assert_eq!(sanitize(Some("before-github-app")), "before-github-app");
        assert_eq!(sanitize(Some("a b/c:d")), "a-b-c-d");
        assert_eq!(sanitize(Some("v1.2_x")), "v1.2_x");
        assert_eq!(sanitize(Some("é")), "--", "tr works on bytes");
        assert_eq!(sanitize(Some("")), "snapshot");
        assert_eq!(sanitize(None), "snapshot");
    }

    #[test]
    fn a_time_is_printed_in_utc() {
        assert_eq!(utc_iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc_iso(951_782_400 + 3_661), "2000-02-29T01:01:01Z");
        assert_eq!(utc_iso(1_798_000_000), "2026-12-23T04:26:40Z");
    }

    #[test]
    fn only_a_container_with_a_healthcheck_has_a_block() {
        assert_eq!(health_block("web (running)\n", "null\n"), None);
        assert_eq!(health_block("web (running)\n", "\n"), None);
        assert_eq!(
            health_block("/db (running)\n", "{\"Status\":\"unhealthy\"}\n").as_deref(),
            Some("== health of /db (running)\n{\"Status\":\"unhealthy\"}\n")
        );
    }

    #[test]
    fn a_wrong_word_still_exits_clean() {
        assert!(run(&["bogus".to_string()]).is_ok());
        assert!(run(&[]).is_ok());
    }

    #[test]
    fn print_shows_each_saved_snapshot_in_a_group() {
        let dir = crate::util::scratch("compose-diag-print");
        std::fs::write(dir.join("b.log"), "second\n").expect("write");
        std::fs::write(dir.join("a.log"), "first\n").expect("write");
        std::fs::write(dir.join("skip.txt"), "no\n").expect("write");
        let mut out = Vec::new();
        print(&dir, &mut out).expect("print");
        assert_eq!(
            String::from_utf8(out).expect("utf8"),
            "::group::saved snapshot a.log\nfirst\n::endgroup::\n::group::saved snapshot b.log\nsecond\n::endgroup::\n"
        );
        let mut none = Vec::new();
        print(&dir.join("missing"), &mut none).expect("print");
        assert!(none.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
