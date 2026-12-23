//! `check ports [--profile NAME]... [--suggest] [FILE...]`: refuses to start a stack whose host
//! ports are taken, naming the variable that moves each one.
//!
//! Every published port of compose.yaml is `127.0.0.1:${VAR:-default}:containerPort`, so a stack on
//! a busy default fails inside Docker with "port is already allocated" and no word about VAR. This
//! asks first, for the profiles you are about to start:
//!
//!     cargo xtask check ports                          # what `--profile app` publishes (the documented start)
//!     cargo xtask check ports --profile s3             # that profile too
//!     eval "$(cargo xtask check ports --suggest)"      # the VAR=free-port lines to paste (nothing when all are free)
//!     POSTGRES_PORT=15432 cargo xtask check ports      # what Compose would publish with that set
//!     cargo xtask check ports compose.yaml compose.live.yaml   # an override is read with its base
//!
//! It reads the environment first, then `.env` (Compose does the same), and a variable that is set
//! and empty is the default, as `:-` says. Exit 0 when every port it would publish is free, 1 with
//! one line per taken port, 2 when it cannot tell (a binding it cannot read). It asks `ss`,
//! `netstat` or `lsof`, whichever is there first.

use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};

use crate::util::{Cmd, Exit, refuse, root, which};

/// One line of the compose files the check cares about.
#[derive(Debug, PartialEq)]
pub enum Binding {
    /// A published port of a service: its variable, the default, the container port, and whether
    /// its profile is one of those asked for.
    Port {
        on: bool,
        service: String,
        var: String,
        default: String,
    },
    /// A `127.0.0.1:` binding in a shape this does not read.
    Unreadable { service: String, line: String },
}

/// `127.0.0.1:${VAR:-NUM}:NUM` in a line: the variable and the default, leftmost match.
fn published(line: &str) -> Option<(String, String)> {
    const HEAD: &str = "127.0.0.1:${";
    let mut from = 0;
    while let Some(at) = line[from..].find(HEAD) {
        let rest = &line[from + at + HEAD.len()..];
        let var_len = rest
            .char_indices()
            .take_while(|(i, c)| {
                c.is_ascii_alphabetic() || *c == '_' || (*i > 0 && c.is_ascii_digit())
            })
            .count();
        if var_len > 0
            && let Some(after) = rest[var_len..].strip_prefix(":-")
        {
            let digits = after.chars().take_while(char::is_ascii_digit).count();
            if digits > 0
                && let Some(tail) = after[digits..].strip_prefix("}:")
                && tail.starts_with(|c: char| c.is_ascii_digit())
            {
                return Some((rest[..var_len].to_string(), after[..digits].to_string()));
            }
        }
        from += at + 1;
    }
    None
}

/// A service name line: two spaces, a name, a colon, nothing else.
fn service_name(line: &str) -> Option<&str> {
    let name = line.strip_prefix("  ")?.strip_suffix(':')?;
    (!name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c)))
    .then_some(name)
}

fn strip_list_marks(v: &str) -> String {
    v.chars().filter(|c| !"[]\",".contains(*c)).collect()
}

/// What the compose file publishes, read the way the awk script read it.
pub fn read_bindings(text: &str, profiles: &str) -> Vec<Binding> {
    let mut out = Vec::new();
    let (mut svc, mut prof) = (String::new(), String::new());
    let (mut inprof, mut inports) = (false, false);
    for line in text.split_terminator('\n') {
        if let Some(name) = service_name(line) {
            svc = name.to_string();
            prof.clear();
            inprof = false;
            inports = false;
            continue;
        }
        if let Some(rest) = line.strip_prefix("    profiles:") {
            let v = strip_list_marks(rest.trim_start_matches(' '));
            if v.is_empty() {
                inprof = true;
            } else {
                prof = v;
            }
            continue;
        }
        if inprof && let Some(item) = line.strip_prefix("      - ") {
            let v = strip_list_marks(item);
            prof = if prof.is_empty() {
                v
            } else {
                format!("{prof},{v}")
            };
            continue;
        }
        if inprof {
            inprof = false;
        }
        if line.starts_with("    ports:") {
            inports = true;
            continue;
        }
        if inports
            && line
                .strip_prefix("    ")
                .is_some_and(|r| r.starts_with(|c: char| c.is_ascii_alphabetic()))
        {
            inports = false;
        }
        if inports && line.contains("- \"") {
            if let Some((var, default)) = published(line) {
                let mut on = prof.is_empty();
                let asked = format!("{profiles} ");
                for p in prof.split(',') {
                    if asked.contains(&format!(" {p} ")) {
                        on = true;
                    }
                }
                out.push(Binding::Port {
                    on,
                    service: svc.clone(),
                    var,
                    default,
                });
            } else if line.contains("127.0.0.1:") {
                out.push(Binding::Unreadable {
                    service: svc.clone(),
                    line: line.to_string(),
                });
            }
        }
    }
    out
}

/// Whether `ss -ltn` output has a listener of the port on loopback or everywhere.
fn listed_by_ss(out: &str, port: &str) -> bool {
    out.lines()
        .skip(1)
        .filter_map(|l| l.split_whitespace().nth(3))
        .any(|addr| {
            ["127.0.0.1", "[::1]", "0.0.0.0", "*", "[::]"]
                .iter()
                .any(|h| addr == format!("{h}:{port}"))
        })
}

/// Whether `netstat -ltn` output has a listener whose address ends in the port.
fn listed_by_netstat(out: &str, port: &str) -> bool {
    out.lines()
        .skip(1)
        .filter_map(|l| l.split_whitespace().nth(3))
        .any(|addr| {
            addr.strip_suffix(port)
                .is_some_and(|rest| rest.ends_with(':') || rest.ends_with('.'))
        })
}

/// Something listens on 127.0.0.1:PORT. No tool at hand reads as free, as the shell did.
pub fn bound(port: &str) -> Result<bool> {
    if which("ss").is_some() {
        let (_, out) = Cmd::new("ss").arg("-ltn").probe()?;
        Ok(listed_by_ss(&out, port))
    } else if which("netstat").is_some() {
        let (_, out) = Cmd::new("netstat").arg("-ltn").probe()?;
        Ok(listed_by_netstat(&out, port))
    } else if which("lsof").is_some() {
        // lsof sees only the invoking user's sockets: a listener of another user reads as free here.
        let (code, _) = Cmd::new("lsof")
            .args(["-nP", &format!("-iTCP:{port}"), "-sTCP:LISTEN"])
            .probe()?;
        Ok(code == 0)
    } else {
        Ok(false)
    }
}

/// What Compose will publish: the environment, then the last `VAR=` of `.env` (outer double
/// quotes removed), then the default.
fn value_of(var: &str, default: &str, env_file: &str) -> String {
    if let Ok(v) = std::env::var(var)
        && !v.is_empty()
    {
        return v;
    }
    let from_file = env_file
        .lines()
        .filter_map(|l| l.strip_prefix(&format!("{var}=")))
        .next_back()
        .map(|v| {
            v.strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .unwrap_or(v)
                .to_string()
        })
        .unwrap_or_default();
    if from_file.is_empty() {
        default.to_string()
    } else {
        from_file
    }
}

/// The first free port after `val` that is none of the stack's own.
fn successor(
    val: u32,
    all: &[String],
    mut is_bound: impl FnMut(&str) -> Result<bool>,
) -> Result<u32> {
    let mut candidate = val + 1;
    let mut n = 0;
    while n < 1000 && candidate < 65535 {
        let c = candidate.to_string();
        if !all.contains(&c) && !is_bound(&c)? {
            break;
        }
        candidate += 1;
        n += 1;
    }
    Ok(candidate)
}

struct Args {
    profiles: String,
    suggest: bool,
    files: Vec<String>,
}

fn parse_args(args: &[String]) -> Result<Args> {
    let (mut profiles, mut suggest, mut files) = (String::new(), false, Vec::new());
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--profile" => match it.next() {
                Some(p) => profiles.push_str(&format!(" {p}")),
                None => refuse!("--profile needs a name"),
            },
            "--suggest" => suggest = true,
            s if s.starts_with("--profile=") => {
                profiles.push_str(&format!(" {}", &s["--profile=".len()..]));
            }
            s if s.starts_with('-') => refuse!("unknown option: {s}"),
            s => files.push(s.to_string()),
        }
    }
    if profiles.is_empty() {
        profiles = " app".into();
    }
    Ok(Args {
        profiles,
        suggest,
        files,
    })
}

pub fn run(args: &[String]) -> Result<()> {
    let Args {
        profiles,
        suggest,
        files,
    } = parse_args(args)?;
    let repo = root();
    let mut paths: Vec<PathBuf> = files
        .iter()
        .map(|f| {
            if f.starts_with('/') {
                PathBuf::from(f)
            } else {
                repo.join(f)
            }
        })
        .collect();
    if paths.is_empty() {
        paths.push(repo.join("compose.yaml"));
    }
    for p in &paths {
        if !p.is_file() {
            refuse!("no such file: {}", p.display());
        }
    }
    let env_file = fs::read_to_string(repo.join(".env")).unwrap_or_default();
    let mut bindings = Vec::new();
    for p in &paths {
        let text = fs::read_to_string(p).with_context(|| format!("read {}", p.display()))?;
        bindings.extend(read_bindings(&text, &profiles));
    }

    let (mut taken, mut unknown) = (false, false);
    let mut all: Vec<String> = Vec::new();
    for b in &bindings {
        match b {
            Binding::Unreadable { service, line } => {
                eprintln!("cannot read a binding of {service}: {line}");
                unknown = true;
            }
            Binding::Port {
                on: true,
                service,
                var,
                default,
            } => {
                let val = value_of(var, default, &env_file);
                all.push(val.clone());
                if bound(&val)? {
                    taken = true;
                    println!("port {val} is in use ({var}, {service})");
                }
            }
            Binding::Port { .. } => {}
        }
    }
    if unknown {
        eprintln!("a binding above is not in the shape this script reads; check it by hand");
        return Err(Exit(2).into());
    }
    if !taken {
        if suggest {
            eprintln!("nothing to move: every host port of the profiles{profiles} is free");
        } else {
            println!("ok: every host port of the profiles{profiles} is free");
        }
        return Ok(());
    }
    if !suggest {
        eprintln!(
            "one or more ports above are taken; the stack would fail to start (cargo xtask check ports --suggest prints replacements)"
        );
        return Err(Exit(1).into());
    }
    // A replacement is free on the host AND not one of the stack's own ports: the successor of
    // 8080 is 8081, which is the mock agents' default.
    for b in &bindings {
        let Binding::Port {
            on: true,
            var,
            default,
            ..
        } = b
        else {
            continue;
        };
        let val = value_of(var, default, &env_file);
        if !bound(&val)? {
            continue;
        }
        let from: u32 = val.parse().unwrap_or(0);
        println!("{var}={}", successor(from, &all, bound)?);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMPOSE: &str = "services:\n  db:\n    image: x\n    ports:\n      - \"127.0.0.1:${POSTGRES_PORT:-5432}:5432\"\n  bao:\n    profiles: [\"openbao\"]\n    ports:\n      - \"127.0.0.1:${OPENBAO_PORT:-8200}:8200\"\n  rustfs:\n    profiles:\n      - s3\n      - extra\n    ports:\n      - \"127.0.0.1:${RUSTFS_PORT:-9000}:9000\"\n    environment:\n      A: \"127.0.0.1:${NOT_A_PORT:-1}:1\"\n  odd:\n    ports:\n      - \"127.0.0.1:8000:80\"\n";

    fn port(on: bool, service: &str, var: &str, default: &str) -> Binding {
        Binding::Port {
            on,
            service: service.into(),
            var: var.into(),
            default: default.into(),
        }
    }

    #[test]
    fn a_published_port_names_its_variable_and_default() {
        assert_eq!(
            published("      - \"127.0.0.1:${POSTGRES_PORT:-5432}:5432\""),
            Some(("POSTGRES_PORT".to_string(), "5432".to_string()))
        );
        assert_eq!(published("      - \"127.0.0.1:8000:80\""), None);
        assert_eq!(published("      - \"127.0.0.1:${A:-x}:80\""), None);
    }

    #[test]
    fn bindings_are_on_for_no_profile_or_an_asked_one_and_unreadable_ones_are_flagged() {
        let got = read_bindings(COMPOSE, " app s3");
        assert_eq!(
            got,
            vec![
                port(true, "db", "POSTGRES_PORT", "5432"),
                port(false, "bao", "OPENBAO_PORT", "8200"),
                port(true, "rustfs", "RUSTFS_PORT", "9000"),
                Binding::Unreadable {
                    service: "odd".into(),
                    line: "      - \"127.0.0.1:8000:80\"".into()
                },
            ]
        );
    }

    #[test]
    fn the_committed_compose_file_is_fully_readable() {
        let text = fs::read_to_string(root().join("compose.yaml")).unwrap();
        let got = read_bindings(&text, " app");
        assert!(
            got.iter()
                .any(|b| matches!(b, Binding::Port { var, .. } if var == "POSTGRES_PORT"))
        );
        assert!(!got.iter().any(|b| matches!(b, Binding::Unreadable { .. })));
    }

    #[test]
    fn listeners_are_read_from_ss_and_netstat() {
        let ss = "State Recv-Q Send-Q Local Address:Port Peer\nLISTEN 0 4096 127.0.0.1:5432 0.0.0.0:*\nLISTEN 0 4096 [::]:8080 [::]:*\n";
        assert!(listed_by_ss(ss, "5432"));
        assert!(listed_by_ss(ss, "8080"));
        assert!(!listed_by_ss(ss, "543"));
        let ns = "Active\nProto Recv-Q Send-Q Local Address Foreign State\ntcp 0 0 0.0.0.0:9000 0.0.0.0:* LISTEN\ntcp6 0 0 :::8200 :::* LISTEN\n";
        assert!(listed_by_netstat(ns, "9000"));
        assert!(listed_by_netstat(ns, "8200"));
        assert!(!listed_by_netstat(ns, "000"));
    }

    #[test]
    fn the_env_file_gives_the_last_value_unquoted_and_an_empty_one_is_the_default() {
        let env = "A_PORT_X=1\nXTASK_TEST_PORT=\"7000\"\nXTASK_TEST_PORT=7001\n";
        assert_eq!(value_of("XTASK_TEST_PORT", "5", env), "7001");
        assert_eq!(
            value_of("XTASK_TEST_PORT", "5", "XTASK_TEST_PORT=\"7000\"\n"),
            "7000"
        );
        assert_eq!(value_of("XTASK_TEST_PORT", "5", "XTASK_TEST_PORT=\n"), "5");
        assert_eq!(value_of("XTASK_TEST_PORT", "5", ""), "5");
    }

    #[test]
    fn a_replacement_skips_the_stacks_own_ports_and_busy_ones() {
        let all = vec!["8080".to_string(), "8081".to_string()];
        let got = successor(8080, &all, |p| Ok(p == "8082")).unwrap();
        assert_eq!(got, 8083);
    }

    #[test]
    fn the_arguments_default_to_the_app_profile_and_refuse_unknown_options() {
        let a = parse_args(&["--suggest".into(), "x.yaml".into()]).unwrap();
        assert_eq!(
            (a.profiles.as_str(), a.suggest, a.files),
            (" app", true, vec!["x.yaml".to_string()])
        );
        let a = parse_args(&["--profile".into(), "s3".into(), "--profile=openbao".into()]).unwrap();
        assert_eq!(a.profiles, " s3 openbao");
        assert!(parse_args(&["--nope".into()]).is_err());
        assert!(parse_args(&["--profile".into()]).is_err());
    }
}
