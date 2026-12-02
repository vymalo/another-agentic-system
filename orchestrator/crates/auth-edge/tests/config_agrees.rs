//! The configuration refuses a trusted range by one rule and the authenticator by another that is
//! written separately (the configuration crate is pure and cannot depend on this one). They must
//! agree: a range the file accepts and the authenticator refuses would stop the process at start, and
//! one the file refuses and the authenticator takes would be a rule that is not enforced.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::io;
use std::path::Path;

use orch_auth_edge::Cidr;
use orch_config::Resolve;

struct Env;

impl Resolve for Env {
    fn env(&self, name: &str) -> Option<String> {
        (name == "DATABASE_URL").then(|| "postgres://u:pw@db/orch".to_owned())
    }

    fn read_file(&self, _: &Path) -> io::Result<String> {
        Err(io::Error::from(io::ErrorKind::NotFound))
    }
}

fn file_accepts(range: &str) -> bool {
    let text = format!(
        "version: 1\ndatabase:\n  url: {{ env: DATABASE_URL }}\nagents:\n  file: agents.yaml\nauth: {{ mode: edge, edge: {{ trustedPeers: ['{range}'] }}, defaultRole: user }}\n"
    );
    orch_config::load(&text, Path::new("/etc/orchestrator"), &Env).is_ok()
}

#[test]
fn the_file_and_the_authenticator_take_the_same_ranges() {
    for range in [
        "10.0.0.0/8",
        "10.42.0.0/16",
        "10.0.0.7/32",
        "172.16.0.0/12",
        "172.15.0.0/12",
        "172.16.0.0/11",
        "192.168.0.0/16",
        "192.168.0.0/15",
        "100.64.0.0/10",
        "100.0.0.0/8",
        "127.0.0.1/32",
        "169.254.0.0/16",
        "0.0.0.0/0",
        "8.8.8.8/32",
        "1.2.3.0/24",
        "fd00::/8",
        "fc00::/7",
        "fc00::/6",
        "fe80::/10",
        "::1/128",
        "::/0",
        "2001:db8::/32",
        "10.0.0.0/33",
        "fd00::/129",
        "10.0.0.1",
        "nonsense/8",
        "10.0.0.0/",
    ] {
        assert_eq!(
            file_accepts(range),
            Cidr::parse(range).is_ok(),
            "the file and the authenticator disagree on {range}"
        );
    }
}
