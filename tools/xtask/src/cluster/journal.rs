//! WireMock's request journal (the model gateway of the spike and the bridge), read through
//! `jq`: the witness of what reached the gateway. The journal lists the newest request first, and
//! a retried request can be recorded out of order, so a request is picked by its run id and the
//! first match is taken, never the array's end (seen 2026-11-24).

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use super::Proc;

/// The journal as WireMock's admin API serves it, through the port-forward of `spike-gateway`.
pub const ADMIN_URL: &str = "http://127.0.0.1:18081/__admin/requests";

/// `entry($r)`: the newest journal request that carried `X-Run-Id: $r` (any case of the header's
/// name), or `{}`.
const DEFS: &str = r#"
def runid: (.request.headers | to_entries
  | map(select(.key | ascii_downcase == "x-run-id")) | (.[0].value // ""));
def entry($r): [ .requests[] | select(runid == $r) ][0].request // {};
def headers($k): (.headers // {}) | to_entries
  | map(select(.key | ascii_downcase == ($k | ascii_downcase)));
"#;

/// The jq program that counts the requests for `$r`.
pub fn count_filter() -> String {
    format!("{DEFS} [ .requests[] | select(runid == $r) ] | length")
}

/// The jq program that counts the requests with no run id at all.
pub fn count_without_run_filter() -> String {
    format!("{DEFS} [ .requests[] | select(runid == \"\") ] | length")
}

/// The jq program that prints the value of the header `$k` on the newest request for `$r`.
pub fn value_filter() -> String {
    format!("{DEFS} entry($r) | headers($k) | (.[0].value // \"\")")
}

/// The jq program that counts the headers named `$k` on the newest request for `$r`.
pub fn header_count_filter() -> String {
    format!("{DEFS} entry($r) | headers($k) | length")
}

pub struct Journal {
    file: PathBuf,
}

impl Journal {
    pub fn new(dir: &Path) -> Self {
        Self {
            file: dir.join("journal.json"),
        }
    }

    /// Reads the journal now (`curl -sS`; a failure is an error).
    fn fetch(&self) -> Result<()> {
        crate::util::pass_on(
            Proc::new("curl")
                .args(["-sS", "-o"])
                .arg(&self.file)
                .arg(ADMIN_URL)
                .output_code()?
                .0,
        )
        .with_context(|| format!("read {ADMIN_URL}"))
    }

    fn jq(&self, raw: bool, filter: &str, args: &[(&str, &str)]) -> Result<String> {
        self.fetch()?;
        let mut cmd = Proc::new("jq").arg(if raw { "-r" } else { "-c" });
        for (k, v) in args {
            cmd = cmd.args(["--arg", k, v]);
        }
        Ok(cmd
            .arg(filter)
            .arg(&self.file)
            .output()?
            .trim_end()
            .to_string())
    }

    pub fn count_for(&self, run: &str) -> Result<i64> {
        Ok(self.jq(true, &count_filter(), &[("r", run)])?.parse()?)
    }

    pub fn count_without_run(&self) -> Result<i64> {
        Ok(self.jq(true, &count_without_run_filter(), &[])?.parse()?)
    }

    /// Every request the gateway journaled.
    pub fn total(&self) -> Result<i64> {
        Ok(self
            .jq(true, &format!("{DEFS} .requests | length"), &[])?
            .parse()?)
    }

    /// The value the gateway received under `header` on the run's request, or "".
    pub fn hval(&self, run: &str, header: &str) -> Result<String> {
        self.jq(true, &value_filter(), &[("r", run), ("k", header)])
    }

    /// How many headers named `header` (any case) the run's request carried.
    pub fn hcount(&self, run: &str, header: &str) -> Result<i64> {
        Ok(self
            .jq(true, &header_count_filter(), &[("r", run), ("k", header)])?
            .parse()?)
    }
}

/// Whether a JSON text satisfies a jq program (`jq -e`).
pub fn jq_ok(dir: &Path, json: &str, filter: &str) -> Result<bool> {
    let file = dir.join("jq-in.json");
    std::fs::write(&file, json)?;
    let (code, _) = Proc::new("jq").args(["-e", filter]).arg(&file).probe()?;
    Ok(code == 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::{TempDir, which};

    const JOURNAL: &str = r#"{"requests":[
      {"request":{"headers":{"X-Run-Id":"run-1","Authorization":"Bearer lease-1","x-injected-account":"acct-1"}}},
      {"request":{"headers":{"x-run-id":"run-1","authorization":"Bearer older"}}},
      {"request":{"headers":{"X-Run-Id":"run-2","Authorization":"a","authorization":"b"}}},
      {"request":{"headers":{"Authorization":"no run"}}}]}"#;

    /// `jq` over the sample journal, or None where jq is not installed.
    fn jq(filter: &str, args: &[(&str, &str)]) -> Option<String> {
        which("jq")?;
        let tmp = TempDir::new("journal").unwrap();
        let file = tmp.path().join("j.json");
        std::fs::write(&file, JOURNAL).unwrap();
        let mut cmd = Proc::new("jq").arg("-r");
        for (k, v) in args {
            cmd = cmd.args(["--arg", k, v]);
        }
        Some(
            cmd.arg(filter)
                .arg(&file)
                .output()
                .unwrap()
                .trim_end()
                .to_string(),
        )
    }

    #[test]
    fn requests_are_counted_by_run_id_in_any_case_of_the_header_name() {
        if let Some(n) = jq(&count_filter(), &[("r", "run-1")]) {
            assert_eq!(n, "2");
            assert_eq!(jq(&count_filter(), &[("r", "none")]).unwrap(), "0");
            assert_eq!(jq(&count_without_run_filter(), &[]).unwrap(), "1");
        }
    }

    #[test]
    fn the_newest_request_of_a_run_is_the_first_in_the_journal() {
        if let Some(v) = jq(&value_filter(), &[("r", "run-1"), ("k", "Authorization")]) {
            assert_eq!(v, "Bearer lease-1");
            let account = jq(
                &value_filter(),
                &[("r", "run-1"), ("k", "X-Injected-Account")],
            );
            assert_eq!(account.unwrap(), "acct-1");
            assert_eq!(
                jq(&value_filter(), &[("r", "run-9"), ("k", "authorization")]).unwrap(),
                ""
            );
        }
    }

    #[test]
    fn a_header_sent_twice_counts_twice() {
        if let Some(n) = jq(
            &header_count_filter(),
            &[("r", "run-2"), ("k", "authorization")],
        ) {
            assert_eq!(n, "2");
            assert_eq!(
                jq(
                    &header_count_filter(),
                    &[("r", "run-1"), ("k", "x-budget-remaining")]
                )
                .unwrap(),
                "0"
            );
        }
    }
}
