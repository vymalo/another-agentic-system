//! `cargo xtask chart files-host-ci`: the public files host's Caddyfile, RUN in CI (ADR 0058, A5.2;
//! step 6c). It needs docker, helm, python3 and curl, and no RustFS: the proxy is put in front of a
//! stub upstream that logs what reaches it (deploy/chart/tests/files-host-stub.py).
//!
//! `cargo xtask chart render-check` asserts the text of the Caddyfile, and a text can be wrong in a way no line shows
//! (a `respond` deleted from a block, the goldens regenerated over it). This runs the Caddyfile and
//! asserts what it DOES:
//!   1. renders the chart three ways (the default shape; uploads on, `maxBytes` cut to 1024, with two
//!      CORS origins; a bucket with a dot and a prefix, with one CORS origin) and takes from each
//!      render the proxy's Caddyfile and the image the Deployment names;
//!   2. runs `caddy validate` on each Caddyfile in that image, and shows that it fails on a Caddyfile
//!      that is wrong;
//!   3. starts the stub, and one proxy per shape in that image as the chart runs it. The only line of
//!      the Caddyfile that is changed is the upstream's address, which is the stub's instead of the
//!      RustFS Service's (the job checks there is one);
//!   4. sends each proxy a matrix of requests and asserts, for each, the status it gets, whether the
//!      request REACHED the stub, and the security headers on every answer that Caddy gives: an
//!      OPTIONS never reaches the upstream; a query with a subresource, no signature or a member the
//!      presigner does not write is a 403; a path with a % in it, or off the key prefix, is a 404;
//!      DELETE, POST, PATCH and (uploads off) PUT are a 405; a declared length over the limit is a
//!      413 before anything reaches the upstream, and a chunked body over it is cut at the limit; a
//!      GET or HEAD with a body is cut at one byte; what Traefik adds about the caller is not passed
//!      on; CORS answers a listed origin only;
//!   5. stops the stub, and shows that the 502 Caddy gives has the headers too;
//!   6. reads the proxies' logs: no signature, no credential name, no query string.
//!
//! Containers and the stub are removed at the end. No volume or image is removed.
//! `FILES_CI_PORT` (18180, +1, +2: the proxies) and `FILES_CI_STUB_PORT` (19190) are loopback ports
//! (the stub listens on all interfaces: the proxy reaches it through the host gateway).
//! `FILES_CI_CHART` is the chart to render (default: this one), to run the matrix against a changed
//! copy. Prints one `ok` or `FAIL` line per check and exits 1 if any failed.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use anyhow::{Context, Result};

use super::{
    Checks, Containers, PUBLIC, chart_dir, hardened, header_values, hv, lines_with, mount, must,
    need, out_of, render, save_logs, stop, uris_with_query, var,
};
use crate::util::{Cmd, Exit, TempDir, root};

const UPSTREAM: &str = "another-agentic-rustfs.another-agentic-system.svc:9000";
const UUID: &str = "11111111-2222-3333-4444-555555555555";
const SECRET_REFERER: &str = "https://agentic.servers.segning.pro/s/SECRETTOKEN-ci";
const AUTH_HEADER: &str =
    "Authorization: AWS4-HMAC-SHA256 Credential=ak/20260101/us-east-1/s3/aws4_request";

/// One request sent: what is wanted, what came back.
struct Case {
    id: String,
    want: u16,
    got: String,
    reach: &'static str,
    headers_bad: bool,
    label: String,
}

/// The stub upstream, killed when the job ends.
struct Stub(Option<Child>);

impl Stub {
    fn kill(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for Stub {
    fn drop(&mut self) {
        self.kill();
    }
}

struct Matrix {
    checks: Checks,
    work: PathBuf,
    n: u32,
    cases: Vec<Case>,
    /// No Caddy headers are expected on the next request.
    nosec: bool,
}

/// The headers of the FINAL response in a header dump: with `Expect: 100-continue` curl dumps the
/// interim `100 Continue` block first, and Caddy writes its deferred headers on that one too
/// (sometimes), which is harmless and not the answer.
fn final_headers(dump: &str) -> String {
    dump.replace('\r', "")
        .rsplit("\n\n")
        .find(|block| !block.trim_matches('\n').is_empty())
        .unwrap_or_default()
        .trim_matches('\n')
        .to_string()
}

fn count(head: &str, name: &str) -> usize {
    header_values(&final_headers(head), name).len()
}

fn value(head: &str, name: &str) -> String {
    hv(&final_headers(head), name)
}

/// The three security headers once each, and no `Server` and no `Via`.
fn security_headers(head: &str) -> bool {
    let once = |name: &str, want: &str| count(head, name) == 1 && value(head, name) == want;
    once("x-content-type-options", "nosniff")
        && once("content-security-policy", "default-src 'none'; sandbox")
        && once("referrer-policy", "no-referrer")
        && count(head, "server") == 0
        && count(head, "via") == 0
}

/// No `Access-Control-*` header in the final response.
fn no_acao(head: &str) -> bool {
    !final_headers(head)
        .lines()
        .any(|l| l.to_ascii_lowercase().starts_with("access-control-"))
}

/// What the stub logged of one request: its lines carry `"x-case":"<id>"`.
fn stub_lines<'a>(log: &'a str, id: &str) -> Vec<&'a str> {
    lines_with(log, &[&format!(r#""x-case":"{id}""#)])
}

fn stub_record<'a>(log: &'a str, id: &str, phase: &str) -> &'a str {
    let phase = format!(r#""phase":"{phase}""#);
    stub_lines(log, id)
        .into_iter()
        .find(|l| l.contains(&phase))
        .unwrap_or("")
}

/// The values after `prefix` in a record, up to a character `end` refuses.
fn after<'a>(record: &'a str, prefix: &str, end: impl Fn(char) -> bool) -> String {
    let values: Vec<&'a str> = record
        .match_indices(prefix)
        .map(|(at, _)| {
            let rest = &record[at + prefix.len()..];
            &rest[..rest.find(&end).unwrap_or(rest.len())]
        })
        .collect();
    values.join("\n")
}

fn percent_first(value: &str) -> String {
    format!("%{:02x}{}", value.as_bytes()[0], &value[1..])
}

impl Matrix {
    fn read(&self, name: &str) -> String {
        String::from_utf8_lossy(&fs::read(self.work.join(name)).unwrap_or_default()).into_owned()
    }

    fn head(&self, rn: u32) -> String {
        self.read(&format!("h.{rn}"))
    }

    fn body(&self, rn: u32) -> String {
        self.read(&format!("b.{rn}"))
            .trim_end_matches('\n')
            .to_string()
    }

    /// One request to the proxy of the shape being run. The status and the headers are judged at
    /// once; whether it reached the stub, once the stub has had time to log it ([`Matrix::report`]).
    /// Returns its number and its id.
    fn req(
        &mut self,
        shape: &str,
        label: &str,
        want: u16,
        reach: &'static str,
        args: &[&str],
    ) -> Result<(u32, String)> {
        self.n += 1;
        let (rn, rid) = (self.n, format!("{shape}-{}", self.n));
        let mut curl = Cmd::new("curl")
            .args(["-sS", "-o"])
            .arg(self.work.join(format!("b.{rn}")))
            .arg("-D")
            .arg(self.work.join(format!("h.{rn}")))
            .args(["--max-time", "20", "--path-as-is", "-H"])
            .arg(format!("Host: {PUBLIC}"))
            .arg("-H")
            .arg(format!("X-Case: {rid}"))
            .args(["-w", "%{http_code}"])
            .args(args);
        if !args.iter().any(|a| a.contains("Expect: 100-continue")) {
            curl = curl.args(["-H", "Expect:"]);
        }
        let (_, got, err) = curl.capture()?;
        fs::write(self.work.join(format!("e.{rn}")), err)?;
        let headers_bad = !self.nosec && !security_headers(&self.head(rn));
        self.cases.push(Case {
            id: rid.clone(),
            want,
            got,
            reach,
            headers_bad,
            label: label.to_string(),
        });
        Ok((rn, rid))
    }

    /// The verdict on each request so far, after the stub has had time to log.
    fn report(&mut self, shape: &str) {
        std::thread::sleep(Duration::from_millis(500));
        let log = self.read("stub.log");
        for c in std::mem::take(&mut self.cases) {
            let mut problems = String::new();
            if c.got != c.want.to_string() {
                problems.push_str(&format!(" status {}, wanted {};", c.got, c.want));
            }
            let hits = stub_lines(&log, &c.id).len();
            if c.reach == "yes" && hits == 0 {
                problems.push_str(" it did not reach the upstream;");
            }
            if c.reach == "no" && hits != 0 {
                problems.push_str(" it reached the upstream;");
            }
            if c.headers_bad {
                problems.push_str(
                    " the security headers are not once each, or there is a Server or Via;",
                );
            }
            let reach = if c.reach == "no" {
                "not reaching the upstream"
            } else {
                c.reach
            };
            if problems.is_empty() {
                self.checks
                    .ok(&format!("{shape}: {} ({}, {reach})", c.label, c.got));
            } else {
                self.checks.bad(&format!("{shape}: {}", c.label), &problems);
            }
        }
    }

    fn is(&mut self, what: &str, got: &str, want: &str) {
        self.checks.is(what, got, want);
    }
}

/// One proxy and what the matrix expects of it.
struct Shape {
    name: &'static str,
    port: u16,
    /// The bucket (and prefix) path.
    path: &'static str,
    uploads: bool,
    origins: &'static [&'static str],
}

fn run_shape(m: &mut Matrix, s: &Shape) -> Result<()> {
    let shape = s.name;
    let base = format!("http://127.0.0.1:{}", s.port);
    let kp = s.path;
    let sha = "a".repeat(64);
    let sig = "b".repeat(64);
    // A signature in the format of SigV4 and the members the presigner writes: the proxy does not
    // check the signature, RustFS does.
    let signed = format!(
        "X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Credential=ak%2F20260101%2Fus-east-1%2Fs3%2Faws4_request&X-Amz-Date=20260101T000000Z&X-Amz-Expires=300&X-Amz-SignedHeaders=host&X-Amz-Signature={sig}"
    );
    let key = format!("{kp}/threads/{UUID}/{sha}");
    let o1 = s
        .origins
        .first()
        .copied()
        .unwrap_or("https://agentic.servers.segning.pro");
    let evil = "https://evil.example";
    let allow = if s.uploads {
        "GET, HEAD, OPTIONS, PUT"
    } else {
        "GET, HEAD, OPTIONS"
    };
    let origins = if s.origins.is_empty() {
        "none".to_string()
    } else {
        s.origins.join(" ")
    };
    println!(
        "---- {shape}: bucket path {kp}, uploads {}, CORS origins: {origins}; the proxy on {base}",
        if s.uploads { "on" } else { "off" }
    );

    let url = format!("{base}{key}?{signed}");
    let bare = format!("{base}{key}");
    let origin = |o: &str| format!("Origin: {o}");
    let (from_o1, from_evil, from_evil_prefix) = (
        origin(o1),
        origin(evil),
        origin(&format!("{o1}.evil.example")),
    );
    let from_x = origin(&format!("x{o1}"));
    let ask_get = "Access-Control-Request-Method: GET";
    let m_work = m.work.clone();
    let at = |n: &str| format!("@{}", m_work.join(n).display());
    let (body500, body1024, body1025, body2048, body4096, bodyget) = (
        at("body500"),
        at("body1024"),
        at("body1025"),
        at("body2048"),
        at("body4096"),
        at("bodyget"),
    );
    let chunked = "Transfer-Encoding: chunked";

    // The controls: a signed read reaches the upstream, as it was sent, and what Traefik adds about
    // the caller does not.
    let referer = format!("Referer: {SECRET_REFERER}");
    let (rn_get, id_get) = m.req(
        shape,
        "GET a signed key, with the headers a hop in front adds",
        200,
        "yes",
        &[
            &url,
            "-H",
            AUTH_HEADER,
            "-H",
            "X-Forwarded-Host: evil.example",
            "-H",
            "X-Forwarded-Proto: http",
            "-H",
            "X-Forwarded-Port: 81",
            "-H",
            "X-Forwarded-Server: evil",
            "-H",
            "Forwarded: for=9.9.9.9;host=evil.example",
            "-H",
            "X-Real-Ip: 9.9.9.9",
            "-H",
            "Cookie: session=1",
            "-H",
            "Via: 1.1 evil",
            "-H",
            "X-Forwarded-For: 203.0.113.7",
            "-H",
            &referer,
        ],
    )?;
    let (_, id_plain) = m.req(
        shape,
        "GET a signed key, with no Accept-Encoding",
        200,
        "yes",
        &[&url],
    )?;
    m.req(shape, "HEAD a signed key", 200, "yes", &["-I", &url])?;
    let (rn_o1, _) = m.req(
        shape,
        "GET a signed key from a listed origin",
        200,
        "yes",
        &[&url, "-H", &from_o1],
    )?;
    let (rn_evil200, _) = m.req(
        shape,
        "GET a signed key from another origin",
        200,
        "yes",
        &[&url, "-H", &from_evil],
    )?;
    m.req(
        shape,
        "GET a signed key with a % in the query only (X-Amz-Credential has %2F)",
        200,
        "yes",
        &[&url],
    )?;

    // OPTIONS, in every shape: never the upstream's.
    let (rn_pre, _) = m.req(
        shape,
        "OPTIONS, a preflight of a listed origin asking GET",
        204,
        "no",
        &[
            "-X",
            "OPTIONS",
            &url,
            "-H",
            &from_o1,
            "-H",
            ask_get,
            "-H",
            "Access-Control-Request-Headers: dpop",
        ],
    )?;
    let (rn_pre_put, _) = m.req(
        shape,
        "OPTIONS, a preflight of a listed origin asking PUT",
        204,
        "no",
        &[
            "-X",
            "OPTIONS",
            &url,
            "-H",
            &from_o1,
            "-H",
            "Access-Control-Request-Method: PUT",
        ],
    )?;
    let (rn_pre_evil, _) = m.req(
        shape,
        "OPTIONS, a preflight from another origin",
        204,
        "no",
        &["-X", "OPTIONS", &url, "-H", &from_evil, "-H", ask_get],
    )?;
    m.req(
        shape,
        "OPTIONS, no Origin",
        204,
        "no",
        &["-X", "OPTIONS", &url],
    )?;
    let (rn_nonpre, _) = m.req(
        shape,
        "OPTIONS, a listed Origin and no Access-Control-Request-Method",
        204,
        "no",
        &["-X", "OPTIONS", &url, "-H", &from_o1],
    )?;
    let uploads_url = format!("{url}&uploads=");
    let root_url = format!("{base}/");
    let bucket_url = format!("{base}{kp}/");
    let encoded_url = format!("{base}{kp}%2Fthreads/{UUID}/{sha}?{signed}");
    m.req(
        shape,
        "OPTIONS, unsigned",
        204,
        "no",
        &["-X", "OPTIONS", &bare],
    )?;
    m.req(
        shape,
        "OPTIONS, unsigned, from a listed origin with a requested method",
        204,
        "no",
        &["-X", "OPTIONS", &bare, "-H", &from_o1, "-H", ask_get],
    )?;
    m.req(
        shape,
        "OPTIONS, with a subresource in the query (?uploads)",
        204,
        "no",
        &["-X", "OPTIONS", &uploads_url],
    )?;
    m.req(
        shape,
        "OPTIONS, with a body",
        204,
        "no",
        &["-X", "OPTIONS", &url, "-d", "a body"],
    )?;
    m.req(
        shape,
        "OPTIONS, off the key prefix: /",
        404,
        "no",
        &["-X", "OPTIONS", &root_url],
    )?;
    m.req(
        shape,
        "OPTIONS, off the key prefix: the bucket",
        404,
        "no",
        &["-X", "OPTIONS", &bucket_url, "-H", &from_o1, "-H", ask_get],
    )?;
    m.req(
        shape,
        "OPTIONS, a key with a %2F in its path",
        404,
        "no",
        &["-X", "OPTIONS", &encoded_url, "-H", &from_o1, "-H", ask_get],
    )?;
    m.nosec = true;
    m.req(
        shape,
        "OPTIONS * (answered by Go's HTTP server, before Caddy sees it)",
        200,
        "no",
        &["-X", "OPTIONS", "--request-target", "*", &base],
    )?;
    m.nosec = false;

    // No signature, or one that is not the presigner's: the proxy's own 403, and nothing reaches the
    // upstream.
    m.req(shape, "unsigned", 403, "no", &[&bare])?;
    m.req(shape, "an empty query", 403, "no", &[&format!("{bare}?")])?;
    for (label, signature) in [
        ("a signature of 63 digits", sig[..63].to_string()),
        ("a signature of 65 digits", format!("{sig}b")),
        ("a signature that is not hex", "z".repeat(64)),
        ("a signature in capitals", "B".repeat(64)),
    ] {
        m.req(
            shape,
            label,
            403,
            "no",
            &[&format!("{bare}?X-Amz-Signature={signature}")],
        )?;
    }
    for sub in [
        "uploads=",
        "uploads",
        "tagging=",
        "acl=",
        "versionId=1",
        "partNumber=1&uploadId=abc",
        "response-content-encoding=gzip",
        "response-expires=Mon",
        "list-type=2",
        "x-amz-request-payer=requester",
        "X-Amz-Unknown=1",
        "delete=",
        "torrent=",
    ] {
        m.req(
            shape,
            &format!("a valid-format signature and the member {sub}"),
            403,
            "no",
            &[&format!("{url}&{sub}")],
        )?;
    }
    m.req(
        shape,
        "a subresource before the signed members",
        403,
        "no",
        &[&format!("{bare}?uploads=&{signed}")],
    )?;
    let header_signed = format!("{AUTH_HEADER}, SignedHeaders=host, Signature=abc");
    m.req(
        shape,
        "an Authorization header and no query (a request signed in a header)",
        403,
        "no",
        &[&bare, "-H", &header_signed],
    )?;
    m.req(
        shape,
        "a signature and a member of the query that only looks like one of ours",
        403,
        "no",
        &[&format!(
            "{bare}?X-Amz-Algorithm=AWS4-HMAC-SHA256&Evil=1&X-Amz-Signature={sig}"
        )],
    )?;

    // Paths: a key as the store writes it, and nothing else; not a path with a % in it.
    let upper_sha = "A".repeat(64);
    let paths = [
        "/".to_string(),
        kp.to_string(),
        format!("{kp}/"),
        format!("{kp}/?list-type=2"),
        format!("{kp}/threads/"),
        format!("{kp}/threads/{UUID}/"),
        format!("/elsewhere/threads/{UUID}/{sha}"),
        format!("{kp}/other/threads/{UUID}/{sha}"),
        format!("{kp}//threads/{UUID}/{sha}"),
        format!("/{kp}/threads/{UUID}/{sha}"),
        format!("{kp}/./threads/{UUID}/{sha}"),
        format!("{kp}/x/../threads/{UUID}/{sha}"),
        format!("{key}/"),
        format!("{key}/x"),
        format!("{key};x=1"),
        format!("{kp}/threads/{UUID}/{upper_sha}"),
        format!("{kp}/threads/{UUID}/{}", &sha[..63]),
        format!("{kp}/threads/{UUID}/{sha}a"),
        format!("{kp}/threads/{}z/{sha}", &UUID[..UUID.len() - 1]),
        format!("{kp}/threads/{UUID}"),
        "/rustfs/admin/v3/info".to_string(),
        "/minio/admin/v3/info".to_string(),
        "/rustfs/console/".to_string(),
        "/health/live".to_string(),
        "/health/ready".to_string(),
        "/metrics".to_string(),
        "/.env".to_string(),
    ];
    for p in &paths {
        m.req(
            shape,
            &format!("off the key prefix or not a key: {p}"),
            404,
            "no",
            &[&format!("{base}{p}?{signed}")],
        )?;
    }
    m.req(
        shape,
        "a signed listing of the bucket",
        404,
        "no",
        &[&format!("{base}{kp}/?list-type=2&{signed}")],
    )?;
    let first_enc = percent_first(&sha);
    let encoded = [
        format!("{kp}%2Fthreads/{UUID}/{sha}"),
        format!("{kp}/threads/{UUID}%2F{sha}"),
        format!("{kp}/threads/{UUID}/{first_enc}"),
        format!("{kp}/threads/{}/{sha}", UUID.replace('-', "%2d")),
        format!("{kp}/threads/%2e%2e/{kp}/threads/{UUID}/{sha}"),
        format!("{kp}/threads/{UUID}/%2E%2E/{sha}"),
        format!("{kp}/threads/{UUID}/{sha}/%2e%2e"),
        format!("{key}%2F"),
        format!("{key}%25"),
        format!("{kp}/threads/{UUID}/{}%00", &sha[..63]),
        format!("{kp}/threads/{UUID}/{}%61", &sha[..63]),
        format!("{kp}/threads/{UUID}/%25{sha}"),
    ];
    for p in &encoded {
        m.req(
            shape,
            &format!("a path with a % in it: {p}"),
            404,
            "no",
            &[&format!("{base}{p}?{signed}")],
        )?;
    }

    // Methods.
    let mut rn_del = 0;
    for method in ["DELETE", "POST", "PATCH", "TRACE", "PROPFIND", "FOO"] {
        rn_del = m
            .req(
                shape,
                &format!("{method}, with a signed query"),
                405,
                "no",
                &["-X", method, &url],
            )?
            .0;
    }
    m.req(
        shape,
        "DELETE, unsigned",
        405,
        "no",
        &["-X", "DELETE", &bare],
    )?;
    m.req(
        shape,
        "POST with a body of 2048 bytes (a multipart upload)",
        405,
        "no",
        &["-X", "POST", "--data-binary", &body2048, &uploads_url],
    )?;
    m.req(
        shape,
        "DELETE off the key prefix",
        404,
        "no",
        &["-X", "DELETE", &root_url],
    )?;
    if !s.uploads {
        m.req(
            shape,
            "PUT, signed, with uploads off",
            405,
            "no",
            &["-X", "PUT", "--data-binary", &body500, &url],
        )?;
        m.req(
            shape,
            "PUT, chunked and big, with uploads off",
            405,
            "no",
            &["-X", "PUT", "-H", chunked, "--data-binary", &body2048, &url],
        )?;
    }

    // Bodies. A GET or HEAD has none worth the name: one byte may reach the upstream, then 413.
    let (_, id_getbody) = m.req(
        shape,
        "GET with a body",
        413,
        "any",
        &["-X", "GET", "--data-binary", &bodyget, &url],
    )?;
    let (_, id_getchunk) = m.req(
        shape,
        "GET with a chunked body",
        413,
        "any",
        &["-X", "GET", "-H", chunked, "--data-binary", &body2048, &url],
    )?;
    let mut id_headbody = String::new();
    if shape == "default" {
        // curl, told only -X HEAD, waits for a body the answer to a HEAD does not have: two seconds
        // are enough to read the status and the headers.
        id_headbody = m
            .req(
                shape,
                "HEAD with a body",
                413,
                "any",
                &[
                    "-X",
                    "HEAD",
                    "--max-time",
                    "2",
                    "--data-binary",
                    &bodyget,
                    &url,
                ],
            )?
            .1;
    }
    m.req(
        shape,
        "GET with a body, unsigned (the signature is judged first)",
        403,
        "no",
        &["-X", "GET", "--data-binary", &bodyget, &bare],
    )?;
    let mut put = None;
    if s.uploads {
        let checksum = format!("x-amz-checksum-sha256: {sig}");
        let expect = "Expect: 100-continue";
        let (_, id_put_ok) = m.req(
            shape,
            "PUT of exactly maxBytes (1024), declared",
            200,
            "yes",
            &[
                "-X",
                "PUT",
                "--data-binary",
                &body1024,
                &url,
                "-H",
                "content-type: text/plain",
                "-H",
                &checksum,
            ],
        )?;
        let (rn_put1025, _) = m.req(
            shape,
            "PUT of 1025 bytes, declared (maxBytes is 1024)",
            413,
            "no",
            &["-X", "PUT", "--data-binary", &body1025, &url],
        )?;
        m.req(
            shape,
            "PUT of 4096 bytes, declared",
            413,
            "no",
            &["-X", "PUT", "--data-binary", &body4096, &url],
        )?;
        let (rn_put100, _) = m.req(
            shape,
            "PUT of 2048 bytes, declared, with Expect: 100-continue (the 413 comes first, no 100 is sent)",
            413,
            "no",
            &["-X", "PUT", "--data-binary", &body2048, &url, "-H", expect],
        )?;
        let (_, id_put_chunk) = m.req(
            shape,
            "PUT of 2048 bytes, chunked (no length to refuse it by)",
            413,
            "yes",
            &["-X", "PUT", "-H", chunked, "--data-binary", &body2048, &url],
        )?;
        let (_, id_put_chunk100) = m.req(
            shape,
            "PUT of 4096 bytes, chunked, with Expect: 100-continue",
            413,
            "yes",
            &[
                "-X",
                "PUT",
                "-H",
                chunked,
                "--data-binary",
                &body4096,
                &url,
                "-H",
                expect,
            ],
        )?;
        let (_, id_put_chunk_ok) = m.req(
            shape,
            "PUT of 500 bytes, chunked, within the limit",
            200,
            "yes",
            &["-X", "PUT", "-H", chunked, "--data-binary", &body500, &url],
        )?;
        m.req(
            shape,
            "PUT of 1024 bytes, chunked, exactly the limit",
            200,
            "yes",
            &["-X", "PUT", "-H", chunked, "--data-binary", &body1024, &url],
        )?;
        m.req(
            shape,
            "PUT of 2048 bytes, unsigned",
            403,
            "no",
            &["-X", "PUT", "--data-binary", &body2048, &bare],
        )?;
        m.req(
            shape,
            "PUT of 2048 bytes, with a subresource",
            403,
            "no",
            &["-X", "PUT", "--data-binary", &body2048, &uploads_url],
        )?;
        m.req(
            shape,
            "PUT of 2048 bytes to a path that is not a key",
            404,
            "no",
            &[
                "-X",
                "PUT",
                "--data-binary",
                &body2048,
                &format!("{base}{kp}/threads/{UUID}/x?{signed}"),
            ],
        )?;
        m.req(
            shape,
            "PUT of 2048 bytes to a path with a % in it",
            404,
            "no",
            &[
                "-X",
                "PUT",
                "--data-binary",
                &body2048,
                &format!("{base}{kp}/threads/{UUID}/{first_enc}?{signed}"),
            ],
        )?;
        let (rn_put_evil, _) = m.req(
            shape,
            "PUT from another origin, over the limit",
            413,
            "no",
            &[
                "-X",
                "PUT",
                "--data-binary",
                &body2048,
                &url,
                "-H",
                &from_evil,
            ],
        )?;
        put = Some(Put {
            id_put_ok,
            rn_put1025,
            rn_put100,
            id_put_chunk,
            id_put_chunk100,
            id_put_chunk_ok,
            rn_put_evil,
        });
    }

    // What Go's server answers before Caddy sees the request: it never gets to the upstream, and has
    // no headers of Caddy's.
    m.nosec = true;
    m.req(
        shape,
        "a header name with a space (Go's server answers 400 itself)",
        400,
        "no",
        &["-H", "Bad Header: x", &url],
    )?;
    m.nosec = false;

    // Errors with an origin that is not listed: no CORS header, whatever the status.
    let (rn_e403, _) = m.req(
        shape,
        "403 for an origin that is not listed",
        403,
        "no",
        &[&bare, "-H", &from_evil],
    )?;
    let (rn_e404, _) = m.req(
        shape,
        "404 for an origin that is not listed",
        404,
        "no",
        &[&root_url, "-H", &from_evil],
    )?;
    let (rn_e405, _) = m.req(
        shape,
        "405 for an origin that is not listed",
        405,
        "no",
        &["-X", "DELETE", &url, "-H", &from_evil],
    )?;
    let (rn_e413, _) = m.req(
        shape,
        "GET with a body for an origin that is not listed",
        413,
        "any",
        &[
            "-X",
            "GET",
            "--data-binary",
            &bodyget,
            &url,
            "-H",
            &from_evil,
        ],
    )?;

    m.report(shape);

    // What the upstream was sent and what the client got, by request.
    let log = m.read("stub.log");
    let target = |id: &str| {
        after(stub_record(&log, id, "start"), r#""target":""#, |c| {
            c == '"'
        })
    };
    let header = |id: &str, name: &str| {
        after(
            stub_record(&log, id, "start"),
            &format!(r#""{name}":""#),
            |c| c == '"',
        )
    };
    let has_header = |id: &str, name: &str| {
        if stub_record(&log, id, "start").contains(&format!(r#""{name}":""#)) {
            "present"
        } else {
            "none"
        }
    };
    let bytes = |id: &str| {
        after(stub_record(&log, id, "end"), r#""body_bytes":"#, |c| {
            !c.is_ascii_digit()
        })
    };
    let complete = |id: &str| {
        after(stub_record(&log, id, "end"), r#""complete":"#, |c| {
            !c.is_ascii_lowercase()
        })
    };
    let bytes_le = |id: &str, max: u64| {
        if bytes(id).parse::<u64>().is_ok_and(|n| n <= max) {
            "atmost"
        } else {
            "more"
        }
    };
    let acao_none = |m: &Matrix, rn: u32| if no_acao(&m.head(rn)) { "none" } else { "some" };

    m.is(
        &format!("{shape}: a signed GET is sent to the upstream as it came (the path and the query, untouched)"),
        &target(&id_get),
        &format!("{key}?{signed}"),
    );
    m.is(
        &format!("{shape}: ... with the Host the client signed"),
        &header(&id_get, "host"),
        PUBLIC,
    );
    m.is(
        &format!(
            "{shape}: ... with no Authorization (only a signature in the query authenticates)"
        ),
        has_header(&id_get, "authorization"),
        "none",
    );
    for h in [
        "x-forwarded-host",
        "x-forwarded-proto",
        "x-forwarded-port",
        "x-forwarded-server",
        "forwarded",
        "x-real-ip",
        "cookie",
        "via",
    ] {
        m.is(
            &format!("{shape}: ... with no {h} (what a hop in front says is not passed on)"),
            has_header(&id_get, h),
            "none",
        );
    }
    let forwarded = header(&id_get, "x-forwarded-for");
    m.is(
        &format!("{shape}: ... and X-Forwarded-For kept, the client's address first and Caddy's peer added"),
        forwarded.split(',').next().unwrap_or_default(),
        "203.0.113.7",
    );
    m.is(
        &format!(
            "{shape}: a GET with no Accept-Encoding is sent none (no compression added on the way)"
        ),
        has_header(&id_plain, "accept-encoding"),
        "none",
    );
    let got = m.head(rn_get);
    m.is(
        &format!(
            "{shape}: the upstream's Server and Access-Control-Allow-Origin are not passed on"
        ),
        &format!(
            "{}:{}:{}",
            count(&got, "server"),
            count(&got, "access-control-allow-origin"),
            count(&got, "access-control-allow-credentials")
        ),
        "0:0:0",
    );
    let body = m.body(rn_get);
    m.is(
        &format!("{shape}: ... and its body is"),
        &body,
        "stub-upstream-reached",
    );
    m.is(
        &format!("{shape}: a GET with a body reaches the upstream with one byte of it at most"),
        &bytes(&id_getbody),
        "1",
    );
    m.is(
        &format!("{shape}: ... as does a chunked one"),
        &bytes(&id_getchunk),
        "1",
    );
    m.is(
        &format!("{shape}: ... and none of them ended as declared"),
        &format!("{}{}", complete(&id_getbody), complete(&id_getchunk)),
        "falsefalse",
    );
    if shape == "default" {
        m.is(
            &format!("{shape}: ... and a HEAD's"),
            &format!("{}:{}", bytes(&id_headbody), complete(&id_headbody)),
            "1:false",
        );
    }

    let allowed = |m: &Matrix, rn: u32| value(&m.head(rn), "allow");
    let served = allowed(m, rn_del);
    m.is(
        &format!("{shape}: a refused method says which are served"),
        &served,
        allow,
    );
    let put_in_allow = served
        .lines()
        .filter(|l| l.contains("PUT"))
        .count()
        .to_string();

    if let Some(p) = &put {
        let whole = |id: &str| format!("{}:{}", bytes(id), complete(id));
        m.is(
            &format!("{shape}: a PUT of exactly maxBytes reaches the upstream whole"),
            &whole(&p.id_put_ok),
            "1024:true",
        );
        m.is(
            &format!("{shape}: ... with its signed headers"),
            &header(&p.id_put_ok, "content-type"),
            "text/plain",
        );
        m.is(
            &format!("{shape}: a chunked PUT over the limit reaches the upstream with at most maxBytes, cut"),
            &format!("{}:{}", bytes_le(&p.id_put_chunk, 1024), complete(&p.id_put_chunk)),
            "atmost:false",
        );
        m.is(
            &format!("{shape}: ... also with Expect: 100-continue and a body of 4096"),
            &format!(
                "{}:{}",
                bytes_le(&p.id_put_chunk100, 1024),
                complete(&p.id_put_chunk100)
            ),
            "atmost:false",
        );
        m.is(
            &format!("{shape}: a chunked PUT within the limit reaches the upstream whole"),
            &whole(&p.id_put_chunk_ok),
            "500:true",
        );
        let continues = m
            .head(p.rn_put100)
            .lines()
            .filter(|l| l.starts_with("HTTP/1.1 100"))
            .count();
        m.is(
            &format!("{shape}: a declared PUT over the limit is refused before any 100 Continue"),
            &continues.to_string(),
            "0",
        );
        let words = m.body(p.rn_put1025);
        m.is(
            &format!("{shape}: ... in the proxy's words"),
            &words,
            "request body too large",
        );
        let cors = acao_none(m, p.rn_put_evil);
        m.is(
            &format!("{shape}: ... with no CORS header, whatever the origin"),
            cors,
            "none",
        );
        m.is(
            &format!("{shape}: a PUT is told it is served (Allow has PUT)"),
            &put_in_allow,
            "1",
        );
    } else {
        m.is(
            &format!("{shape}: a PUT is not served (Allow has no PUT)"),
            &put_in_allow,
            "0",
        );
    }

    // CORS.
    let cors = acao_none(m, rn_evil200);
    m.is(
        &format!("{shape}: a GET from an origin that is not listed has no Access-Control header"),
        cors,
        "none",
    );
    let refused: String = [rn_e403, rn_e404, rn_e405, rn_e413]
        .iter()
        .map(|rn| if no_acao(&m.head(*rn)) { 'n' } else { 's' })
        .collect();
    m.is(
        &format!("{shape}: ... nor a 403, 404, 405 or 413 to it"),
        &refused,
        "nnnn",
    );
    if s.origins.is_empty() {
        let got = m.head(rn_o1);
        m.is(
            &format!("{shape}: with no origin listed, a GET from an origin has no Access-Control header and no Vary"),
            &format!("{}:{}", count(&got, "access-control-allow-origin"), count(&got, "vary")),
            "0:0",
        );
        let vary = count(&m.head(rn_pre), "vary");
        let cors = acao_none(m, rn_pre);
        m.is(
            &format!("{shape}: ... nor a preflight"),
            &format!("{cors}:{vary}"),
            "none:0",
        );
    } else {
        let got = m.head(rn_o1);
        m.is(
            &format!("{shape}: a GET from a listed origin is answered as that origin (never *)"),
            &value(&got, "access-control-allow-origin"),
            o1,
        );
        m.is(
            &format!("{shape}: ... exposing Content-Disposition, Content-Length and Content-Range, varying by Origin"),
            &format!("{}:{}", value(&got, "access-control-expose-headers"), value(&got, "vary")),
            "Content-Disposition, Content-Length, Content-Range:Origin",
        );
        let pre = m.head(rn_pre);
        m.is(
            &format!("{shape}: a preflight of a listed origin is answered as that origin"),
            &value(&pre, "access-control-allow-origin"),
            o1,
        );
        m.is(
            &format!("{shape}: ... with GET, HEAD, OPTIONS (never PUT), DPoP and Range, ten minutes, no credentials"),
            &format!(
                "{}:{}:{}:{}",
                value(&pre, "access-control-allow-methods"),
                value(&pre, "access-control-allow-headers"),
                value(&pre, "access-control-max-age"),
                count(&pre, "access-control-allow-credentials")
            ),
            "GET, HEAD, OPTIONS:DPoP, Range:600:0",
        );
        let methods = value(&m.head(rn_pre_put), "access-control-allow-methods");
        m.is(&format!("{shape}: a preflight that asks for PUT is answered with methods that do not have it"), &methods, "GET, HEAD, OPTIONS");
        let nonpre = count(&m.head(rn_nonpre), "access-control-allow-methods");
        m.is(
            &format!("{shape}: an OPTIONS of a listed origin with no requested method is not a preflight: no Access-Control-Allow-Methods"),
            &nonpre.to_string(),
            "0",
        );
        for o in s.origins {
            let from = origin(o);
            let (rn, _) = m.req(
                shape,
                &format!("OPTIONS, a preflight of {o}"),
                204,
                "no",
                &["-X", "OPTIONS", &url, "-H", &from, "-H", ask_get],
            )?;
            let answered = value(&m.head(rn), "access-control-allow-origin");
            m.is(&format!("{shape}: ... is answered as {o}"), &answered, o);
            let (rn, _) = m.req(
                shape,
                &format!("GET from {o}"),
                200,
                "yes",
                &[&url, "-H", &from],
            )?;
            let answered = value(&m.head(rn), "access-control-allow-origin");
            m.is(&format!("{shape}: ... is answered as {o}"), &answered, o);
        }
        for (label, from) in [
            (
                "OPTIONS, a preflight of an origin that only starts like a listed one",
                &from_evil_prefix,
            ),
            (
                "OPTIONS, a preflight of an origin that contains a listed one",
                &from_x,
            ),
        ] {
            let (rn, _) = m.req(
                shape,
                label,
                204,
                "no",
                &["-X", "OPTIONS", &url, "-H", from, "-H", ask_get],
            )?;
            let cors = acao_none(m, rn);
            m.is(
                &format!("{shape}: ... has no Access-Control header"),
                cors,
                "none",
            );
        }
    }
    let cors = acao_none(m, rn_pre_evil);
    m.is(
        &format!(
            "{shape}: a preflight from an origin that is not listed has no Access-Control header"
        ),
        cors,
        "none",
    );
    m.report(shape);
    Ok(())
}

/// The requests of the uploads shape that the checks after the report read.
struct Put {
    id_put_ok: String,
    rn_put1025: u32,
    rn_put100: u32,
    id_put_chunk: String,
    id_put_chunk100: String,
    id_put_chunk_ok: String,
    rn_put_evil: u32,
}

/// The pinned image as the chart runs it, with the Caddyfile at /etc/caddy/Caddyfile: its exit code
/// and its output.
fn docker_caddy(image: &str, caddyfile: &Path, args: &[&str]) -> Result<(i32, String)> {
    let cmd = hardened(Cmd::new("docker").args(["run", "--rm"]))
        .arg("-v")
        .arg(mount(caddyfile))
        .arg(image)
        .args(args);
    let (code, out, err) = cmd.capture()?;
    Ok((code, format!("{out}{err}")))
}

const VALIDATE: [&str; 6] = [
    "caddy",
    "validate",
    "--config",
    "/etc/caddy/Caddyfile",
    "--adapter",
    "caddyfile",
];

/// A check that shows the last lines of the command's output when it fails.
fn validate(checks: &mut Checks, what: &str, passed: bool, output: &str) {
    checks.check(what, passed);
    if !passed {
        let lines: Vec<&str> = output.lines().collect();
        for line in &lines[lines.len().saturating_sub(5)..] {
            eprintln!("{}", line.chars().take(300).collect::<String>());
        }
    }
}

/// The Caddyfile with a directive that does not exist as the first line of the site.
fn broken(caddyfile: &str) -> String {
    caddyfile
        .split_inclusive('\n')
        .map(|l| {
            if l.trim_end_matches('\n') == ":8080 {" {
                ":8080 {\n\tbogus_directive\n".to_string()
            } else {
                l.to_string()
            }
        })
        .collect()
}

/// The Caddyfile with the stub where RustFS would be; `None` unless it names its upstream once.
fn against_stub(caddyfile: &str, stub_port: u16) -> Option<String> {
    let names = |l: &str| {
        l.trim_start()
            .strip_prefix("reverse_proxy ")
            .and_then(|r| r.strip_prefix(UPSTREAM))
            .is_some_and(|r| r.starts_with(' '))
    };
    if caddyfile.lines().filter(|l| names(l)).count() != 1 {
        return None;
    }
    Some(
        caddyfile
            .split_inclusive('\n')
            .map(|l| {
                if names(l) {
                    l.replacen(
                        &format!("{UPSTREAM} "),
                        &format!("stub.test:{stub_port} "),
                        1,
                    )
                } else {
                    l.to_string()
                }
            })
            .collect(),
    )
}

fn status_of(url: &str) -> Result<String> {
    out_of(Cmd::new("curl").args(["-s", "-o", "/dev/null", "-w", "%{http_code}", url]))
}

/// The chart's pod, as a container, with the stub where RustFS would be.
fn start_proxy(
    containers: &mut Containers,
    work: &Path,
    image: &str,
    shape: &str,
    port: u16,
    stub_port: u16,
) -> Result<()> {
    let dir = work.join(shape);
    let caddyfile = fs::read_to_string(dir.join("Caddyfile"))?;
    let Some(run) = against_stub(&caddyfile, stub_port) else {
        return Err(stop(&format!(
            "{shape}: the Caddyfile does not name its upstream once (reverse_proxy {UPSTREAM})"
        )));
    };
    fs::write(dir.join("run.Caddyfile"), run)?;
    let name = format!("files-ci-{shape}");
    Containers::remove(&name);
    containers.0.push(name.clone());
    let cmd = hardened(Cmd::new("docker").args(["run", "-d", "--name", &name]))
        .args(["--add-host", "stub.test:host-gateway", "-p"])
        .arg(format!("127.0.0.1:{port}:8080"))
        .arg("-v")
        .arg(mount(&dir.join("run.Caddyfile")))
        .arg(image)
        .args([
            "caddy",
            "run",
            "--config",
            "/etc/caddy/Caddyfile",
            "--adapter",
            "caddyfile",
        ]);
    must(cmd)?;
    for attempt in 1.. {
        if status_of(&format!("http://127.0.0.1:{port}/"))? == "404" {
            break;
        }
        if attempt >= 60 {
            let _ = Cmd::new("docker").args(["logs", &name]).status();
            return Err(stop(&format!("the proxy {shape} does not answer")));
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    Ok(())
}

fn pinned(image: &str) -> bool {
    let n = "@sha256:".len() + 64;
    image.len() >= n
        && image.is_char_boundary(image.len() - n)
        && image[image.len() - n..].starts_with("@sha256:")
}

pub fn run() -> Result<()> {
    need(&["docker", "helm", "python3", "curl"])?;
    let chart = var("FILES_CI_CHART", &chart_dir().to_string_lossy());
    let chart = fs::canonicalize(&chart).with_context(|| format!("no chart at {chart}"))?;
    let port_base: u16 = var("FILES_CI_PORT", "18180")
        .parse()
        .context("FILES_CI_PORT")?;
    let stub_port: u16 = var("FILES_CI_STUB_PORT", "19190")
        .parse()
        .context("FILES_CI_STUB_PORT")?;
    let tmp = TempDir::new("files-host-ci")?;
    let work = tmp.path().to_path_buf();
    let mut containers = Containers::default();
    let mut checks = Checks::default();

    // 1. The renders.
    println!("rendering the chart");
    let uploads_values = chart
        .join("tests/files-host-uploads.values.yaml")
        .to_string_lossy()
        .into_owned();
    let bucket = "orchestrator.artifacts.s3.bucket=ci-bucket";
    let images = [
        render(
            &chart,
            &work.join("default"),
            &["--set", bucket],
            "no proxy in the render of default",
        )?,
        render(
            &chart,
            &work.join("uploads"),
            &[
                "--set",
                bucket,
                "-f",
                &uploads_values,
                "--set",
                "orchestrator.artifacts.upload.maxBytes=1024",
            ],
            "no proxy in the render of uploads",
        )?,
        render(
            &chart,
            &work.join("prefix"),
            &[
                "--set",
                "orchestrator.artifacts.s3.bucket=my.bucket",
                "--set",
                "orchestrator.artifacts.s3.prefix=/prod//agentic/",
                "--set",
                "rustfs.ingress.corsOrigins={https://a.example}",
            ],
            "no proxy in the render of prefix",
        )?,
    ];
    let image = images[0].clone();
    if images.iter().any(|i| *i != image) {
        return Err(stop("the renders name different images"));
    }
    println!("proxy image: {image}");
    let what = "the proxy runs the edge's image, pinned by tag and digest";
    if pinned(&image) {
        checks.ok(what);
    } else {
        checks.bad(what, &format!("got '{image}'"));
    }

    // 2. caddy validate. The image is pulled first, with retries: a registry that does not answer is
    // not a failure of the Caddyfile.
    let mut pulled = false;
    for attempt in 1..=3 {
        if Cmd::new("docker")
            .args(["pull", "--quiet", &image])
            .capture()?
            .0
            == 0
        {
            pulled = true;
            break;
        }
        eprintln!("docker pull {image} failed (attempt {attempt} of 3)");
        std::thread::sleep(Duration::from_secs(5));
    }
    if !pulled
        && Cmd::new("docker")
            .args(["image", "inspect", &image])
            .capture()?
            .0
            != 0
    {
        return Err(stop(&format!(
            "the image {image} is neither pulled nor local"
        )));
    }
    for s in ["default", "uploads", "prefix"] {
        let (code, output) = docker_caddy(&image, &work.join(s).join("Caddyfile"), &VALIDATE)?;
        validate(
            &mut checks,
            &format!("caddy validate: the Caddyfile of the {s} shape is valid"),
            code == 0,
            &output,
        );
    }
    // Not vacuous: a Caddyfile with a directive that does not exist, as the first line of the site,
    // is refused by the same command.
    let good = fs::read_to_string(work.join("default/Caddyfile"))?;
    let bad = broken(&good);
    if bad == good {
        return Err(stop(
            "the broken Caddyfile is the Caddyfile: the site is not :8080 {",
        ));
    }
    fs::write(work.join("broken.Caddyfile"), bad)?;
    let (code, output) = docker_caddy(&image, &work.join("broken.Caddyfile"), &VALIDATE)?;
    validate(
        &mut checks,
        "caddy validate: ... and it refuses a Caddyfile with an unknown directive (so the check above is not vacuous)",
        code != 0,
        &output,
    );

    // 3. The stub and the proxies.
    let stub_log = work.join("stub.log");
    fs::write(&stub_log, "")?;
    let child = Command::new("python3")
        .arg(root().join("deploy/chart/tests/files-host-stub.py"))
        .arg(stub_port.to_string())
        .arg(&stub_log)
        .stdin(Stdio::null())
        .spawn()
        .context("start the stub")?;
    let mut stub = Stub(Some(child));
    for attempt in 1.. {
        if status_of(&format!("http://127.0.0.1:{stub_port}/"))? == "200" {
            break;
        }
        if attempt >= 40 {
            return Err(stop("the stub does not answer"));
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    for (shape, offset) in [("default", 0), ("uploads", 1), ("prefix", 2)] {
        start_proxy(
            &mut containers,
            &work,
            &image,
            shape,
            port_base + offset,
            stub_port,
        )?;
    }
    fs::write(&stub_log, "")?;

    // 4. The matrix.
    for (name, size) in [
        ("body1024", 1024),
        ("body1025", 1025),
        ("body2048", 2048),
        ("body4096", 4096),
        ("body500", 500),
    ] {
        fs::write(work.join(name), vec![0u8; size])?;
    }
    fs::write(work.join("bodyget"), "a body for a GET")?;
    let mut m = Matrix {
        checks,
        work: work.clone(),
        n: 0,
        cases: Vec::new(),
        nosec: false,
    };
    let shapes = [
        Shape {
            name: "default",
            port: port_base,
            path: "/ci-bucket",
            uploads: false,
            origins: &[],
        },
        Shape {
            name: "uploads",
            port: port_base + 1,
            path: "/ci-bucket",
            uploads: true,
            origins: &["https://agentic.servers.segning.pro", "tauri://localhost"],
        },
        Shape {
            name: "prefix",
            port: port_base + 2,
            path: "/my.bucket/prod/agentic",
            uploads: false,
            origins: &["https://a.example"],
        },
    ];
    for s in &shapes {
        run_shape(&mut m, s)?;
    }
    let sha = "a".repeat(64);
    let sig = "b".repeat(64);
    let signed = format!(
        "X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Credential=ak%2F20260101%2Fus-east-1%2Fs3%2Faws4_request&X-Amz-Date=20260101T000000Z&X-Amz-Expires=300&X-Amz-SignedHeaders=host&X-Amz-Signature={sig}"
    );
    let host = format!("Host: {PUBLIC}");
    for (what, path) in [
        (
            "prefix: the prefix as the store joins it (/prod//agentic/ is prod/agentic) is the route: a key under another prefix is a 404",
            "my.bucket/prod/threads",
        ),
        (
            "prefix: ... and the bucket without its prefix",
            "my.bucket/threads",
        ),
    ] {
        let url = format!(
            "http://127.0.0.1:{}/{path}/{UUID}/{sha}?{signed}",
            port_base + 2
        );
        let got = out_of(Cmd::new("curl").args([
            "-s",
            "-o",
            "/dev/null",
            "-w",
            "%{http_code}",
            "--path-as-is",
            "-H",
            &host,
            &url,
        ]))?;
        m.is(what, &got, "404");
    }

    // 5. The 502. A RustFS that is down: Caddy answers 502 itself, from handle_errors.
    stub.kill();
    for s in &shapes {
        let url = format!(
            "http://127.0.0.1:{}{}/threads/{UUID}/{sha}?{signed}",
            s.port, s.path
        );
        let referer = format!("Referer: {SECRET_REFERER}");
        m.req(
            s.name,
            "a signed GET with the upstream down (Caddy's own 502)",
            502,
            "no",
            &[&url, "-H", &referer],
        )?;
        let (rn, _) = m.req(
            s.name,
            "a signed GET from a listed or unlisted origin with the upstream down has no CORS header",
            502,
            "no",
            &[&url, "-H", "Origin: https://evil.example"],
        )?;
        let cors = if no_acao(&m.head(rn)) { "none" } else { "some" };
        m.is(
            &format!("{}: ... the 502 has no Access-Control header", s.name),
            cors,
            "none",
        );
    }
    // The cases are judged against the stub's log of each shape: the stub is down, and no case can
    // have reached it.
    m.report("prefix");

    let mut leaked = 0;
    for entry in fs::read_dir(&work)? {
        let entry = entry?;
        if entry.file_name().to_string_lossy().starts_with("h.") {
            let head = fs::read(entry.path())?;
            leaked += String::from_utf8_lossy(&head)
                .lines()
                .filter(|l| {
                    let l = l.to_ascii_lowercase();
                    l.contains("evil.example") || l.contains("access-control-allow-credentials")
                })
                .count();
        }
    }
    m.is(
        "no answer of any shape carries the upstream's CORS origin (the stub says https://evil.example) or its credentials flag",
        &leaked.to_string(),
        "0",
    );

    // 6. The logs.
    let mut all = String::new();
    for s in &shapes {
        all.push_str(&save_logs(
            &format!("files-ci-{}", s.name),
            &work.join(format!("log-{}", s.name)),
        )?);
    }
    log_checks(&mut m.checks, &all);

    println!();
    let checks = m.checks;
    if !checks.failed {
        println!("files host CI matrix passed ({} checks)", checks.passed);
        return Ok(());
    }
    let tail = |name: &str, n: usize, width: usize| {
        let text =
            String::from_utf8_lossy(&fs::read(work.join(name)).unwrap_or_default()).into_owned();
        let lines: Vec<&str> = text.lines().collect();
        for line in &lines[lines.len().saturating_sub(n)..] {
            eprintln!("{}", line.chars().take(width).collect::<String>());
        }
    };
    for s in &shapes {
        eprintln!("---- the log of the {} proxy, last lines", s.name);
        tail(&format!("log-{}", s.name), 8, 400);
    }
    eprintln!("---- the stub's log, last lines");
    tail("stub.log", 4, 400);
    println!(
        "files host CI matrix FAILED ({} checks passed)",
        checks.passed
    );
    Err(Exit(1).into())
}

/// The `"resp_headers":{...}` objects of the access lines.
fn response_headers(log: &str) -> Vec<&str> {
    log.match_indices(r#""resp_headers":{"#)
        .filter_map(|(at, _)| log[at..].find('}').map(|end| &log[at..=at + end]))
        .filter(|h| !h.contains('\n'))
        .collect()
}

/// What the proxies' logs must hold, and must not.
fn log_checks(checks: &mut Checks, log: &str) {
    let lines = lines_with(log, &[r#""logger":"http.log.access"#]).len();
    checks.check(
        &format!("logs: the proxies logged requests ({lines} access lines: the checks below are not vacuous)"),
        lines > 100,
    );
    checks.check(
        "logs: ... and errors with their request (the 413s and the 502s)",
        lines_with(log, &[r#""level":"error""#]).len() >= 3,
    );
    let leaks = lines_with(
        log,
        &[
            "X-Amz-Signature",
            "X-Amz-Credential",
            "X-Amz-Algorithm",
            "X-Amz-Expires",
            "X-Amz-SignedHeaders",
            "response-content-",
            "AWS4-HMAC",
            "SECRETTOKEN",
            "Referer",
        ],
    );
    checks.is(
        "logs: no signature, no access key id, no signed member of a query, no Referer, no Authorization in any log line",
        &leaks.len().to_string(),
        "0",
    );
    for leak in &leaks {
        eprintln!("{}", leak.chars().take(300).collect::<String>());
    }
    checks.is(
        "logs: no uri carries a query string",
        &uris_with_query(log).to_string(),
        "0",
    );
    let headers = response_headers(log);
    let named = headers
        .iter()
        .filter(|h| h.contains(r#""Server":"#) || h.contains(r#""Via":"#))
        .count();
    checks.is(
        "logs: no response header named Server or Via in an access line (resp_headers)",
        &named.to_string(),
        "0",
    );
    checks.check(
        "logs: ... and the resp_headers are there to be read (security headers in them)",
        headers
            .iter()
            .filter(|h| h.contains("X-Content-Type-Options"))
            .count()
            > 100,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "HTTP/1.1 100 Continue\r\nAccess-Control-Allow-Origin: x\r\n\r\nHTTP/1.1 200 OK\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'none'; sandbox\r\nReferrer-Policy: no-referrer\r\n\r\n";

    #[test]
    fn only_the_final_response_is_judged() {
        assert!(security_headers(HEAD));
        assert!(no_acao(HEAD));
        for wrong in [
            HEAD.replace("nosniff", "sniff"),
            HEAD.replace("Referrer-Policy: no-referrer\r\n", ""),
            HEAD.replace(
                "Referrer-Policy: no-referrer",
                "Referrer-Policy: no-referrer\r\nServer: a",
            ),
            HEAD.replace(
                "Referrer-Policy: no-referrer",
                "Referrer-Policy: no-referrer\r\nVia: a",
            ),
            HEAD.replace(
                "Referrer-Policy: no-referrer",
                "Referrer-Policy: no-referrer\r\nReferrer-Policy: no-referrer",
            ),
        ] {
            assert!(!security_headers(&wrong), "{wrong}");
        }
    }

    #[test]
    fn a_broken_caddyfile_differs_and_the_stub_replaces_one_upstream() {
        let file = format!(":8080 {{\n\treverse_proxy {UPSTREAM} {{\n\t}}\n}}\n");
        assert_eq!(
            broken(&file),
            file.replace(":8080 {\n", ":8080 {\n\tbogus_directive\n")
        );
        assert_eq!(broken("x {\n}\n"), "x {\n}\n");
        assert_eq!(
            against_stub(&file, 9).unwrap(),
            file.replace(UPSTREAM, "stub.test:9")
        );
        assert_eq!(against_stub("x {\n}\n", 9), None);
        assert_eq!(against_stub(&format!("{file}{file}"), 9), None);
    }

    #[test]
    fn the_logs_that_leak_fail() {
        let access = r#"{"logger":"http.log.access","level":"error","uri":"/a","resp_headers":{"X-Content-Type-Options":["nosniff"]}}
"#;
        let clean = access.repeat(101);
        let mut checks = Checks::default();
        log_checks(&mut checks, &clean);
        assert!(!checks.failed);
        for bad in [
            access.repeat(100),
            clean.replace("\"uri\":\"/a\"", "\"uri\":\"/a?b\""),
            format!("{clean}Referer\n"),
            format!("{clean}{{\"resp_headers\":{{\"Server\":[\"x\"]}}}}\n"),
            clean.replace("\"level\":\"error\"", "\"level\":\"info\""),
            clean.replace("X-Content-Type-Options", "Other"),
        ] {
            let mut checks = Checks::default();
            log_checks(&mut checks, &bad);
            assert!(checks.failed, "{}", &bad[bad.len() - 80..]);
        }
    }

    #[test]
    fn the_image_must_be_pinned_by_a_digest() {
        assert!(pinned(&format!("caddy:1@sha256:{}", "0".repeat(64))));
        assert!(!pinned("caddy:1"));
        assert!(!pinned(&format!("caddy@sha256:{}", "0".repeat(63))));
    }
}
