//! A push notification, end to end (ADR 0077, docs/api/notifications-v1.md, issue #384 slice N8): a
//! person registers the Web Push subscription of their browser, a thread of theirs waits for them or
//! ends while they are away, and the orchestrator pushes to a push service over https. The push
//! service is `mock-push` (dev/mock-push), which verifies the VAPID token and the aes128gcm body of
//! each push, decrypts it with the device's test keypair and records what it got. The agent is
//! `mock-coder` (dev/wiremock/agent): a message with the word `ask` makes it stop at input-required,
//! any other ends with a pull request and `completed`.
//!
//! `cargo xtask dev e2e notify` needs the `app` profile (`docker compose --profile app up -d --build
//! --wait`), and node, which makes the test keypairs. dev/orchestrator.yaml has a `push` section with
//! `testOnly: true` and `testOnlyEgressAllow: [mock-push]`: `mock-push` resolves to a private address,
//! which the egress guard refuses for every other host.
//!
//! The checks:
//! * the guard is as strict as ever at the registration: an `http` endpoint, a private address, a
//!   loopback name and a name the allowance does not name are 422 `invalid_endpoint`, while
//!   `https://mock-push:8443/...` is taken; listMyDevices holds no endpoint or key;
//! * AWAY: a thread stops at input-required while no stream of the person is open: the mock got ONE
//!   push for each of the two devices, every check of the mock passed, and the plaintext is `{v, id,
//!   kind, thread, count}` and nothing else: `needs_you`, this thread, count 1. getNotification answers
//!   what matches the push, and another person's read is a 404;
//! * PRESENT: while device A holds a connect stream of that thread open, the agent asks again: device B
//!   (the control) gets a second push, with a new id, and device A gets none;
//! * DONE: a thread that ends while the person is away pushes `done` or `pull_request` to each device,
//!   once per kind;
//! * with docker compose: the orchestrator's log has the warning that the test-only allowance is set,
//!   and holds no endpoint, key or payload.
//!
//! The devices are deleted once the scenario has ended, however it ended. Variables (defaults match
//! compose.yaml on one machine): `BASE_URL`, `EDGE_PORT` (8080), `AUTH_EMAIL` (notify@example.com) and
//! `OTHER_EMAIL` (notify-other@example.com), users of dev/mock-oidc/users.json, `AGENT_ID`
//! (mock-coder), `MOCK_PUSH_URL`, `MOCK_PUSH_PORT` (8107: the certificate names 127.0.0.1),
//! `MOCK_PUSH_CA` (the dev CA's file; unset, it is read from the `mock-push` container), `PUSH_HOST`
//! (mock-push:8443, the name the orchestrator reaches the push service by), `TIMEOUT` (60, the seconds
//! to wait for a push and for a run), `RPC_TIMEOUT` (60), `REQUIRE_DOCKER` (1: a log that docker
//! compose cannot show is a failure, as it is in CI). `OIDC_ROLES` and `AUTH_BEARER` are not read.

use std::process::Command;
use std::time::Duration;

use anyhow::{Context, Result};

use super::docker::Docker;
use super::rpc::{Arg, Rpc, auth_header, error_code};
use super::scene::{
    curl, docker_required, edge, give_up, holds, log_of_service, made, show, stop, verdict,
};
use super::tidy::{Watch, watched};
use super::{Env, Sheet, jq, jqr, listed_agents, require_tools, run_message, uuid};
use crate::util::TempDir;

const EMAIL: &str = "notify@example.com";
const HALF: Duration = Duration::from_millis(500);

/// The mock push service, as the host reaches it.
struct Push {
    url: String,
    ca: String,
}

impl Push {
    /// `curl` on the mock: whether it answered, and what.
    fn call(&self, args: &[&str]) -> Result<(bool, String)> {
        let mut all = vec!["-sS", "--max-time", "20", "--noproxy", "*"];
        if !self.ca.is_empty() {
            all.extend(["--cacert", &self.ca]);
        }
        all.extend(args);
        let (ok, body, _) = curl(&all)?;
        Ok((ok, body))
    }

    /// The recorded pushes of `device`, of `thread` when one is given.
    fn deliveries(&self, device: &str, thread: &str) -> Result<String> {
        let url = format!("{}/__admin/deliveries?name={device}", self.url);
        let program = r#"[.[] | select($t == "" or .payload.thread == $t)]"#;
        let args = ["-c", "--arg", "t", thread, program];
        Ok(jq(&args, &self.call(&[&url])?.1)?.1)
    }
}

struct Config {
    person: Rpc,
    other: Rpc,
    agent: String,
    push: Push,
    host: String,
    timeout: u64,
    docker: Docker,
    docker_required: bool,
    /// The unit of the pauses for what must not come.
    second: Duration,
}

/// A subscription as a browser holds it.
struct Device {
    /// Its name at the mock, which is in its endpoint.
    name: String,
    /// `{privateKey, p256dh, auth}`, base64url.
    keys: String,
    p256dh: String,
    auth: String,
}

impl Device {
    /// A P-256 keypair and an authentication secret.
    fn new(name: String) -> Result<Self> {
        let out = Command::new("node")
            .args(["-e", KEYS])
            .output()
            .context("run node")?;
        let keys = String::from_utf8_lossy(&out.stdout).into_owned();
        Ok(Self {
            p256dh: jqr(".p256dh", &keys)?,
            auth: jqr(".auth", &keys)?,
            name,
            keys,
        })
    }

    fn registration(&self, endpoint: &str) -> Result<String> {
        made(
            &[
                Arg::Text("endpoint", endpoint),
                Arg::Text("p256dh", &self.p256dh),
                Arg::Text("auth", &self.auth),
                Arg::Text("label", &format!("{LABEL}{}", self.name)),
            ],
            r#"{channel: "webpush", platform: "web", label: $label, subscription: {endpoint: $endpoint, keys: {p256dh: $p256dh, auth: $auth}}}"#,
        )
    }
}

/// What a device of this scenario is labelled with, before its name.
const LABEL: &str = "notify e2e ";
const KEYS: &str = r#"
    const { createECDH, randomBytes } = require("node:crypto");
    const e = createECDH("prime256v1");
    e.generateKeys();
    process.stdout.write(JSON.stringify({
      privateKey: Buffer.concat([Buffer.alloc(32), e.getPrivateKey()]).subarray(-32).toString("base64url"),
      p256dh: e.getPublicKey().toString("base64url"),
      auth: randomBytes(16).toString("base64url"),
    }));"#;

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    let docker = Docker::of(vec!["docker".into()]);
    run_with(env, sheet, docker, watched, Duration::from_secs(1))
}

fn run_with(
    env: &Env,
    sheet: &mut Sheet,
    docker: Docker,
    watch: Watch,
    second: Duration,
) -> Result<i32> {
    let env = env.without(&["OIDC_ROLES", "AUTH_BEARER"]);
    let body = body(&env, sheet, docker, watch, second);
    verdict(sheet, body, "notify e2e")
}

/// Deletes the devices of the run of `stamp`: each holds a sealed address.
pub(super) fn tidy(env: &Env, stamp: &str) -> Result<()> {
    let env = env.without(&["OIDC_ROLES", "AUTH_BEARER"]);
    let auth = auth_header(&env, &env.or("AUTH_EMAIL", EMAIL))?;
    let person = Rpc::new(&env, &edge(&env), auth)?;
    let devices = person.call("listMyDevices", &[])?;
    let ids = show(
        &devices.body,
        &[Arg::Text("stamp", stamp)],
        ".devices[] | select(.label | endswith($stamp)) | .id",
    )?;
    for id in ids.lines() {
        person.call("deleteDevice", &[Arg::Text("deviceId", id)])?;
    }
    Ok(())
}

fn have_compose(docker: &Docker) -> Result<bool> {
    Ok(docker.found() && docker.run(&["compose", "version"])?.status.success())
}

fn body(
    env: &Env,
    sheet: &mut Sheet,
    docker: Docker,
    watch: Watch,
    second: Duration,
) -> Result<()> {
    require_tools(&["curl", "jq", "node"])?;
    let signed = |email: &str| match auth_header(env, email) {
        Ok(auth) => Rpc::new(env, &edge(env), auth),
        Err(why) => stop(
            2,
            &format!(
                "{why:#}\nno token for {email}: is mock-oidc up, built with that user (dev/mock-oidc/users.json)?"
            ),
        ),
    };
    let person = signed(&env.or("AUTH_EMAIL", EMAIL))?;
    let other = signed(&env.or("OTHER_EMAIL", "notify-other@example.com"))?;
    let dir = TempDir::new("notify")?;
    let default = format!("https://127.0.0.1:{}", env.or("MOCK_PUSH_PORT", "8107"));
    let push = Push {
        url: env.url("MOCK_PUSH_URL", &default),
        ca: the_ca(env, &docker, &dir)?,
    };
    if !push.call(&[&format!("{}/healthz", push.url)])?.0 {
        let line = format!(
            "the mock push service does not answer at {}: is this the app profile of compose.yaml?",
            push.url
        );
        return stop(2, &line);
    }
    let config = Config {
        person,
        other,
        agent: env.or("AGENT_ID", "mock-coder"),
        push,
        host: env.or("PUSH_HOST", "mock-push:8443"),
        timeout: env.seconds("TIMEOUT", 60)?,
        docker_required: docker_required(env),
        docker,
        second,
    };
    let journal = format!("{}/__admin/deliveries", config.push.url);
    config.push.call(&["-X", "DELETE", &journal])?;
    let agents = listed_agents(&config.person)?;
    if !agents.split(' ').any(|a| a == config.agent) {
        let line = format!(
            "the agent '{}' is not listed by listAgents: is this the app profile of compose.yaml, with dev/agents.yaml?",
            config.agent
        );
        return stop(2, &line);
    }

    // The random end of a UUID.
    let stamp = uuid()?.rsplit('-').next().unwrap_or_default().to_string();
    let a = Device::new(format!("a-{stamp}"))?;
    let b = Device::new(format!("b-{stamp}"))?;
    let vapid = vapid_key(&config, sheet)?;
    config.the_guard(sheet, &a)?;
    // From here an end, whatever the reason, deletes the devices of this run.
    let _tidied = watch(&["notify", &stamp])?;
    let id_a = config.register(sheet, &a, &vapid, dir.path())?;
    let id_b = config.register(sheet, &b, &vapid, dir.path())?;
    sheet.ok(&format!(
        "two devices are registered: A ({id_a}) and B ({id_b}), endpoints https://{}/push/...",
        config.host
    ));
    let devices = config.person.call("listMyDevices", &[])?.body;
    let shown = ["/push/", &config.host, &a.p256dh, &a.auth]
        .iter()
        .any(|word| devices.contains(word));
    sheet.check(
        !shown,
        "listMyDevices shows no endpoint and no key",
        &format!("listMyDevices shows an endpoint or a key: {devices}"),
    );
    let thread = config.away(sheet, &a, &b, &stamp)?;
    config.present(sheet, &thread, &id_a, [&a, &b], &stamp)?;
    config.done(sheet, &a, &b, &stamp)?;
    config.the_log(sheet, &a, &b, &stamp)
}

/// The file of the CA of the mock push service.
pub(super) fn the_ca(env: &Env, docker: &Docker, dir: &TempDir) -> Result<String> {
    if let Some(ca) = env.get("MOCK_PUSH_CA") {
        return Ok(ca);
    }
    // A mock over plain http has none.
    if env.or("MOCK_PUSH_URL", "").starts_with("http://") {
        return Ok(String::new());
    }
    let ca = dir.path().join("ca.pem").display().to_string();
    let copied = have_compose(docker)?
        && docker
            .app(&["cp", "mock-push:/tls/ca.pem", &ca])?
            .status
            .success();
    if copied {
        return Ok(ca);
    }
    stop(
        2,
        "the CA of the mock push service is not known: set MOCK_PUSH_CA, or run this where docker compose can read it from the stack (docker compose --profile app up -d --wait)",
    )
}

fn vapid_key(config: &Config, sheet: &mut Sheet) -> Result<String> {
    let told = config.person.call("getConfig", &[])?.body;
    let key = jqr(".notifications.vapidPublicKey // empty", &told)?;
    if key.is_empty() {
        return give_up(
            sheet,
            "getConfig has no notifications.vapidPublicKey: does dev/orchestrator.yaml have its push section?",
        );
    }
    sheet.ok("getConfig tells the web notifications.vapidPublicKey");
    Ok(key)
}

fn count(pushes: &str) -> Result<String> {
    jqr("length", pushes)
}

fn same(sheet: &mut Sheet, name: &str, got: &str, want: &str) {
    sheet.check(
        got == want,
        &format!("{name}: {want}"),
        &format!("{name}: expected '{want}', got '{got}'"),
    );
}

impl Config {
    fn the_guard(&self, sheet: &mut Sheet, device: &Device) -> Result<()> {
        for endpoint in [
            &format!("http://{}/push/x", self.host),
            "https://127.0.0.1:8443/push/x",
            "https://10.0.0.5/push/x",
            "https://169.254.169.254/latest",
            "https://localhost/push/x",
        ] {
            let body = device.registration(endpoint)?;
            let reply = self
                .person
                .call("registerDevice", &[Arg::Json("body", &body)])?;
            let code = error_code(&reply.body)?;
            sheet.check(
                reply.status == "422" && code == "invalid_endpoint",
                &format!("the guard still refuses {endpoint} (422 invalid_endpoint)"),
                &format!(
                    "the guard let {endpoint} through or said another word: HTTP {} {code}",
                    reply.status
                ),
            );
        }
        Ok(())
    }

    /// The id of the device; the mock is told its keys, so that it can decrypt.
    fn register(
        &self,
        sheet: &mut Sheet,
        device: &Device,
        vapid: &str,
        dir: &std::path::Path,
    ) -> Result<String> {
        let name = &device.name;
        let body = device.registration(&format!("https://{}/push/{name}", self.host))?;
        let reply = self
            .person
            .call("registerDevice", &[Arg::Json("body", &body)])?;
        let id = jqr(".id // empty", &reply.body)?;
        if id.is_empty() {
            return give_up(sheet, &format!("registerDevice for {name} gave no id"));
        }
        let keys = made(
            &[Arg::Json("d", &device.keys), Arg::Text("k", vapid)],
            "{privateKey: $d.privateKey, authSecret: $d.auth, vapidPublicKey: $k}",
        )?;
        let file = dir.join(name);
        std::fs::write(&file, keys)?;
        let data = format!("@{}", file.display());
        let url = format!("{}/__admin/subscriptions/{name}", self.push.url);
        let args = ["-X", "PUT", "--data-binary", &data, &url];
        if !self.push.call(&args)?.0 {
            return give_up(sheet, &format!("the mock refused the keys of {name}"));
        }
        Ok(id)
    }

    fn message(&self, sheet: &mut Sheet, name: &str, thread: &str, text: &str) -> Result<()> {
        let (code, _) = run_message(&self.person, &self.agent, thread, text, "{}", self.timeout)?;
        same(sheet, name, &code, "200");
        Ok(())
    }

    /// The pushes of `device` for the thread, once there are `wanted` or `TIMEOUT` has passed.
    fn wait_pushes(&self, device: &Device, wanted: u64, thread: &str) -> Result<String> {
        let mut looks = 0;
        loop {
            let pushes = self.push.deliveries(&device.name, thread)?;
            looks += 1;
            if count(&pushes)?.parse::<u64>().unwrap_or(0) >= wanted || looks >= self.timeout * 2 {
                return Ok(pushes);
            }
            std::thread::sleep(HALF);
        }
    }

    /// One push, as the contract says.
    fn check_push(
        &self,
        sheet: &mut Sheet,
        what: &str,
        push: &str,
        thread: &str,
        kinds: &[&str],
    ) -> Result<()> {
        let aud = format!("https://{}", self.host);
        let keys = "the payload has exactly v, id, kind, thread and count";
        same(
            sheet,
            &format!("{what}: the mock's own checks (VAPID, headers, aes128gcm) passed"),
            &jqr(".ok", push)?,
            "true",
        );
        same(
            sheet,
            &format!("{what}: {keys}"),
            &jq(&["-c", ".payload | keys"], push)?.1,
            r#"["count","id","kind","thread","v"]"#,
        );
        same(sheet, &format!("{what}: v"), &jqr(".payload.v", push)?, "1");
        same(
            sheet,
            &format!("{what}: thread"),
            &jqr(".payload.thread", push)?,
            thread,
        );
        let kind = jqr(".payload.kind", push)?;
        sheet.check(
            kinds.contains(&kind.as_str()),
            &format!("{what}: kind {kind}"),
            &format!("{what}: kind '{kind}' is not {}", kinds.join(" or ")),
        );
        same(
            sheet,
            &format!("{what}: count"),
            &jqr(".payload.count", push)?,
            "1",
        );
        sheet.check(
            holds(push, &[], r#".payload.id | test("^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$")"#)?,
            &format!("{what}: id is a UUID"),
            &format!("{what}: id is not a UUID"),
        );
        same(
            sheet,
            &format!("{what}: the audience of the VAPID token is the push service's origin"),
            &jqr(".vapid.aud", push)?,
            &aud,
        );
        same(
            sheet,
            &format!("{what}: Content-Encoding"),
            &jqr(".headers.contentEncoding", push)?,
            "aes128gcm",
        );
        sheet.check(
            holds(push, &[], "(.headers.ttl | tonumber) as $t | $t >= 1 and $t <= 86400 and (.headers.topic | length) == 32 and .body.paddedToBlock")?,
            &format!("{what}: TTL is 1 s to 24 h, the Topic has 32 characters and the body is padded to 256"),
            &format!("{what}: TTL, Topic or padding: {}", jq(&["-c", "{headers, body}"], push)?.1),
        );
        Ok(())
    }

    /// The thread waits for the person, no stream open.
    fn away(&self, sheet: &mut Sheet, a: &Device, b: &Device, stamp: &str) -> Result<String> {
        sheet.say("== away: a thread asks the person a question while no stream of theirs is open");
        let thread = uuid()?;
        let text = format!("ask which branch to base this on {stamp}");
        self.message(sheet, "the run that asks answered", &thread, &text)?;
        let mut firsts = Vec::new();
        for (who, device) in [("device A", a), ("device B", b)] {
            let pushes = self.wait_pushes(device, 1, &thread)?;
            same(
                sheet,
                &format!("{who} got one push for the thread"),
                &count(&pushes)?,
                "1",
            );
            firsts.push(jq(&["-c", ".[0] // empty"], &pushes)?.1);
        }
        let [first_a, first_b] = firsts.as_slice() else {
            return Ok(thread);
        };
        // Neither is checked when one is missing: its count has failed.
        if first_a.is_empty() || first_b.is_empty() {
            return Ok(thread);
        }
        self.check_push(sheet, "device A", first_a, &thread, &["needs_you"])?;
        self.check_push(sheet, "device B", first_b, &thread, &["needs_you"])?;
        same(
            sheet,
            "device A: Urgency of a wait",
            &jqr(".headers.urgency", first_a)?,
            "high",
        );
        self.read_back(sheet, first_b, &thread, stamp)?;
        Ok(thread)
    }

    /// The notification of `push`, read by its id.
    fn read_back(&self, sheet: &mut Sheet, push: &str, thread: &str, stamp: &str) -> Result<()> {
        let id = jqr(".payload.id", push)?;
        let args = [Arg::Text("notificationId", &id)];
        let read = self.person.call("getNotification", &args)?.body;
        same(
            sheet,
            "getNotification: exactly id, kind, thread, count and at",
            &jq(&["-c", "keys"], &read)?.1,
            r#"["at","count","id","kind","thread"]"#,
        );
        same(sheet, "getNotification: id", &jqr(".id", &read)?, &id);
        same(
            sheet,
            "getNotification: kind matches the push",
            &jqr(".kind", &read)?,
            &jqr(".payload.kind", push)?,
        );
        same(
            sheet,
            "getNotification: thread matches the push",
            &jqr(".thread", &read)?,
            thread,
        );
        same(
            sheet,
            "getNotification: count matches the push",
            &jqr(".count", &read)?,
            &jqr(".payload.count", push)?,
        );
        sheet.check(
            holds(&read, &[], r#".at | test("^[0-9]{4}-[0-9]{2}-[0-9]{2}T")"#)?,
            "getNotification: at is an RFC 3339 time",
            &format!("getNotification: at is not a time: {read}"),
        );
        sheet.check(
            !read.contains("which branch") && !read.contains(stamp),
            "getNotification holds no word of the thread",
            &format!("getNotification holds words of the thread: {read}"),
        );
        same(
            sheet,
            "another person reading that notification",
            &self.other.status("getNotification", &args)?,
            "404",
        );
        let never = uuid()?;
        let args = [Arg::Text("notificationId", &never)];
        let status = self.person.status("getNotification", &args)?;
        same(sheet, "a notification that never was", &status, "404");
        Ok(())
    }

    /// Device A shows the thread, device B does not.
    fn present(
        &self,
        sheet: &mut Sheet,
        thread: &str,
        id_a: &str,
        [a, b]: [&Device; 2],
        stamp: &str,
    ) -> Result<()> {
        sheet.say(
            "== present: device A holds the thread's connect stream open; the agent asks again",
        );
        let open = self.person.start_frames(
            "connectThread",
            &[Arg::Text("threadId", thread), Arg::Text("deviceId", id_a)],
            50,
        )?;
        // The lease is taken as the stream opens: the request gets a moment to arrive.
        std::thread::sleep(self.second * 3);
        let text = format!("ask again which branch {stamp}");
        self.message(sheet, "the run that asks again answered", thread, &text)?;
        let pushes = self.wait_pushes(b, 2, thread)?;
        let got = count(&pushes)?;
        same(
            sheet,
            "device B (the person's other device) got a second push for the thread",
            &got,
            "2",
        );
        if got.parse::<u64>().unwrap_or(0) >= 2 {
            sheet.check(
                holds(&pushes, &[], ".[0].payload.id != .[1].payload.id")?,
                "the second push is a new notification (a new id)",
                "the second push repeats the first one's id",
            );
            same(
                sheet,
                "the second push says needs_you with count 1 (the first wait was answered)",
                &jq(&["-c", ".[1].payload | [.kind, .count]"], &pushes)?.1,
                r#"["needs_you",1]"#,
            );
        }
        // B's push is the control: the dispatcher has judged both devices of that notification by now.
        // A slow row gets a moment all the same.
        std::thread::sleep(self.second * 3);
        same(
            sheet,
            "device A, which shows the thread, got no second push",
            &count(&self.push.deliveries(&a.name, thread)?)?,
            "1",
        );
        drop(open);
        Ok(())
    }

    /// A thread ends while the person is away.
    fn done(&self, sheet: &mut Sheet, a: &Device, b: &Device, stamp: &str) -> Result<()> {
        sheet.say("== done: another thread ends while the person is away");
        let thread = uuid()?;
        let text = format!("write the release notes {stamp}");
        self.message(sheet, "the run that ends answered", &thread, &text)?;
        for (who, device) in [("device A", a), ("device B", b)] {
            let pushes = self.wait_pushes(device, 1, &thread)?;
            let first = jq(&["-c", ".[0] // empty"], &pushes)?.1;
            if first.is_empty() {
                sheet.bad(&format!("{who} got no push for the thread that ended"));
                continue;
            }
            let what = format!("{who} (end of a thread)");
            self.check_push(sheet, &what, &first, &thread, &["done", "pull_request"])?;
            if who == "device B" {
                same(
                    sheet,
                    "device B: Urgency of an end",
                    &jqr(".headers.urgency", &first)?,
                    "normal",
                );
            }
        }
        std::thread::sleep(self.second * 3);
        // A pull request and the end of the job are two commits of the log, so each device may be told
        // both; never one kind twice.
        for device in [a, b] {
            let name = &device.name;
            let kinds = jq(
                &["-c", "[.[].payload.kind] | sort"],
                &self.push.deliveries(name, &thread)?,
            )?
            .1;
            sheet.check(
                holds(
                    &kinds,
                    &[],
                    "length >= 1 and length <= 2 and (. == (. | unique))",
                )?,
                &format!("the end of the thread was pushed once per kind to {name}: {kinds}"),
                &format!("the end of the thread was pushed to {name} as {kinds}"),
            );
        }
        let all = self
            .push
            .call(&[&format!("{}/__admin/deliveries", self.push.url)])?
            .1;
        same(
            sheet,
            "no push of this run failed a check of the mock",
            &jqr("[.[] | select(.ok | not)] | length", &all)?,
            "0",
        );
        Ok(())
    }

    fn the_log(&self, sheet: &mut Sheet, a: &Device, b: &Device, stamp: &str) -> Result<()> {
        let log = if have_compose(&self.docker)? {
            log_of_service(&self.docker, "orchestrator")?.ok()
        } else {
            None
        };
        let Some(log) = log else {
            if self.docker_required {
                sheet.bad("the log of the orchestrator cannot be read, and CI or REQUIRE_DOCKER=1 says it must be: the warning and the search for secrets were not made");
            } else {
                sheet.say("skip the log of the orchestrator (the warning, and the search for an endpoint or a key): docker compose is not available here (CI=1 or REQUIRE_DOCKER=1 makes this a failure)");
            }
            return Ok(());
        };
        sheet.check(
            log.contains("push.webPush.testOnly is set"),
            "the orchestrator logged the warning that the test-only allowance is set",
            "the orchestrator's log has no warning that push.webPush.testOnly is set",
        );
        let mut leaked = false;
        let endpoints = [a, b].map(|d| format!("/push/{}", d.name));
        for word in [stamp, &a.p256dh, &a.auth, &b.p256dh, &b.auth]
            .into_iter()
            .chain(endpoints.iter().map(String::as_str))
        {
            if log.contains(word) {
                leaked = true;
                eprintln!("     the orchestrator's log holds '{word}'");
            }
        }
        sheet.check(
            !leaked,
            "the orchestrator's log holds no endpoint, key, message word or payload of this run",
            "the orchestrator's log holds an endpoint, a key or a word of this run",
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::answering;
    use super::*;

    /// A stack and a push service that record nothing.
    fn stack() -> Result<String> {
        answering(|_, path| {
            let body = if path == "/token" {
                r#"{"access_token":"t"}"#
            } else if path.ends_with("listAgents") {
                r#"[{"id":"mock-coder"}]"#
            } else if path.ends_with("getConfig") {
                r#"{"notifications":{"vapidPublicKey":"k"}}"#
            } else if path.contains("/__admin/") || path.ends_with("runAgent") {
                "[]"
            } else {
                r#"{"id":"d-1"}"#
            };
            (200, body.into())
        })
    }

    fn scenario(base: &str, push: &str, docker: &str, sheet: &mut Sheet) -> Result<i32> {
        let env = Env::of(&[
            ("BASE_URL", base),
            ("OIDC_URL", base),
            ("MOCK_PUSH_URL", push),
            ("CI", "true"),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "1"),
        ]);
        let docker = Docker::of(vec![docker.into()]);
        run_with(&env, sheet, docker, |_| Ok(Box::new(())), Duration::ZERO)
    }

    #[test]
    fn a_push_that_never_comes_exits_non_zero() -> Result<()> {
        let base = stack()?;
        let mut sheet = Sheet::new();
        assert_eq!(scenario(&base, &base, "false", &mut sheet)?, 1);
        let said = |line: &str| sheet.lines.iter().any(|l| l.contains(line));
        assert!(said("FAIL the guard let https://localhost/push/x through"));
        assert!(said(
            "FAIL device B got one push for the thread: expected '1', got '0'"
        ));
        assert!(said("FAIL device A got no push for the thread that ended"));
        assert!(said("FAIL the log of the orchestrator cannot be read"));
        assert!(said("notify e2e FAILED"));
        Ok(())
    }

    #[test]
    fn a_push_service_that_cannot_be_reached_stops_the_scenario() -> Result<()> {
        let base = stack()?;
        // No CA for an https mock, and nothing at the port of an http one.
        for push in ["https://127.0.0.1:1", "http://127.0.0.1:1"] {
            assert_eq!(scenario(&base, push, "false", &mut Sheet::new())?, 2);
        }
        Ok(())
    }
}
