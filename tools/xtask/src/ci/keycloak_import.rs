//! Imports every export of `deploy/keycloak` into a real Keycloak, the way the owner does in the
//! admin console (Clients, Import client; then Realm settings, Partial import), into a realm
//! `import-check` made for the check (never `vymalo`, the production realm's name: an export that
//! names a realm is rewritten to it on the way), and reads back what matters of the web's client
//! (ADR 0054), the desktop app's (ADR 0047), and Android and iOS. The desktop loopback redirect
//! must match on any port (RFC 8252, 7.3); the mobile clients accept only their one claimed HTTPS
//! callback. A client whose description is longer than Keycloak's column (255) is refused with a
//! 500 there, which is how the first version of these files would have failed for the owner.
//!
//! It also proves the dashboard's roles (ADR 0045): what each composite holds, that a person's
//! token carries the permissions of the composite they hold, and that importing into a realm that
//! already has `user` and `admin` gives nobody a new permission.
//!
//!     docker run -d --name kc -p 127.0.0.1:8180:8080 -e KC_BOOTSTRAP_ADMIN_USERNAME=admin \
//!       -e KC_BOOTSTRAP_ADMIN_PASSWORD=admin quay.io/keycloak/keycloak:26.6.1 start-dev
//!     cargo xtask ci keycloak-import-check
//!
//! Environment: `KC_URL` (http://127.0.0.1:8180), `KC_ADMIN` and `KC_PASSWORD` (admin, admin).
//! Needs curl and jq. The realm `import-check` of that Keycloak is deleted and made again: never
//! point it at a Keycloak that matters. Prints one `ok` or `FAIL` line per check; exit 1 if any
//! failed.

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Result, bail};

use crate::util::{Cmd, Exit, TempDir, root};

const REALM: &str = "import-check";
const CLIENT_EXPORTS: [&str; 6] = [
    "client-another-agentic.json",
    "client-another-agentic-cli.json",
    "client-another-agentic-web.json",
    "client-another-agentic-desktop.json",
    "client-another-agentic-android.json",
    "client-another-agentic-ios.json",
];
const READ_BACK: [&str; 4] = [
    "another-agentic-web",
    "another-agentic-desktop",
    "another-agentic-android",
    "another-agentic-ios",
];
/// The checks of each client read back: a description and a `jq` filter run on `.[0]`.
const CLIENT_CHECKS: [(&str, &str); 6] = [
    (
        "public, standard flow only",
        ".publicClient and .standardFlowEnabled and (.directAccessGrantsEnabled | not) and (.implicitFlowEnabled | not)",
    ),
    (
        "PKCE S256 and DPoP-bound tokens",
        r#".attributes["pkce.code.challenge.method"] == "S256" and .attributes["dpop.bound.access.tokens"] == "true""#,
    ),
    (
        "a 5-minute access token",
        r#".attributes["access.token.lifespan"] == "300""#,
    ),
    (
        "offline_access is an optional scope",
        r#".optionalClientScopes | index("offline_access")"#,
    ),
    (
        "the audience another-agentic is in the access token and NOT in the ID token (an ID token carries no key binding)",
        r#".protocolMappers[] | select(.protocolMapper == "oidc-audience-mapper") | .config["access.token.claim"] == "true" and .config["id.token.claim"] == "false""#,
    ),
    (
        "the roles claim agentic_roles from another-agentic's client roles",
        r#".protocolMappers[] | select(.config["claim.name"] == "agentic_roles") | .config["usermodel.clientRoleMapping.clientId"] == "another-agentic""#,
    ),
];
/// The Platform API's permissions that a person may hold (ADR 0045, plat AD-032). The two
/// owner-scoped ones are a workload's, mapped to its certificate, and are no client role.
const PLATFORM_PERMISSIONS: [&str; 10] = [
    "platform:agents.read",
    "platform:agents.write",
    "platform:models.write",
    "platform:toolproviders.write",
    "platform:secrets.pick",
    "platform:environments.write",
    "platform:securityprofiles.write",
    "platform:tooluniverses.write",
    "platform:policies.write",
    "platform:routes.write",
];
/// Each composite role and the permissions it holds, by name. `agent-editor` has no
/// `platform:secrets.pick`: naming a secret key stays with an administrator.
const COMPOSITES: [(&str, &[&str]); 3] = [
    ("platform-viewer", &["platform:agents.read"]),
    (
        "agent-editor",
        &[
            "platform:agents.read",
            "platform:agents.write",
            "platform:models.write",
            "platform:toolproviders.write",
        ],
    ),
    ("admin", &PLATFORM_PERMISSIONS),
];
/// A person of the check: the username, the groups joined, the client roles given directly, and
/// the roles their access token must carry besides the permissions of those composites.
const PEOPLE: [(&str, &[&str], &[&str]); 4] = [
    ("viewer", &[], &["platform-viewer"]),
    ("editor", &[], &["agent-editor"]),
    ("administrator", &["/agentic-admins"], &[]),
    ("tester", &["/agentic-testers"], &[]),
];
const PKCE_CHALLENGE: &str = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
const MOBILE_CALLBACK: &str = "https://agentic.servers.segning.pro/mobile/auth/callback";

/// The arguments of one admin API call: the status goes to stdout, the body to `out`.
fn api_args(token: &str, out: &std::path::Path, rest: &[&str]) -> Vec<String> {
    let mut args: Vec<String> = [
        "-sS",
        "-o",
        &out.to_string_lossy(),
        "-w",
        "%{http_code}",
        "-H",
        &format!("Authorization: Bearer {token}"),
        "-H",
        "Content-Type: application/json",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    args.extend(rest.iter().map(|s| s.to_string()));
    args
}

/// The arguments of an authorization request: the status of Keycloak's answer is on stdout.
fn authorize_args(kc: &str, client: &str, redirect: &str) -> Vec<String> {
    let endpoint = format!("{kc}/realms/{REALM}/protocol/openid-connect/auth");
    let mut args: Vec<String> = [
        "-sS",
        "-o",
        "/dev/null",
        "-w",
        "%{http_code}",
        "-G",
        &endpoint,
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    for (k, v) in [
        ("client_id", client),
        ("response_type", "code"),
        ("scope", "openid"),
        ("state", "s"),
        ("code_challenge", PKCE_CHALLENGE),
        ("code_challenge_method", "S256"),
    ] {
        args.push("-d".into());
        args.push(format!("{k}={v}"));
    }
    args.push("--data-urlencode".into());
    args.push(format!("redirect_uri={redirect}"));
    args
}

struct Check {
    kc: String,
    token: String,
    tmp: TempDir,
    failed: bool,
}

impl Check {
    fn ok(&self, what: &str) {
        println!("ok   {what}");
    }

    fn bad(&mut self, what: &str) {
        println!("FAIL {what}");
        self.failed = true;
    }

    fn out_file(&self) -> PathBuf {
        self.tmp.path().join("out.json")
    }

    /// One admin API call: its status; the body is in [`Check::read_out`].
    fn api(&self, rest: &[&str]) -> Result<String> {
        let (_, status) = Cmd::new("curl")
            .args(api_args(&self.token, &self.out_file(), rest))
            .output_code()?;
        Ok(status)
    }

    fn read_out(&self) -> String {
        fs::read_to_string(self.out_file()).unwrap_or_default()
    }

    /// An export as the owner imports it, with any realm it names replaced by the throwaway one.
    fn export_file(&self, name: &str) -> Result<PathBuf> {
        let source = root().join("deploy/keycloak").join(name);
        let (code, body) = Cmd::new("jq")
            .args(["--arg", "r", REALM])
            .arg(r#"if type == "object" and has("realm") then .realm = $r else . end"#)
            .arg(&source)
            .output_code()?;
        if code != 0 {
            bail!("jq could not read {}", source.display());
        }
        let path = self.tmp.path().join("body.json");
        fs::write(&path, body)?;
        Ok(path)
    }

    fn post_file(&self, url: &str, file: &std::path::Path) -> Result<String> {
        let data = format!("@{}", file.display());
        self.api(&["-X", "POST", url, "--data-binary", &data])
    }

    fn authorize(&self, client: &str, redirect: &str) -> Result<String> {
        let (_, status) = Cmd::new("curl")
            .args(authorize_args(&self.kc, client, redirect))
            .output_code()?;
        Ok(status)
    }

    fn client_read(&self, client: &str) -> Result<String> {
        self.api(&[&format!(
            "{}/admin/realms/{REALM}/clients?clientId={client}",
            self.kc
        )])?;
        Ok(self.read_out())
    }

    fn make_realm(&self) -> Result<()> {
        let kc = &self.kc;
        self.api(&["-X", "DELETE", &format!("{kc}/admin/realms/{REALM}")])?;
        let make = format!(r#"{{"realm":"{REALM}","enabled":true}}"#);
        let status = self.api(&["-X", "POST", &format!("{kc}/admin/realms"), "-d", &make])?;
        if status != "201" {
            println!("could not make the realm: {status} {}", self.read_out());
            return Err(Exit(1).into());
        }
        Ok(())
    }

    /// One admin API read of the throwaway realm, then `jq -c <filter>` on the answer.
    fn read(&self, path: &str, filter: &str) -> Result<String> {
        self.api(&[&format!("{}/admin/realms/{REALM}/{path}", self.kc)])?;
        let body = self.read_out();
        Ok(jq_raw(&self.tmp, &body, &format!("{filter} | tojson")))
    }

    fn create(&self, path: &str, body: &str) -> Result<String> {
        let url = format!("{}/admin/realms/{REALM}/{path}", self.kc);
        self.api(&["-X", "POST", &url, "-d", body])
    }

    /// The internal id of the client `client`.
    fn client_id(&self, client: &str) -> Result<String> {
        let read = self.client_read(client)?;
        Ok(jq_raw(&self.tmp, &read, ".[0].id"))
    }

    fn expect_eq(&mut self, got: &str, want: &str, what: &str) {
        if got == want {
            self.ok(what);
        } else {
            self.bad(&format!("{what}: got {got}, want {want}"));
        }
    }

    /// A realm made by hand before the dashboard has `user` and `admin`: the partial import
    /// skips both, so `admin` stays a plain role and its holders gain nothing.
    fn upgrade_keeps_admin(&mut self) -> Result<()> {
        self.make_realm()?;
        let body = self.export_file("client-another-agentic.json")?;
        let clients = format!("{}/admin/realms/{REALM}/clients", self.kc);
        let status = self.post_file(&clients, &body)?;
        self.expect_eq(&status, "201", "upgrade: the client is there");
        let id = self.client_id("another-agentic")?;
        for role in ["user", "admin"] {
            let body = format!(r#"{{"name":"{role}"}}"#);
            let status = self.create(&format!("clients/{id}/roles"), &body)?;
            self.expect_eq(
                &status,
                "201",
                &format!("upgrade: the role {role} is there"),
            );
        }
        let body = self.export_file("roles-and-groups.json")?;
        let url = format!("{}/admin/realms/{REALM}/partialImport", self.kc);
        self.post_file(&url, &body)?;
        let skipped = jq_raw(&self.tmp, &self.read_out(), ".skipped");
        self.expect_eq(&skipped, "2", "upgrade: the import skips user and admin");
        let held = self.read(
            &format!("clients/{id}/roles/admin/composites"),
            "[.[].name]",
        )?;
        self.expect_eq(
            &held,
            "[]",
            "upgrade: admin gains no permission by the import",
        );
        Ok(())
    }

    /// The composites of a fresh import, and what the web client's access token carries for a
    /// person of each.
    fn composites(&mut self) -> Result<()> {
        let id = self.client_id("another-agentic")?;
        let web = self.client_id("another-agentic-web")?;
        for (role, _) in COMPOSITES {
            let held = self.read(
                &format!("clients/{id}/roles/{role}/composites"),
                "[.[].name] | sort",
            )?;
            let want = json_array(&permissions_of(role));
            self.expect_eq(&held, &want, &format!("{role} holds its permissions"));
        }
        let platform = self.read(
            &format!("clients/{id}/roles?max=100"),
            r#"[.[].name | select(startswith("platform:"))] | sort"#,
        )?;
        let want = json_array(&permissions_of("admin"));
        self.expect_eq(&platform, &want, "no other platform: role exists");

        for (name, groups, direct) in PEOPLE {
            let user = format!(
                r#"{{"username":"{name}","enabled":true,"groups":{}}}"#,
                json_array(groups)
            );
            let status = self.create("users", &user)?;
            self.expect_eq(&status, "201", &format!("{name}: made"));
            let user_id = self.read(&format!("users?username={name}&exact=true"), ".[0].id")?;
            let user_id = user_id.trim_matches('"');
            for role in direct {
                let rep = self.read(&format!("clients/{id}/roles/{role}"), "[.]")?;
                let path = format!("users/{user_id}/role-mappings/clients/{id}");
                let status = self.create(&path, &rep)?;
                self.expect_eq(&status, "204", &format!("{name}: given {role}"));
            }
            let claim = self.read(
                &format!(
                    "clients/{web}/evaluate-scopes/generate-example-access-token\
                     ?userId={user_id}&scope=openid"
                ),
                ".agentic_roles // [] | sort",
            )?;
            let want = expected_roles(groups, direct);
            self.expect_eq(&claim, &want, &format!("{name}: the token's agentic_roles"));
        }
        Ok(())
    }

    fn expect_status(&mut self, status: &str, want: &str, ok: &str, bad: &str) {
        if status == want {
            self.ok(ok);
        } else {
            self.bad(&format!("{bad} {status}"));
        }
    }
}

/// The permissions the composite `role` holds, sorted.
fn permissions_of(role: &str) -> Vec<&'static str> {
    let held = COMPOSITES.iter().find(|(name, _)| *name == role);
    let mut all: Vec<&str> = held.map_or_else(Vec::new, |(_, held)| held.to_vec());
    all.sort_unstable();
    all
}

/// The roles a person's token must carry, sorted and as a compact JSON array.
fn expected_roles(groups: &[&str], direct: &[&str]) -> String {
    let mut held: Vec<&str> = direct.to_vec();
    for group in groups {
        match *group {
            "/agentic-admins" => held.extend(["user", "admin"]),
            _ => held.push("user"),
        }
    }
    let mut all: Vec<&str> = held.iter().flat_map(|r| permissions_of(r)).collect();
    all.extend(&held);
    all.sort_unstable();
    all.dedup();
    json_array(&all)
}

/// Plain names as a compact JSON array, the form `jq -c` prints.
fn json_array(names: &[&str]) -> String {
    let quoted: Vec<String> = names.iter().map(|n| format!("\"{n}\"")).collect();
    format!("[{}]", quoted.join(","))
}

/// `jq -e <filter>` on a JSON text: whether it is truthy.
fn jq_ok(tmp: &TempDir, json: &str, filter: &str) -> bool {
    let path = tmp.path().join("payload.json");
    if fs::write(&path, json).is_err() {
        return false;
    }
    Cmd::new("jq")
        .args(["-e", filter])
        .arg(&path)
        .probe()
        .is_ok_and(|(code, _)| code == 0)
}

/// `jq -r <filter>` on a JSON text.
fn jq_raw(tmp: &TempDir, json: &str, filter: &str) -> String {
    let path = tmp.path().join("payload.json");
    if fs::write(&path, json).is_err() {
        return String::new();
    }
    Cmd::new("jq")
        .args(["-r", filter])
        .arg(&path)
        .probe()
        .map(|(_, out)| out.trim_end().to_string())
        .unwrap_or_default()
}

pub fn run() -> Result<()> {
    let kc = std::env::var("KC_URL").unwrap_or_else(|_| "http://127.0.0.1:8180".into());
    let admin = std::env::var("KC_ADMIN").unwrap_or_else(|_| "admin".into());
    let password = std::env::var("KC_PASSWORD").unwrap_or_else(|_| "admin".into());
    let tmp = TempDir::new("keycloak")?;

    let mut tries = 0;
    loop {
        let (code, _) = Cmd::new("curl")
            .args(["-fsS", "-o", "/dev/null"])
            .arg(format!("{kc}/realms/master"))
            .output_code()?;
        if code == 0 {
            break;
        }
        tries += 1;
        if tries >= 90 {
            println!("Keycloak at {kc} did not answer");
            return Err(Exit(1).into());
        }
        std::thread::sleep(Duration::from_secs(2));
    }

    let token_file = tmp.path().join("token.json");
    let (code, _) = Cmd::new("curl")
        .args(["-fsS", "-o"])
        .arg(&token_file)
        .arg(format!("{kc}/realms/master/protocol/openid-connect/token"))
        .args(["-d", "grant_type=password", "-d", "client_id=admin-cli"])
        .arg("--data-urlencode")
        .arg(format!("username={admin}"))
        .arg("--data-urlencode")
        .arg(format!("password={password}"))
        .output_code()?;
    if code != 0 {
        bail!("Keycloak refused the admin token (curl exit {code})");
    }
    let token = jq_raw(&tmp, &fs::read_to_string(&token_file)?, ".access_token");
    let mut c = Check {
        kc: kc.clone(),
        token,
        tmp,
        failed: false,
    };

    c.upgrade_keeps_admin()?;
    c.make_realm()?;

    for f in CLIENT_EXPORTS {
        let body = c.export_file(f)?;
        let status = c.post_file(&format!("{kc}/admin/realms/{REALM}/clients"), &body)?;
        if status == "201" {
            c.ok(&format!("Import client: {f}"));
        } else {
            let out = c.read_out();
            c.bad(&format!("Import client: {f} answered {status} {out}"));
        }
    }
    let body = c.export_file("roles-and-groups.json")?;
    let status = c.post_file(&format!("{kc}/admin/realms/{REALM}/partialImport"), &body)?;
    let out = c.read_out();
    if status == "200" && jq_raw(&c.tmp, &out, ".skipped") == "0" {
        let added = jq_raw(&c.tmp, &out, ".added");
        c.ok(&format!(
            "Partial import: roles-and-groups.json ({added} added)"
        ));
    } else {
        c.bad(&format!(
            "Partial import: roles-and-groups.json answered {status} {out}"
        ));
    }

    c.composites()?;

    for client in READ_BACK {
        let read = c.client_read(client)?;
        for (what, filter) in CLIENT_CHECKS {
            let passed = jq_ok(&c.tmp, &read, &format!(".[0] | {filter}"));
            if passed {
                c.ok(&format!("{client}: {what}"));
            } else {
                c.bad(&format!("{client}: {what}"));
            }
        }
    }

    let android = c.client_read("another-agentic-android")?;
    let ios = c.client_read("another-agentic-ios")?;
    let desktop = c.client_read("another-agentic-desktop")?;
    let cases = [
        (
            "the desktop redirect is loopback, and its webview origins may call the token endpoint",
            &desktop,
            r#".[0] | .redirectUris == ["http://127.0.0.1/callback"] and (.webOrigins | index("tauri://localhost") and index("http://tauri.localhost"))"#,
        ),
        (
            "Android accepts only the claimed HTTPS callback and its Android webview origin",
            &android,
            r#".[0] | .redirectUris == ["https://agentic.servers.segning.pro/mobile/auth/callback"] and .webOrigins == ["http://tauri.localhost"]"#,
        ),
        (
            "iOS accepts only the claimed HTTPS callback and its iOS webview origin",
            &ios,
            r#".[0] | .redirectUris == ["https://agentic.servers.segning.pro/mobile/auth/callback"] and .webOrigins == ["tauri://localhost"]"#,
        ),
    ];
    for (what, json, filter) in cases {
        if jq_ok(&c.tmp, json, filter) {
            c.ok(what);
        } else {
            c.bad(what);
        }
    }

    // The desktop app listens on a port the system gives it: Keycloak must take any port on
    // 127.0.0.1, and nothing else.
    for port in [43210, 51234] {
        let status = c.authorize(
            "another-agentic-desktop",
            &format!("http://127.0.0.1:{port}/callback"),
        )?;
        c.expect_status(
            &status,
            "200",
            &format!("another-agentic-desktop: a loopback redirect on port {port}"),
            &format!("another-agentic-desktop: port {port} answered"),
        );
    }
    for redirect in [
        "http://localhost:43210/callback",
        "http://127.0.0.1:43210/other",
        "https://evil.example/callback",
    ] {
        let status = c.authorize("another-agentic-desktop", redirect)?;
        c.expect_status(
            &status,
            "400",
            &format!("another-agentic-desktop: refuses {redirect}"),
            &format!("another-agentic-desktop: {redirect} answered"),
        );
    }

    for client in ["another-agentic-android", "another-agentic-ios"] {
        let status = c.authorize(client, MOBILE_CALLBACK)?;
        c.expect_status(
            &status,
            "200",
            &format!("{client}: the claimed callback"),
            &format!("{client}: claimed callback answered"),
        );
        let status = c.authorize(client, "https://agentic.servers.segning.pro/auth/callback")?;
        c.expect_status(
            &status,
            "400",
            &format!("{client}: refuses the browser callback"),
            &format!("{client}: browser callback answered"),
        );
    }

    c.api(&["-X", "DELETE", &format!("{kc}/admin/realms/{REALM}")])?;
    if c.failed {
        println!("an export does not import as written");
        return Err(Exit(1).into());
    }
    println!("the Keycloak exports import");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_admin_call_sends_the_token_and_asks_for_the_status() {
        let args = api_args(
            "T",
            std::path::Path::new("/t/out.json"),
            &["-X", "DELETE", "http://k/x"],
        );
        assert_eq!(
            args,
            [
                "-sS",
                "-o",
                "/t/out.json",
                "-w",
                "%{http_code}",
                "-H",
                "Authorization: Bearer T",
                "-H",
                "Content-Type: application/json",
                "-X",
                "DELETE",
                "http://k/x"
            ]
        );
    }

    #[test]
    fn an_authorization_request_carries_the_pkce_challenge_and_the_encoded_redirect() {
        let args = authorize_args("http://k", "c1", "http://127.0.0.1:1/callback").join(" ");
        assert!(args.contains("http://k/realms/import-check/protocol/openid-connect/auth"));
        assert!(args.contains("-d client_id=c1"));
        assert!(args.contains("-d code_challenge=E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"));
        assert!(args.ends_with("--data-urlencode redirect_uri=http://127.0.0.1:1/callback"));
    }

    #[test]
    fn every_export_the_check_imports_is_a_file_of_the_directory() {
        let dir = root().join("deploy/keycloak");
        for f in CLIENT_EXPORTS
            .iter()
            .chain(["roles-and-groups.json"].iter())
        {
            assert!(dir.join(f).is_file(), "{f}");
        }
    }

    #[test]
    fn the_export_bundles_the_permissions_as_the_check_expects() {
        if crate::util::which("jq").is_none() {
            return;
        }
        let tmp = TempDir::new("jq-test").unwrap();
        let export = fs::read_to_string(root().join("deploy/keycloak/roles-and-groups.json"));
        let export = export.unwrap();
        for (role, _) in COMPOSITES {
            let filter = format!(
                r#".roles.client["another-agentic"][] | select(.name == "{role}")
                   | .composite and (.composites.client["another-agentic"] | sort) == {}"#,
                json_array(&permissions_of(role))
            );
            assert!(jq_ok(&tmp, &export, &filter), "{role}");
        }
    }

    #[test]
    fn an_administrator_carries_every_permission_and_a_tester_none() {
        let admin = expected_roles(&["/agentic-admins"], &[]);
        for permission in PLATFORM_PERMISSIONS {
            assert!(admin.contains(permission), "{permission}");
        }
        assert_eq!(expected_roles(&["/agentic-testers"], &[]), r#"["user"]"#);
    }

    #[test]
    fn the_client_filters_are_programs_jq_compiles() {
        if crate::util::which("jq").is_none() {
            return;
        }
        let tmp = TempDir::new("jq-test").unwrap();
        let json = r#"[{"publicClient":true,"standardFlowEnabled":true,"directAccessGrantsEnabled":false,"implicitFlowEnabled":false,
          "attributes":{"pkce.code.challenge.method":"S256","dpop.bound.access.tokens":"true","access.token.lifespan":"300"},
          "optionalClientScopes":["offline_access"],
          "protocolMappers":[{"protocolMapper":"oidc-audience-mapper","config":{"access.token.claim":"true","id.token.claim":"false","claim.name":"agentic_roles","usermodel.clientRoleMapping.clientId":"another-agentic"}}]}]"#;
        for (what, filter) in CLIENT_CHECKS {
            assert!(jq_ok(&tmp, json, &format!(".[0] | {filter}")), "{what}");
        }
        let broken = json.replace("\"300\"", "\"60\"");
        assert!(!jq_ok(
            &tmp,
            &broken,
            &format!(".[0] | {}", CLIENT_CHECKS[2].1)
        ));
    }
}
