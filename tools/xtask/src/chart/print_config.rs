//! `chart print-config <values> <docker|bin> <image|binary> [job]`: runs
//! `orchestrator --print-config` on the configuration the chart renders (ADR 0058, A5.4 for `job`).
//!
//! The `config.yaml` and `agents.yaml` of the ConfigMap are written out with dummy secret files
//! where the configuration says `{ file }` and dummy variables where it says `{ env }` (the agents'
//! bearers). It opens no connection and reads no real secret. A configuration the orchestrator
//! refuses (exit 78) fails CI here and not at the first sync; the orchestrator's exit code is this
//! job's.
//!
//! `docker` mounts the files where the pod does. `bin` rewrites `/run/secrets/` into a temporary
//! directory first, because a local run cannot write there. `job` runs the arguments of the
//! migration Job as rendered, on the Job's own configuration, with dummy files for its two S3
//! credentials and for nothing else, and an empty directory where the Job mounts the claim: an
//! empty directory is exit 66 and `"complete":false` unless the render has `migrate.allowEmpty`.
//!
//! `PRINT_CONFIG_DROP` (CI, deploy.yml) lists top-level keys that a pinned image older than their
//! commit refuses, left out so that it still reads the rest; `wire` is a key of every agent of the
//! agents file and is dropped there. Needs helm; `docker mode` needs docker.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};

use super::{chart_dir, config_block, drop_section, values_args};
use crate::util::{Cmd, TempDir, chmod_tree, pass_on, refuse};

const DUMMY: &str = "dummy-secret-for-print-config-only-0123456789abcdef";
const MIGRATE: &str = "templates/artifacts-migrate.yaml";
const CONFIGMAP: &str = "templates/orchestrator-configmap.yaml";

pub fn run(values: &str, mode: &str, target: &str, job: Option<&str>) -> Result<()> {
    let job = match job {
        None => false,
        Some("job") => true,
        Some(_) => refuse!(
            "usage: print-config <values-file> docker <image> [job] | <values-file> bin <orchestrator> [job]"
        ),
    };
    if mode != "docker" && mode != "bin" {
        refuse!("mode must be docker or bin");
    }
    let work = TempDir::new("print-config")?;
    let work_dir = work.path();
    let source = if job { MIGRATE } else { CONFIGMAP };
    let cm = helm_show_only(values, source)?;

    let mut config = config_block(&cm, "config.yaml");
    if config.is_empty() {
        bail!("no config.yaml in the rendered ConfigMap");
    }
    let mut agents = if job {
        String::new()
    } else {
        let a = config_block(&cm, "agents.yaml");
        if a.is_empty() {
            bail!("no agents.yaml in the rendered ConfigMap");
        }
        a
    };
    let drop = std::env::var("PRINT_CONFIG_DROP").unwrap_or_default();
    for key in drop.split_whitespace() {
        if key == "wire" {
            agents = drop_wire(&agents);
        } else {
            config = drop_section(&config, key);
        }
    }

    let etc = work_dir.join("etc");
    let secrets = work_dir.join("secrets");
    fs::create_dir_all(&etc)?;
    fs::create_dir_all(secrets.join("orchestrator"))?;
    fs::create_dir_all(secrets.join("db"))?;
    for (rel, content) in secret_files(&config, job) {
        let path = secrets.join(&rel);
        fs::create_dir_all(path.parent().context("a secret file has a directory")?)?;
        fs::write(&path, content)?;
    }

    let job_args = if job {
        let yaml = helm_show_only(values, MIGRATE)?;
        let args = job_args(&yaml);
        if args.first().map(String::as_str) != Some("artifacts")
            || args.get(1).map(String::as_str) != Some("migrate")
        {
            bail!("no migration Job in the render (is orchestrator.artifacts.migrate.enabled on?)");
        }
        fs::create_dir_all(work_dir.join("empty"))?;
        args
    } else {
        Vec::new()
    };

    let token_envs = token_envs(&agents);
    let config_envs = config_envs(&config);

    let code = if mode == "docker" {
        fs::write(etc.join("config.yaml"), &config)?;
        fs::write(etc.join("agents.yaml"), &agents)?;
        chmod_tree(work_dir, 0o444, true);
        let cmd = docker_command(work_dir, target, &job_args, &token_envs, &config_envs);
        cmd.status()?
    } else {
        let config = config.replace("/run/secrets/", &format!("{}/secrets/", work_dir.display()));
        let config_path = etc.join("config.yaml");
        fs::write(&config_path, config)?;
        fs::write(etc.join("agents.yaml"), &agents)?;
        let mut cmd = Cmd::new(target).env("ORCH_CONFIG_FILE", &config_path);
        for e in &token_envs {
            cmd = cmd.env(e, DUMMY);
        }
        for e in &config_envs {
            cmd = cmd.env(e, dummy_env(e));
        }
        if job {
            let empty = work_dir.join("empty");
            let mut args = job_args;
            // sed's `s#/var/lib/orchestrator/artifacts#<empty>#` changes the first match of the joined string
            let mut joined = args.join(" ");
            joined = joined.replacen(
                "/var/lib/orchestrator/artifacts",
                &empty.to_string_lossy(),
                1,
            );
            args = joined.split_whitespace().map(str::to_string).collect();
            cmd.args(args).status()?
        } else {
            cmd.arg("--print-config").status()?
        }
    };
    pass_on(code)
}

/// `helm template` of the chart with the values, showing one template only.
fn helm_show_only(values: &str, template: &str) -> Result<String> {
    let mut cmd = Cmd::new("helm")
        .arg("template")
        .arg("another-agentic-system")
        .arg(chart_dir())
        .args(["--namespace", "another-agentic-system"])
        .args(values_args(values))
        .args(["--show-only", template]);
    cmd = cmd.dir(crate::util::root());
    let (code, out) = cmd.output_code()?;
    if code != 0 {
        bail!("helm template failed (exit {code})");
    }
    Ok(out)
}

/// The docker command of the pod's own mounts, ready to run.
fn docker_command(
    work: &Path,
    image: &str,
    job_args: &[String],
    token_envs: &[String],
    config_envs: &[String],
) -> Cmd {
    let mut cmd = Cmd::new("docker")
        .args(["run", "--rm", "--user", "65532:65532"])
        .arg("-v")
        .arg(format!(
            "{}:/etc/orchestrator:ro",
            work.join("etc").display()
        ))
        .arg("-v")
        .arg(format!(
            "{}:/run/secrets/orchestrator:ro",
            work.join("secrets/orchestrator").display()
        ))
        .arg("-v")
        .arg(format!(
            "{}:/run/secrets/db:ro",
            work.join("secrets/db").display()
        ))
        .args(["-e", "ORCH_CONFIG_FILE=/etc/orchestrator/config.yaml"]);
    for e in token_envs {
        cmd = cmd.arg("-e").arg(format!("{e}={DUMMY}"));
    }
    for e in config_envs {
        cmd = cmd.arg("-e").arg(format!("{e}={}", dummy_env(e)));
    }
    if job_args.is_empty() {
        cmd.arg(image).arg("--print-config")
    } else {
        cmd.arg("-v")
            .arg(format!(
                "{}:/var/lib/orchestrator/artifacts:ro",
                work.join("empty").display()
            ))
            .arg(image)
            .args(job_args)
    }
}

/// The agents file without its `wire:` lines.
fn drop_wire(agents: &str) -> String {
    let mut out = String::new();
    for line in super::split_lines(agents) {
        if line.trim_start_matches(' ').starts_with("wire: ") {
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// The dummy secret files of a configuration: `(path under the secrets directory, content)` for each
/// `file: /run/secrets/...` it names. For the migration Job only the two S3 credentials: its pod has
/// no other secret.
fn secret_files(config: &str, job: bool) -> Vec<(String, String)> {
    const MARK: &str = "file: /run/secrets/";
    let mut files = Vec::new();
    for line in config.lines() {
        let mut rest = line;
        while let Some(at) = rest.find(MARK) {
            let after = &rest[at + MARK.len()..];
            let end = after.find([' ', '}']).unwrap_or(after.len());
            let rel = &after[..end];
            rest = &after[end..];
            if job && !rel.starts_with("orchestrator/artifacts-s3-") {
                continue;
            }
            let content = if rel.ends_with("/model-base-url") {
                "https://model.invalid/v1"
            } else if rel.contains("/user-secrets-key-") {
                "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
            } else if rel.ends_with("/sharing-secret") {
                "another-dummy-for-print-config-only-fedcba9876543210"
            } else {
                DUMMY
            };
            files.push((rel.to_string(), format!("{content}\n")));
        }
    }
    files
}

/// The words of the rendered Job's `args:` list (up to its `env:`).
fn job_args(job_yaml: &str) -> Vec<String> {
    let mut in_range = false;
    let mut words = Vec::new();
    for line in job_yaml.lines() {
        if !in_range && line == "          args:" {
            in_range = true;
            continue;
        }
        if in_range {
            if line == "          env:" {
                in_range = false;
                continue;
            }
            if let Some(item) = line.trim_start_matches(' ').strip_prefix("- ") {
                words.extend(item.split_whitespace().map(str::to_string));
            }
        }
    }
    words
}

/// The `tokenEnv` variables of the agents file.
fn token_envs(agents: &str) -> Vec<String> {
    agents
        .lines()
        .filter_map(|l| l.trim_start_matches(' ').strip_prefix("tokenEnv: "))
        .flat_map(|v| v.split_whitespace().map(str::to_string))
        .collect()
}

/// The `{ env: NAME }` variables of the configuration (the last one of a line).
fn config_envs(config: &str) -> Vec<String> {
    let mut names = Vec::new();
    for line in config.lines() {
        // sed's greedy `.*` takes the last reference of a line that has the whole shape
        let mut from = line.len();
        while let Some(at) = line[..from].rfind("{ env: ") {
            let after = &line[at + 7..];
            let end = after
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(after.len());
            if after[end..].starts_with(" }") {
                if end > 0 {
                    names.push(after[..end].to_string());
                }
                break;
            }
            from = at;
        }
    }
    names
}

/// The dummy value of a variable: the two URLs of a database behind a pooler differ, as the real
/// ones do (the orchestrator refuses `directUrl` equal to `url`).
fn dummy_env(name: &str) -> String {
    match name {
        "ORCH_DB_POOLED_URL" => "postgresql://dummy:dummy@pooler.invalid:5432/orchestrator".into(),
        "ORCH_DB_DIRECT_URL" => "postgresql://dummy:dummy@db-rw.invalid:5432/orchestrator".into(),
        _ => DUMMY.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wire_key_is_taken_out_of_every_agent() {
        assert_eq!(
            drop_wire("a:\n  wire: x\n  url: u\n    wire: y\n"),
            "a:\n  url: u\n"
        );
        assert_eq!(drop_wire("a:\n  wired: x\n"), "a:\n  wired: x\n");
    }

    #[test]
    fn every_named_secret_file_gets_a_dummy_of_its_shape() {
        let config = "a: { file: /run/secrets/db/uri }\nb:\n  baseUrl: { file: /run/secrets/orchestrator/model-base-url }\nk: { file: /run/secrets/orchestrator/user-secrets-key-1 }\ns: { file: /run/secrets/orchestrator/sharing-secret }\n";
        let files = secret_files(config, false);
        let get = |rel: &str| {
            files
                .iter()
                .find(|(r, _)| r == rel)
                .map(|(_, c)| c.as_str())
        };
        assert_eq!(
            get("db/uri"),
            Some("dummy-secret-for-print-config-only-0123456789abcdef\n")
        );
        assert_eq!(
            get("orchestrator/model-base-url"),
            Some("https://model.invalid/v1\n")
        );
        assert_eq!(
            get("orchestrator/user-secrets-key-1"),
            Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n")
        );
        assert_eq!(
            get("orchestrator/sharing-secret"),
            Some("another-dummy-for-print-config-only-fedcba9876543210\n")
        );
    }

    #[test]
    fn the_migration_job_gets_its_two_s3_credentials_and_nothing_else() {
        let config = "a: { file: /run/secrets/db/uri }\nb: { file: /run/secrets/orchestrator/artifacts-s3-access-key }\nc: { file: /run/secrets/orchestrator/artifacts-s3-secret-key }\n";
        let rels: Vec<String> = secret_files(config, true)
            .into_iter()
            .map(|(r, _)| r)
            .collect();
        assert_eq!(
            rels,
            [
                "orchestrator/artifacts-s3-access-key",
                "orchestrator/artifacts-s3-secret-key"
            ]
        );
    }

    #[test]
    fn the_jobs_arguments_are_the_list_items_between_args_and_env() {
        let yaml = "          image: x\n          args:\n            - artifacts\n            - migrate\n            - --fs-root\n            - /var/lib/orchestrator/artifacts\n          env:\n            - name: A\n";
        assert_eq!(
            job_args(yaml),
            [
                "artifacts",
                "migrate",
                "--fs-root",
                "/var/lib/orchestrator/artifacts"
            ]
        );
        assert!(job_args("kind: Job\n").is_empty());
    }

    #[test]
    fn each_agent_token_variable_is_named_once_per_line() {
        assert_eq!(
            token_envs("a:\n  tokenEnv: CODER_A2A_TOKEN\nb:\n    tokenEnv: CHAT_A2A_TOKEN\n"),
            ["CODER_A2A_TOKEN", "CHAT_A2A_TOKEN"]
        );
    }

    #[test]
    fn the_env_references_of_the_configuration_are_read_from_each_line() {
        let config = "url: { env: ORCH_DB_POOLED_URL }\n  directUrl: { env: ORCH_DB_DIRECT_URL }\nplain: x\n";
        assert_eq!(
            config_envs(config),
            ["ORCH_DB_POOLED_URL", "ORCH_DB_DIRECT_URL"]
        );
    }

    #[test]
    fn the_two_database_urls_have_their_own_dummies() {
        assert_ne!(
            dummy_env("ORCH_DB_POOLED_URL"),
            dummy_env("ORCH_DB_DIRECT_URL")
        );
        assert_eq!(dummy_env("OTHER"), DUMMY);
    }

    #[test]
    fn the_docker_command_mounts_the_files_where_the_pod_does() {
        let cmd = docker_command(
            Path::new("/w"),
            "img:tag",
            &[],
            &["A_TOKEN".to_string()],
            &["ORCH_DB_POOLED_URL".to_string()],
        );
        assert_eq!(
            cmd.line(),
            "+ docker run --rm --user 65532:65532 -v /w/etc:/etc/orchestrator:ro -v /w/secrets/orchestrator:/run/secrets/orchestrator:ro -v /w/secrets/db:/run/secrets/db:ro -e ORCH_CONFIG_FILE=/etc/orchestrator/config.yaml -e A_TOKEN=dummy-secret-for-print-config-only-0123456789abcdef -e ORCH_DB_POOLED_URL=postgresql://dummy:dummy@pooler.invalid:5432/orchestrator img:tag --print-config"
        );
        let job = docker_command(
            Path::new("/w"),
            "img",
            &["artifacts".into(), "migrate".into()],
            &[],
            &[],
        );
        assert!(
            job.line()
                .ends_with("-v /w/empty:/var/lib/orchestrator/artifacts:ro img artifacts migrate")
        );
    }
}
