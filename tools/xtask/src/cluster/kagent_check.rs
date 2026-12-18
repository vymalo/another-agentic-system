//! `cluster kagent-check`: the checks of `dev/kagent/` that need no cluster (the Kagent E2E
//! workflow runs them first, on every pull request that touches the folder):
//!
//! * the charts pulled by version have the digests of `dev/kagent/UPSTREAM` (four for kagent 1.x and
//!   Substrate, two for kagent 0.10);
//! * the kagent chart renders with `kagent-values.yaml`, runs the controller and the bundled
//!   Postgres at the pinned digests and the WorkerPool's worker at its pinned digest, and has no UI
//!   replica, no tool server and no kmcp (what the values leave out stays out);
//! * every digest that `kagent-values.yaml`, `manifests.yaml` and `kind-config.yaml` name is one
//!   UPSTREAM records (they are copies, and drift);
//! * the manifests' kagent resources are valid against the CRDs of the pinned CRDs chart (their
//!   schemas, not their CEL rules);
//! * the same for kagent 0.10 (second section of UPSTREAM);
//! * the model mock's mappings parse and every plain script has its SSE twin (the runtime streams).
//!
//! Needs helm, jq and python3 with PyYAML and jsonschema (CI installs them with pip). Exit status 0
//! when every check passed.

use std::path::Path;

use anyhow::{Context, Result};

use super::kagent::{
    KAGENT_CHART, KAGENT_CRDS_CHART, SUBSTRATE_CHART, SUBSTRATE_CRDS_CHART, pull_chart,
    substrate_sets,
};
use super::{Proc, die, digests_in, parse_pins, pin, require_tools};
use crate::util::{TempDir, root};

const VALIDATE: &str = include_str!("kagent_validate.py");

/// Counts the failures and prints each check's line.
#[derive(Default)]
struct Report {
    failed: bool,
}

impl Report {
    fn ok(&self, what: &str) {
        println!("ok   {what}");
    }

    fn bad(&mut self, what: &str) {
        println!("FAIL {what}");
        self.failed = true;
    }

    fn check(&mut self, passed: bool, ok: &str, bad: &str) {
        if passed {
            self.ok(ok);
        } else {
            self.bad(bad);
        }
    }
}

/// Some line of the text holds every fragment, in that order (`grep -E 'a.*b'` with plain strings).
pub fn line_has(text: &str, fragments: &[&str]) -> bool {
    text.lines().any(|l| {
        let mut at = 0;
        fragments.iter().all(|f| match l[at..].find(f) {
            Some(i) => {
                at += i + f.len();
                true
            }
            None => false,
        })
    })
}

/// The index digest UPSTREAM records for an image, from its comment lines
/// (`#   <image><spaces>index sha256:<hex>`). With `any_tag` the image is a name and a colon, and
/// whatever tag follows is accepted; without it the image names its tag and nothing else.
pub fn recorded_digest(upstream: &str, image: &str, any_tag: bool) -> Option<String> {
    upstream.lines().find_map(|l| {
        let rest = l.strip_prefix("#   ")?.strip_prefix(image)?;
        let rest = if any_tag {
            rest.trim_start_matches(|c: char| !c.is_whitespace())
        } else {
            rest
        };
        let rest = rest.trim_start_matches(' ').strip_prefix("index sha256:")?;
        let hex: String = rest
            .chars()
            .take_while(|c| matches!(c, '0'..='9' | 'a'..='f'))
            .collect();
        (!hex.is_empty()).then(|| format!("sha256:{hex}"))
    })
}

/// A UI Deployment is rendered and nothing in the render says `replicas: 0`.
pub fn ui_has_replicas(render: &str) -> bool {
    render.contains("kagent-ui") && !render.contains("replicas: 0")
}

/// Something of Agent Substrate is in the render: its namespace, a WorkerPool or an ActorTemplate.
pub fn has_substrate(render: &str) -> bool {
    render
        .lines()
        .any(|l| l.contains("ate-system") || l == "kind: WorkerPool" || l == "kind: ActorTemplate")
}

/// A document of `kind: Agent` is in the render.
pub fn has_agent(render: &str) -> bool {
    render.lines().any(|l| l == "kind: Agent")
}

fn helm_template(name: &str, chart: &Path, extra: &[&str]) -> Result<String> {
    Proc::new("helm")
        .args(["template", name])
        .arg(chart)
        .args(extra)
        .output()
}

fn left_out(r: &mut Report, render: &str, prefix: &str) {
    for what in ["kagent-tools", "grafana", "kmcp"] {
        if line_has(render, &["image: ", what]) {
            r.bad(&format!(
                "{prefix}the render has an image of {what}, which the values leave out"
            ));
        } else {
            r.ok(&format!("{prefix}nothing of {what} in the render"));
        }
    }
}

fn copied_digests(r: &mut Report, kdir: &Path, upstream: &str, files: &[&str]) -> Result<()> {
    for f in files {
        let path = kdir.join(f);
        let text =
            std::fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
        for d in digests_in(&text) {
            r.check(
                upstream.contains(&d),
                &format!("{f}: {d} is in UPSTREAM"),
                &format!("{f}: {d} is not in UPSTREAM"),
            );
        }
    }
    Ok(())
}

fn validate_manifests(r: &mut Report, crds: &Path, manifests: &Path, group: &str) -> Result<()> {
    let (code, out, err) = Proc::new("python3")
        .args(["-I", "-c", VALIDATE])
        .arg(crds)
        .arg(manifests)
        .arg(group)
        .capture()?;
    print!("{out}");
    eprint!("{err}");
    if code != 0 {
        r.failed = true;
    }
    Ok(())
}

pub fn run() -> Result<()> {
    require_tools("kagent-check", &["helm", "jq", "python3"])?;
    let kdir = root().join("dev/kagent");
    let upstream =
        std::fs::read_to_string(kdir.join("UPSTREAM")).context("read dev/kagent/UPSTREAM")?;
    let pins = parse_pins(&upstream);
    let tmp = TempDir::new("kagent-check")?;
    let t = tmp.path();
    let file = "dev/kagent/UPSTREAM";
    let mut r = Report::default();

    let kagent_version = pin(&pins, "kagent_version", file)?.to_string();
    let substrate_version = pin(&pins, "substrate_version", file)?.to_string();
    let kagent_crds = pull_chart(
        t,
        &pins,
        KAGENT_CRDS_CHART,
        &kagent_version,
        "kagent_crds_digest",
    )?;
    let kagent = pull_chart(t, &pins, KAGENT_CHART, &kagent_version, "kagent_digest")?;
    pull_chart(
        t,
        &pins,
        SUBSTRATE_CRDS_CHART,
        &substrate_version,
        "substrate_crds_digest",
    )?;
    let substrate = pull_chart(
        t,
        &pins,
        SUBSTRATE_CHART,
        &substrate_version,
        "substrate_digest",
    )?;
    r.ok("the four charts have the pinned digests");

    // --- the render
    let values = kdir.join("kagent-values.yaml");
    let kagent_render = helm_template(
        "kagent",
        &kagent,
        &[
            "--namespace",
            "kagent",
            "--values",
            &values.to_string_lossy(),
        ],
    )?;
    // The render of Substrate must work with the same arguments the install uses.
    helm_template("substrate", &substrate, &{
        let mut a = vec!["--namespace", "ate-system"];
        a.extend(substrate_sets());
        a
    })?;
    r.ok("the charts render with our values");

    let controller_pin = pin(&pins, "kagent_digest", file)?
        .split(':')
        .next()
        .unwrap_or("");
    r.check(
        line_has(
            &kagent_render,
            &["image: ", &format!("controller:{kagent_version}@{controller_pin}")],
        ),
        "the controller runs at the pinned digest",
        &format!(
            "the controller runs at the pinned digest: no 'image: ...controller:{kagent_version}@{controller_pin}' in the render"
        ),
    );
    let controller_digest = recorded_digest(
        &upstream,
        &format!("ghcr.io/kagent-dev/kagent/controller:{kagent_version}"),
        false,
    )
    .unwrap_or_default();
    r.check(
        kagent_render.contains(&format!("controller:{kagent_version}@{controller_digest}")),
        "... which is the digest UPSTREAM records for it",
        &format!("the controller's digest in kagent-values.yaml is not the one in UPSTREAM ({controller_digest})"),
    );
    let postgres_digest =
        recorded_digest(&upstream, "docker.io/library/postgres:", true).unwrap_or_default();
    r.check(
        line_has(
            &kagent_render,
            &["postgres:", &format!("@{postgres_digest}")],
        ),
        "the bundled Postgres runs at the digest UPSTREAM records",
        &format!("the bundled Postgres' digest is not the one in UPSTREAM ({postgres_digest})"),
    );
    let worker_digest = recorded_digest(
        &upstream,
        "ghcr.io/kagent-dev/substrate/ateom-gvisor:",
        true,
    )
    .unwrap_or_default();
    r.check(
        line_has(
            &kagent_render,
            &["workerImage: ", &format!("@{worker_digest}")],
        ),
        "the WorkerPool's worker runs at the digest UPSTREAM records",
        &format!("the worker image's digest is not the one in UPSTREAM ({worker_digest})"),
    );
    left_out(&mut r, &kagent_render, "");
    r.check(
        !ui_has_replicas(&kagent_render),
        "the UI has no replicas",
        "the UI Deployment has replicas",
    );

    // --- the digests the files copy
    copied_digests(
        &mut r,
        &kdir,
        &upstream,
        &["kagent-values.yaml", "manifests.yaml", "kind-config.yaml"],
    )?;

    // --- the manifests against the CRDs
    let crds_render = helm_template("crds", &kagent_crds, &["--set", "kmcp.enabled=false"])?;
    let crds_file = t.join("crds.yaml");
    std::fs::write(&crds_file, crds_render)?;
    validate_manifests(
        &mut r,
        &crds_file,
        &kdir.join("manifests.yaml"),
        "api.kagent.dev/",
    )?;

    // --- the mock model's mappings
    let plain = kdir.join("wiremock/mappings/kagent-mock.json");
    let stream = kdir.join("wiremock/mappings/kagent-mock-stream.json");
    let (code, _) = Proc::new("jq")
        .args(["-e", ".mappings | length > 0"])
        .arg(&plain)
        .arg(&stream)
        .probe()?;
    r.check(
        code == 0,
        "the mappings parse",
        "a mapping file does not parse",
    );
    let missing = Proc::new("jq")
        .args(["-n", "--slurpfile", "p"])
        .arg(&plain)
        .args(["--slurpfile", "s"])
        .arg(&stream)
        .arg(r#"[$p[0].mappings[].name] - [$s[0].mappings[].metadata.twinOf] | join("; ")"#)
        .output()?;
    r.check(
        missing.trim() == r#""""#,
        "every script has its SSE twin",
        &format!("scripts without a twin: {}", missing.trim()),
    );

    // --- kagent 0.10 (the second section of UPSTREAM)
    let v010 = pin(&pins, "kagent010_version", file)?.to_string();
    let crds010 = pull_chart(t, &pins, KAGENT_CRDS_CHART, &v010, "kagent010_crds_digest")?;
    let chart010 = pull_chart(t, &pins, KAGENT_CHART, &v010, "kagent010_digest")?;
    r.ok("the two charts of kagent 0.10 have the pinned digests");
    let values010 = kdir.join("kagent-values-0.10.yaml");
    let render010 = helm_template(
        "kagent",
        &chart010,
        &[
            "--namespace",
            "kagent",
            "--values",
            &values010.to_string_lossy(),
        ],
    )?;
    r.ok("the 0.10 chart renders with our values");
    // The controller's image is in the Deployment; the runtime's is in the controller's ConfigMap (GO_IMAGE_TAG), which the controller turns into the agent's image.
    let d = recorded_digest(
        &upstream,
        &format!("ghcr.io/kagent-dev/kagent/controller:{v010}"),
        false,
    )
    .unwrap_or_default();
    r.check(
        !d.is_empty()
            && line_has(
                &render010,
                &["image: ", &format!("kagent/controller:{v010}@{d}")],
            ),
        &format!("0.10: the controller runs at the digest UPSTREAM records ({d})"),
        &format!(
            "0.10: the controller is not at the digest UPSTREAM records ({}) in the render",
            if d.is_empty() { "none" } else { &d }
        ),
    );
    let d = recorded_digest(
        &upstream,
        &format!("ghcr.io/kagent-dev/kagent/golang-adk:{v010}"),
        false,
    )
    .unwrap_or_default();
    r.check(
        !d.is_empty() && render010.contains(&format!("GO_IMAGE_TAG: \"{v010}@{d}\"")),
        &format!("0.10: the Go runtime is given at the digest UPSTREAM records ({d})"),
        &format!(
            "0.10: GO_IMAGE_TAG is not {v010}@{} in the render",
            if d.is_empty() { "none" } else { &d }
        ),
    );
    left_out(&mut r, &render010, "0.10: ");
    // 0.10 runs an agent as a Deployment: nothing of Agent Substrate (its namespace, its WorkerPool, its ActorTemplates) is installed or enabled
    r.check(
        !has_substrate(&render010),
        "0.10: nothing of Agent Substrate in the render",
        "0.10: the render has something of Agent Substrate, which 0.10 does not need",
    );
    r.check(
        !has_agent(&render010),
        "0.10: no built-in agent in the render",
        "0.10: the render has an Agent (a built-in agent the values should turn off)",
    );
    r.check(
        !ui_has_replicas(&render010),
        "0.10: the UI has no replicas",
        "0.10: the UI Deployment has replicas",
    );
    r.check(
        render010.contains("A2A_BASE_URL: \"http://kagent010-control-plane:30083\""),
        "0.10: the card advertises the node's address on the docker network kind",
        "0.10: A2A_BASE_URL is not http://kagent010-control-plane:30083 in the render",
    );
    copied_digests(
        &mut r,
        &kdir,
        &upstream,
        &[
            "kagent-values-0.10.yaml",
            "manifests-0.10.yaml",
            "kind-config-0.10.yaml",
        ],
    )?;
    let crds010_render = helm_template("crds", &crds010, &[])?;
    let crds010_file = t.join("crds010.yaml");
    std::fs::write(&crds010_file, crds010_render)?;
    validate_manifests(
        &mut r,
        &crds010_file,
        &kdir.join("manifests-0.10.yaml"),
        "kagent.dev/",
    )?;

    if r.failed {
        println!("kagent static checks FAILED");
        return Err(die(""));
    }
    println!("kagent static checks passed");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const UPSTREAM: &str = "\
#   ghcr.io/kagent-dev/kagent/controller:1.0.0-alpha8        index sha256:6ced2268d62f60a3a4347e080d0f33af08a413894845fbfe6b561b1a304764a2
#   docker.io/library/postgres:18.6-alpine3.23               index sha256:885cf05d376c7cf27afef02073e6bdac3841252537f16e244fd1c1e6a7c99fb1  (kagent's bundled database)
#   ghcr.io/kagent-dev/substrate/ateom-gvisor:v0.4.0-alpha1  index sha256:a1ce5b950724c6167889324df6729ccf8c5b3b2963863f4602c21c17587ba454  (the worker)
#   ghcr.io/kagent-dev/kagent/controller:0.10.3  index sha256:b2572a59386b6bac1f5e652e135fdad54c0ee603d3f9ee60eb7c80bbaedf9b76
";

    #[test]
    fn a_recorded_digest_is_found_by_the_image_and_its_exact_tag() {
        assert_eq!(
            recorded_digest(
                UPSTREAM,
                "ghcr.io/kagent-dev/kagent/controller:1.0.0-alpha8",
                false
            )
            .as_deref(),
            Some("sha256:6ced2268d62f60a3a4347e080d0f33af08a413894845fbfe6b561b1a304764a2")
        );
        assert_eq!(
            recorded_digest(
                UPSTREAM,
                "ghcr.io/kagent-dev/kagent/controller:0.10.3",
                false
            )
            .as_deref(),
            Some("sha256:b2572a59386b6bac1f5e652e135fdad54c0ee603d3f9ee60eb7c80bbaedf9b76")
        );
        assert_eq!(
            recorded_digest(
                UPSTREAM,
                "ghcr.io/kagent-dev/kagent/controller:1.0.0",
                false
            ),
            None,
            "a tag that only starts like another is another tag"
        );
    }

    #[test]
    fn a_recorded_digest_accepts_any_tag_when_asked() {
        assert_eq!(
            recorded_digest(UPSTREAM, "docker.io/library/postgres:", true).as_deref(),
            Some("sha256:885cf05d376c7cf27afef02073e6bdac3841252537f16e244fd1c1e6a7c99fb1")
        );
        assert_eq!(
            recorded_digest(UPSTREAM, "ghcr.io/kagent-dev/substrate/ateom-gvisor:", true)
                .as_deref(),
            Some("sha256:a1ce5b950724c6167889324df6729ccf8c5b3b2963863f4602c21c17587ba454")
        );
        assert_eq!(
            recorded_digest(UPSTREAM, "docker.io/library/redis:", true),
            None
        );
    }

    #[test]
    fn a_line_holds_its_fragments_in_order() {
        let t = "a\n        image: ghcr.io/x/controller:1@sha256\nz\n";
        assert!(line_has(t, &["image: ", "controller:1@sha256"]));
        assert!(!line_has(t, &["controller:", "image: "]));
        assert!(!line_has(t, &["image: ", "kmcp"]));
        assert!(
            !line_has("image: a\nkmcp\n", &["image: ", "kmcp"]),
            "fragments on two lines do not match"
        );
    }

    #[test]
    fn the_ui_has_replicas_unless_it_is_scaled_to_zero_or_absent() {
        assert!(ui_has_replicas("name: kagent-ui\nreplicas: 1\n"));
        assert!(!ui_has_replicas("name: kagent-ui\nreplicas: 0\n"));
        assert!(!ui_has_replicas("name: kagent-controller\n"));
    }

    #[test]
    fn substrate_and_agents_are_told_by_whole_lines() {
        assert!(has_substrate("metadata:\n  namespace: ate-system\n"));
        assert!(has_substrate("kind: WorkerPool\n"));
        assert!(has_substrate("kind: ActorTemplate\n"));
        assert!(!has_substrate("kind: Deployment\n"));
        assert!(has_agent("---\nkind: Agent\n"));
        assert!(!has_agent("kind: AgentTemplate\n"));
    }

    #[test]
    fn every_digest_the_checks_read_is_recorded_in_the_real_upstream_file() {
        let text = std::fs::read_to_string(root().join("dev/kagent/UPSTREAM")).unwrap();
        let pins = parse_pins(&text);
        let v = &pins["kagent_version"];
        let v010 = &pins["kagent010_version"];
        for (image, any_tag) in [
            (format!("ghcr.io/kagent-dev/kagent/controller:{v}"), false),
            ("docker.io/library/postgres:".to_string(), true),
            (
                "ghcr.io/kagent-dev/substrate/ateom-gvisor:".to_string(),
                true,
            ),
            (
                format!("ghcr.io/kagent-dev/kagent/controller:{v010}"),
                false,
            ),
            (
                format!("ghcr.io/kagent-dev/kagent/golang-adk:{v010}"),
                false,
            ),
        ] {
            assert!(recorded_digest(&text, &image, any_tag).is_some(), "{image}");
        }
        for key in [
            "kagent_digest",
            "kagent_crds_digest",
            "substrate_digest",
            "substrate_crds_digest",
            "kagent010_digest",
            "kagent010_crds_digest",
            "kind_node_image",
            "kubectl_ate_sha256",
        ] {
            assert!(pins.contains_key(key), "{key}");
        }
    }

    #[test]
    fn the_validator_script_ships_with_the_binary() {
        assert!(VALIDATE.contains("jsonschema.Draft7Validator"));
        assert!(VALIDATE.contains("sys.exit(bad)"));
    }
}
