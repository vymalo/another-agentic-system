//! `cargo xtask chart files-host-proof`: the public files host, proven on a real RustFS (ADR 0058,
//! A5.2; step 6c). By hand: needs docker (with compose), helm, node, curl, openssl and sha256sum; CI
//! does not run it (`cargo xtask chart render-check` holds the guarantees on the render, `chart files-host-ci` runs
//! the Caddyfile against a stub upstream in CI and this proves it on the real server). It begins with
//! `node presign.mjs selftest`: the signer is only as good as its agreement with object_store's
//! vectors.
//!
//! What it does:
//!   1. renders the chart (examples/netcup.values.yaml, tests/rustfs.values.yaml,
//!      tests/files-host.values.yaml) twice, and takes from the render the proxy's Caddyfile and the
//!      image the Deployment names: uploads and CORS on (tests/files-host-uploads.values.yaml,
//!      `maxBytes` cut to 1024), and the default shape (uploads off, no CORS);
//!   2. starts the dev stack's RustFS (`docker compose --profile s3`, the bucket `orch-test` of its
//!      bucket Job) and runs each Caddyfile in the chart's pinned Caddy image, as the chart runs it,
//!      with the chart's Service name pointing at RustFS;
//!   3. signs URLs for the PUBLIC host (`agentic-files.test`, a name that exists nowhere) with
//!      tests/presign.mjs, and sends them with curl to the proxy, with `Host:` set to that name and
//!      the headers Traefik adds: a PUT, a GET with the signed response-* members, a HEAD, a Range, a
//!      preflight, and what must be refused;
//!   4. reads the proxy's own logs: no signature, no credential name, no query string, no Referer.
//!
//! `FILES_PROOF_PORT` (18080) is the loopback port of the proxy. Prints one `ok` or `FAIL` line per
//! check and exits 1 if any failed. RustFS is stopped only when this job started it.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result};

use super::{
    Checks, Containers, PUBLIC, chart_dir, hardened, hv, lines_with, mount, must, need, out_of,
    render, save_logs, stop, uris_with_query, var,
};
use crate::util::{Cmd, Exit, TempDir, root};

const BUCKET: &str = "orch-test";
const ORIGIN: &str = "https://agentic.servers.segning.pro";
const RUSTFS_SERVICE: &str = "another-agentic-rustfs.another-agentic-system.svc";
const TID: &str = "11111111-2222-3333-4444-555555555555";

fn compose() -> Cmd {
    Cmd::new("docker")
        .args(["compose", "-f"])
        .arg(root().join("compose.yaml"))
        .args(["--profile", "s3"])
}

/// What the job started, undone on any path.
struct Started {
    containers: Containers,
    rustfs: bool,
}

impl Drop for Started {
    fn drop(&mut self) {
        for name in std::mem::take(&mut self.containers.0) {
            Containers::remove(&name);
        }
        if self.rustfs {
            let _ = compose().args(["stop", "rustfs"]).capture();
        }
    }
}

/// One proxy container: the pinned image with a Caddyfile, on RustFS's network.
struct Proxy<'a> {
    image: &'a str,
    network: &'a str,
    name: &'a str,
    caddyfile: &'a Path,
    port: u16,
    /// Where the chart's RustFS Service name points.
    address: &'a str,
}

struct Proof {
    checks: Checks,
    work: PathBuf,
    /// The port of the proxy under test.
    port: u16,
}

/// The status of the first line of a header file.
fn first_status(head: &str) -> String {
    head.lines()
        .next()
        .map(|l| l.replace('\r', ""))
        .and_then(|l| l.split(' ').nth(1).map(str::to_string))
        .unwrap_or_default()
}

/// The lines that start with `access-control-`, and also `vary:` when `vary` says so.
fn cors_lines(head: &str, vary: bool) -> usize {
    head.lines()
        .map(str::to_ascii_lowercase)
        .filter(|l| l.starts_with("access-control-") || (vary && l.starts_with("vary:")))
        .count()
}

/// The path of an object key.
fn key_path(sha: &str) -> String {
    format!("/{BUCKET}/threads/{TID}/{sha}")
}

impl Proof {
    fn read(&self, name: &str) -> String {
        String::from_utf8_lossy(&fs::read(self.work.join(name)).unwrap_or_default()).into_owned()
    }

    fn head(&self) -> String {
        self.read("h")
    }

    /// The body file, as `$(cat)` shows it.
    fn body(&self) -> String {
        self.read("b").trim_end_matches('\n').to_string()
    }

    fn is(&mut self, what: &str, got: &str, want: &str) {
        self.checks.is(what, got, want);
    }

    fn header(&self, name: &str) -> String {
        hv(&self.head(), name)
    }

    fn file(&self, name: &str) -> String {
        self.work.join(name).to_string_lossy().into_owned()
    }

    fn sha(&self, body: &str) -> Result<String> {
        fs::write(self.work.join("hash"), body)?;
        let out = out_of(Cmd::new("sha256sum").arg(self.work.join("hash")))?;
        Ok(out.split(' ').next().unwrap_or_default().to_string())
    }

    fn b64(&self, body: &str) -> Result<String> {
        fs::write(self.work.join("hash"), body)?;
        let digest = self.work.join("digest");
        must(
            Cmd::new("openssl")
                .args(["dgst", "-sha256", "-binary", "-out"])
                .arg(&digest)
                .arg(self.work.join("hash")),
        )?;
        out_of(Cmd::new("openssl").args(["base64", "-in"]).arg(digest))
    }

    /// A URL for the public host, signed by tests/presign.mjs.
    fn sign(&self, method: &str, path: &str, options: &[&str]) -> Result<String> {
        out_of(
            Cmd::new("node")
                .arg(chart_dir().join("tests/presign.mjs"))
                .arg(method)
                .arg(format!("https://{PUBLIC}{path}"))
                .arg("300")
                .args(options),
        )
    }

    /// The proxy's address for a URL signed for the public host: the same path and query.
    fn local(&self, url: &str) -> String {
        let rest = url.strip_prefix("https://").unwrap_or(url);
        let path = rest.split_once('/').map_or(rest, |(_, p)| p);
        format!("http://127.0.0.1:{}/{path}", self.port)
    }

    fn plain(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.port)
    }

    /// curl as Traefik would send it: the public name in `Host`, and its forwarding headers. The
    /// output, without the trailing newlines.
    fn public(&self, args: &[&str]) -> Result<String> {
        out_of(
            Cmd::new("curl")
                .args(["-sS", "--max-time", "30", "--path-as-is", "-H"])
                .arg(format!("Host: {PUBLIC}"))
                .args(["-H", "X-Forwarded-Proto: https", "-H"])
                .arg(format!("X-Forwarded-Host: {PUBLIC}"))
                .args(["-H", "X-Forwarded-For: 203.0.113.7"])
                .args(args),
        )
    }

    /// The status of `public`, the body thrown away.
    fn status(&self, args: &[&str]) -> Result<String> {
        let mut all = vec!["-o", "/dev/null", "-w", "%{http_code}"];
        all.extend_from_slice(args);
        self.public(&all)
    }

    /// A request whose headers go into `h` and whose body goes into `b`.
    fn fetch(&self, args: &[&str]) -> Result<()> {
        let (h, b) = (self.file("h"), self.file("b"));
        let mut all = vec!["-D", h.as_str(), "-o", b.as_str()];
        all.extend_from_slice(args);
        self.public(&all)?;
        Ok(())
    }

    /// A presigned PUT of the body at its own hash, with the four headers the orchestrator's slot
    /// signs (content-type, x-amz-checksum-sha256, x-amz-meta-sha256, x-amz-meta-filename): the
    /// status. `extra` is added to the request.
    fn put(&self, body: &str, extra: &[&str]) -> Result<String> {
        let (sha, b64) = (self.sha(body)?, self.b64(body)?);
        let url = self.sign(
            "PUT",
            &key_path(&sha),
            &[
                "--header",
                "content-type=text/plain",
                "--header",
                &format!("x-amz-checksum-sha256={b64}"),
                "--header",
                &format!("x-amz-meta-sha256={sha}"),
                "--header",
                "x-amz-meta-filename=report.txt",
            ],
        )?;
        let checksum = format!("x-amz-checksum-sha256: {b64}");
        let meta = format!("x-amz-meta-sha256: {sha}");
        let local = self.local(&url);
        let mut args = vec![
            "-X",
            "PUT",
            "-H",
            "content-type: text/plain",
            "-H",
            &checksum,
            "-H",
            &meta,
            "-H",
            "x-amz-meta-filename: report.txt",
            "--data-binary",
            body,
        ];
        args.extend_from_slice(extra);
        args.push(&local);
        self.status(&args)
    }

    fn start_proxy(&self, started: &mut Started, proxy: Proxy) -> Result<()> {
        let Proxy {
            image,
            network,
            name,
            caddyfile,
            port,
            address,
        } = proxy;
        Containers::remove(name);
        started.containers.0.push(name.to_string());
        let cmd = hardened(Cmd::new("docker").args(["run", "-d", "--name", name]))
            .args(["--network", network, "--add-host"])
            .arg(format!("{RUSTFS_SERVICE}:{address}"))
            .arg("-p")
            .arg(format!("127.0.0.1:{port}:8080"))
            .arg("-v")
            .arg(mount(caddyfile))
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
            let url = format!("http://127.0.0.1:{port}/");
            let got = out_of(Cmd::new("curl").args([
                "-s",
                "-o",
                "/dev/null",
                "-w",
                "%{http_code}",
                &url,
            ]))?;
            if got == "404" {
                break;
            }
            if attempt >= 40 {
                let _ = Cmd::new("docker").args(["logs", name]).status();
                return Err(stop(&format!("the proxy {name} does not answer")));
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        Ok(())
    }

    /// The download, the refusals and CORS through the proxy that listens on `self.port`.
    fn phase(&mut self, label: &str, uploads: bool, cors: bool) -> Result<()> {
        println!(
            "---- {label}: uploads {}, CORS {}, the proxy on 127.0.0.1:{}",
            if uploads { "on" } else { "off" },
            if cors { "on" } else { "off" },
            self.port
        );
        let doc = format!("hello files host, {label}");
        let sha = self.sha(&doc)?;
        let key = key_path(&sha);
        let secret = format!("SECRETTOKEN-{label}");
        let sig = "a".repeat(64);
        let public_key = format!("https://{PUBLIC}{key}");

        // The upload, through the proxy, with the signed Host.
        if uploads {
            let got = self.put(&doc, &[])?;
            self.is(&format!("{label}: a presigned PUT with the public Host, the signed checksum and type, is stored (200)"), &got, "200");
            let got = self.put(&"x".repeat(1024), &[])?;
            self.is(
                &format!("{label}: a PUT body of exactly upload.maxBytes (1024) is stored"),
                &got,
                "200",
            );
            let big = "y".repeat(2048);
            let got = self.put(&big, &[])?;
            self.is(&format!("{label}: a PUT body over upload.maxBytes (2048 > 1024) is refused with 413, as sent with a length"), &got, "413");
            let big_url = self.sign("GET", &key_path(&self.sha(&big)?), &[])?;
            let got = self.status(&[&self.local(&big_url)])?;
            self.is(
                &format!("{label}: ... and nothing of it is in the bucket"),
                &got,
                "404",
            );
            let got = self.put(
                &big,
                &["-H", "Transfer-Encoding: chunked", "-H", "Content-Length:"],
            )?;
            self.is(
                &format!(
                    "{label}: ... nor when it is sent chunked, with no length to refuse it by"
                ),
                &got,
                "413",
            );
            let got =
                self.status(&["-X", "PUT", "--data-binary", "x", &self.local(&public_key)])?;
            self.is(
                &format!("{label}: a PUT with no signature is refused by the proxy (403)"),
                &got,
                "403",
            );
        } else {
            let got = self.put(&doc, &[])?;
            self.is(
                &format!(
                    "{label}: a presigned PUT, signed right, is refused: uploads are off (405)"
                ),
                &got,
                "405",
            );
            // The object read below was put in by the phase that ran first (its seed).
        }

        // The download, through the proxy.
        let disposition = "attachment; filename=\"a b.txt\"; filename*=UTF-8''a%20b.txt";
        let url = self.sign(
            "GET",
            &key,
            &[
                "--query",
                &format!("response-content-disposition={disposition}"),
                "--query",
                "response-content-type=application/octet-stream",
                "--query",
                "response-cache-control=private, max-age=300",
            ],
        )?;
        let local = self.local(&url);
        self.fetch(&[&local])?;
        let body = self.body();
        self.is(
            &format!(
                "{label}: a presigned GET with the public Host returns the bytes that were put"
            ),
            &body,
            &doc,
        );
        let header = |p: &Proof, name: &str| p.header(name);
        let got = header(self, "content-disposition");
        self.is(
            &format!("{label}: ... with the signed Content-Disposition"),
            &got,
            disposition,
        );
        for (what, name, want) in [
            (
                "... the signed Content-Type",
                "content-type",
                "application/octet-stream",
            ),
            (
                "... the signed Cache-Control",
                "cache-control",
                "private, max-age=300",
            ),
            (
                "... X-Content-Type-Options: nosniff, once",
                "x-content-type-options",
                "nosniff",
            ),
            (
                "... Content-Security-Policy: default-src 'none'; sandbox, once",
                "content-security-policy",
                "default-src 'none'; sandbox",
            ),
            (
                "... Referrer-Policy: no-referrer, once",
                "referrer-policy",
                "no-referrer",
            ),
        ] {
            let got = header(self, name);
            self.is(&format!("{label}: {what}"), &got, want);
        }
        let got = format!("{}{}", self.header("server"), self.header("via"));
        self.is(
            &format!("{label}: ... no Server and no Via header (neither RustFS's nor Caddy's)"),
            &got,
            "",
        );
        let got = self.header("access-control-allow-origin");
        self.is(
            &format!("{label}: ... no CORS header without an Origin"),
            &got,
            "",
        );
        let range = self.local(&self.sign(
            "GET",
            &key,
            &["--query", "response-content-type=text/plain"],
        )?);
        self.fetch(&["-H", "Range: bytes=0-4", &range])?;
        let body = self.body();
        self.is(
            &format!("{label}: a Range of the same URL is a 206 with the 5 bytes"),
            &body,
            &doc[..5],
        );
        let content_range = self.header("content-range");
        self.is(
            &format!("{label}: ... and its Content-Range"),
            content_range.split('/').next().unwrap_or_default(),
            "bytes 0-4",
        );
        let head_url = self.local(&self.sign("HEAD", &key, &[])?);
        self.public(&["-I", "-D", &self.file("h"), "-o", "/dev/null", &head_url])?;
        let got = self.header("content-length");
        self.is(
            &format!("{label}: a HEAD (a URL signed for HEAD) says the length"),
            &got,
            &doc.len().to_string(),
        );
        let got = self.header("x-content-type-options");
        self.is(&format!("{label}: ... with nosniff"), &got, "nosniff");
        // The Host is the signed one, with its port.
        let port_url = out_of(
            Cmd::new("node")
                .arg(chart_dir().join("tests/presign.mjs"))
                .args(["GET", &format!("https://{PUBLIC}:8443{key}"), "300"]),
        )?;
        let got = out_of(
            Cmd::new("curl")
                .args(["-sS", "-o", "/dev/null", "-w", "%{http_code}", "-H"])
                .arg(format!("Host: {PUBLIC}:8443"))
                .args(["-H", "X-Forwarded-Proto: https"])
                .arg(self.local(&port_url)),
        )?;
        self.is(&format!("{label}: a URL signed for a Host with a port works only with that Host (kept, port and all)"), &got, "200");
        let got = out_of(
            Cmd::new("curl")
                .args([
                    "-sS",
                    "-o",
                    "/dev/null",
                    "-w",
                    "%{http_code}",
                    "-H",
                    "Host: other.example",
                ])
                .arg(&local),
        )?;
        self.is(&format!("{label}: a URL sent with another Host than the one signed is refused by RustFS (403)"), &got, "403");

        // What must be refused.
        let tail = key.strip_prefix(&format!("/{BUCKET}")).unwrap_or(&key);
        let paths = [
            "/".to_string(),
            format!("/{BUCKET}"),
            format!("/{BUCKET}/"),
            format!("/{BUCKET}/?list-type=2"),
            format!("/{BUCKET}/threads/"),
            format!("/{BUCKET}/threads/{TID}/"),
            format!("/other-bucket{tail}"),
            format!("/{BUCKET}/other{tail}"),
            "/rustfs/admin/v3/info".to_string(),
            "/minio/admin/v3/info".to_string(),
            "/health/live".to_string(),
            "/health/ready".to_string(),
            "/rustfs/console/".to_string(),
            "/metrics".to_string(),
        ];
        for p in &paths {
            let code = self.status(&[&self.plain(&format!("{p}?X-Amz-Signature={sig}"))])?;
            self.is(&format!("{label}: {p} is a 404"), &code, "404");
        }
        let list_url = self.sign("GET", &format!("/{BUCKET}/"), &["--query", "list-type=2"])?;
        let got = self.status(&[&self.local(&list_url)])?;
        self.is(&format!("{label}: the bucket's listing, with a signature that is right, is a 404 (the path is not an artifact key)"), &got, "404");
        let got = self.status(&[&self.plain(&format!("/{key}?X-Amz-Signature={sig}"))])?;
        self.is(
            &format!("{label}: a doubled slash is a 404 (not folded into a path that matches)"),
            &got,
            "404",
        );
        let got =
            self.status(&[&self.plain(&format!("/{BUCKET}/x/..{tail}?X-Amz-Signature={sig}"))])?;
        self.is(&format!("{label}: a /../ is a 404"), &got, "404");
        // A `%` in the path: the match decodes it once, RustFS is sent it as it is, so the proxy
        // refuses it (the presigner never writes one into this path).
        let first_enc = format!("%{:02x}{}", sha.as_bytes()[0], &sha[1..]);
        for pc in [
            format!("/{BUCKET}%2Fthreads/{TID}/{sha}"),
            format!("/{BUCKET}/threads/{TID}%2F{sha}"),
            format!("/{BUCKET}/threads/{TID}/{first_enc}"),
            format!("/{BUCKET}/threads/%2e%2e/{BUCKET}/threads/{TID}/{sha}"),
            format!("/{BUCKET}/threads/{TID}/{sha}%2F"),
            format!("/{BUCKET}/threads/{TID}/{sha}/%2e%2e/{sha}"),
        ] {
            let got = self.status(&[&self.plain(&format!("{pc}?X-Amz-Signature={sig}"))])?;
            self.is(
                &format!("{label}: a path with a % ({pc}) is a 404, signature or not"),
                &got,
                "404",
            );
        }
        let got = self.status(&[&local])?;
        self.is(&format!("{label}: ... and a % in the query is no harm (the signed GET's own X-Amz-Credential has %2F)"), &got, "200");
        let unsigned = self
            .public(&["-w", "\n%{http_code}", &self.local(&public_key)])?
            .replace('\n', " ");
        self.is(
            &format!(
                "{label}: an unsigned request for a key is refused by the proxy, in its words (403)"
            ),
            &unsigned,
            "a signed URL is required 403",
        );
        let got = self.public(&[
            "-w",
            "%{http_code}",
            "-o",
            "/dev/null",
            &self.local(&format!("{public_key}?X-Amz-Signature=zz")),
        ])?;
        self.is(
            &format!("{label}: a signature that is not 64 hex digits is the same 403"),
            &got,
            "403",
        );
        let sub_url = self.sign("GET", &key, &["--query", "uploads="])?;
        let got = self.public(&[
            "-o",
            &self.file("b"),
            "-w",
            "%{http_code}",
            &self.local(&sub_url),
        ])?;
        self.is(
            &format!(
                "{label}: an S3 subresource (?uploads), signed right, is refused by the proxy (403)"
            ),
            &got,
            "403",
        );
        let body = self.body();
        self.is(
            &format!("{label}: ... in the proxy's words, not RustFS's"),
            &body,
            "a signed URL is required",
        );
        let tag_url = self.sign("GET", &key, &["--query", "tagging="])?;
        let got = self.status(&[&self.local(&tag_url)])?;
        self.is(
            &format!("{label}: ?tagging is refused the same"),
            &got,
            "403",
        );
        // A member of the query twice: the signed GET above with `response-content-type` repeated.
        self.fetch(&[&format!("{local}&response-content-type=text/html")])?;
        let got = first_status(&self.head());
        self.is(&format!("{label}: a signed GET with a member of the query repeated (response-content-type=text/html appended) is refused (403)"), &got, "403");
        let got = lines_with(&self.read("b"), &["<Code>SignatureDoesNotMatch</Code>"])
            .len()
            .to_string();
        self.is(&format!("{label}: ... by RustFS (SignatureDoesNotMatch: its canonical query has both members), so the proxy needs no rule for a repeated member"), &got, "1");
        let got = self
            .header("content-type")
            .lines()
            .filter(|l| l.contains("text/html"))
            .count()
            .to_string();
        self.is(
            &format!("{label}: ... and its content type is not the appended one"),
            &got,
            "0",
        );
        let status = self
            .public(&[
                "-w",
                " %{http_code}",
                "-o",
                &self.file("b"),
                &format!("{local}&X-Amz-Expires=99999"),
            ])?
            .replace('\n', "");
        let words = lines_with(
            &self.read("b"),
            &["<Code>AuthorizationQueryParametersError</Code>"],
        )
        .len();
        self.is(&format!("{label}: a member the presigner writes, repeated (X-Amz-Expires, a longer life appended), is refused by RustFS too (400 AuthorizationQueryParametersError)"), &format!("{status}:{words}"), " 400:1");
        let got = self.status(&["-X", "GET", "--data-binary", "body of a GET", &local])?;
        self.is(
            &format!(
                "{label}: a GET with a body is refused (413), RustFS is sent one byte of it at most"
            ),
            &got,
            "413",
        );
        let header_signed = self.status(&[
            "--user",
            "minioadmin:minioadmin",
            "--aws-sigv4",
            "aws:amz:us-east-1:s3",
            &self.plain(&key),
        ])?;
        self.is(&format!("{label}: a request signed in a header (the S3 API's way for a holder of the key) is refused (403)"), &header_signed, "403");
        let del_url = self.sign("DELETE", &key, &[])?;
        let got = self.status(&["-X", "DELETE", &self.local(&del_url)])?;
        self.is(
            &format!("{label}: DELETE, with a URL signed for DELETE, is a 405"),
            &got,
            "405",
        );
        let get_again = self.local(&self.sign("GET", &key, &[])?);
        let got = self.public(&[&get_again])?;
        self.is(
            &format!("{label}: ... and the object is still there"),
            &got,
            &doc,
        );
        let post = self.local(&self.sign("POST", &key, &["--query", "uploads="])?);
        let got = self.status(&["-X", "POST", &post])?;
        self.is(
            &format!("{label}: POST (?uploads, a multipart upload) is a 405"),
            &got,
            "405",
        );
        let got = self.status(&["-X", "PATCH", &local])?;
        self.is(&format!("{label}: PATCH is a 405"), &got, "405");
        self.public(&[
            "-D",
            &self.file("h"),
            "-o",
            "/dev/null",
            "-X",
            "DELETE",
            &self.local(&del_url),
        ])?;
        let allow = if uploads {
            "GET, HEAD, OPTIONS, PUT"
        } else {
            "GET, HEAD, OPTIONS"
        };
        let got = self.header("allow");
        self.is(
            &format!("{label}: a refused method is told which are served"),
            &got,
            allow,
        );

        self.cors(label, cors, &local)?;
        // A Referer that carries a share-link capability, for the log check.
        let referer = format!("Referer: {ORIGIN}/s/{secret}");
        self.public(&["-o", "/dev/null", "-H", &referer, &local])?;
        Ok(())
    }

    fn cors(&mut self, label: &str, on: bool, base: &str) -> Result<()> {
        let head = self.file("h");
        let origin = format!("Origin: {ORIGIN}");
        let ask_get = "Access-Control-Request-Method: GET";
        let evil = "Origin: https://evil.example";
        let options = |p: &Proof, extra: &[&str]| -> Result<()> {
            let mut args = vec!["-X", "OPTIONS", "-D", head.as_str(), "-o", "/dev/null"];
            args.extend_from_slice(extra);
            args.push(base);
            p.public(&args)?;
            Ok(())
        };
        let read = |p: &Proof, extra: &[&str]| -> Result<()> {
            let mut args = vec!["-D", head.as_str(), "-o", "/dev/null"];
            args.extend_from_slice(extra);
            args.push(base);
            p.public(&args)?;
            Ok(())
        };
        if on {
            options(
                self,
                &[
                    "-H",
                    &origin,
                    "-H",
                    ask_get,
                    "-H",
                    "Access-Control-Request-Headers: dpop",
                ],
            )?;
            let got = first_status(&self.head());
            self.is(
                &format!("{label}: a preflight from a listed origin is a 204 the proxy answers"),
                &got,
                "204",
            );
            let got = self.header("access-control-allow-origin");
            self.is(
                &format!("{label}: ... with that origin, not *"),
                &got,
                ORIGIN,
            );
            let got = self.header("access-control-allow-methods");
            self.is(
                &format!("{label}: ... methods GET, HEAD, OPTIONS: never PUT"),
                &got,
                "GET, HEAD, OPTIONS",
            );
            let got = self.header("access-control-allow-headers");
            self.is(
                &format!("{label}: ... headers DPoP and Range"),
                &got,
                "DPoP, Range",
            );
            let got = self.header("vary");
            self.is(&format!("{label}: ... Vary: Origin"), &got, "Origin");
            let got = self.header("access-control-allow-credentials");
            self.is(&format!("{label}: ... no credentials"), &got, "");
            options(
                self,
                &[
                    "-H",
                    "Origin: tauri://localhost",
                    "-H",
                    "Access-Control-Request-Method: PUT",
                ],
            )?;
            let got = self.header("access-control-allow-methods");
            self.is(
                &format!("{label}: a preflight asking for PUT gets methods that do not have it"),
                &got,
                "GET, HEAD, OPTIONS",
            );
            options(self, &["-H", evil, "-H", ask_get])?;
            let got = cors_lines(&self.head(), false).to_string();
            self.is(
                &format!(
                    "{label}: a preflight from another origin is a 204 with no CORS header at all"
                ),
                &got,
                "0",
            );
            read(self, &["-H", &origin])?;
            let got = self.header("access-control-allow-origin");
            self.is(
                &format!("{label}: a read from a listed origin is answered as that origin"),
                &got,
                ORIGIN,
            );
            let got = self.header("access-control-expose-headers");
            self.is(
                &format!(
                    "{label}: ... exposing Content-Disposition, Content-Length and Content-Range"
                ),
                &got,
                "Content-Disposition, Content-Length, Content-Range",
            );
            let got = self.header("vary");
            self.is(
                &format!("{label}: ... and varying by Origin"),
                &got,
                "Origin",
            );
            read(self, &["-H", evil])?;
            let got = cors_lines(&self.head(), false).to_string();
            self.is(
                &format!("{label}: a read from another origin has no CORS header"),
                &got,
                "0",
            );
            let got = self.header("vary");
            self.is(&format!("{label}: ... but still varies by Origin (a cache must not give it to a listed one)"), &got, "Origin");
            read(self, &[])?;
            let got = format!(
                "{}:{}",
                self.header("vary"),
                cors_lines(&self.head(), false)
            );
            self.is(
                &format!(
                    "{label}: a read with no Origin varies by Origin too, and has no CORS header"
                ),
                &got,
                "Origin:0",
            );
        } else {
            options(self, &["-H", &origin, "-H", ask_get])?;
            let head_text = self.head();
            let got = format!(
                "{}:{}",
                first_status(&head_text),
                cors_lines(&head_text, true)
            );
            self.is(&format!("{label}: no origin listed: a preflight is a 204 with no Access-Control header and no Vary"), &got, "204:0");
            read(self, &["-H", &origin])?;
            let got = cors_lines(&self.head(), true).to_string();
            self.is(
                &format!("{label}: ... and a read from that origin has none either"),
                &got,
                "0",
            );
        }
        Ok(())
    }
}

/// What the proxies' logs must hold, and must not.
fn log_checks(checks: &mut Checks, all: &str, dead: &str) {
    let lines = lines_with(all, &[r#""logger":"http.log.access"#]).len();
    checks.check(
        &format!("logs: the proxies logged requests ({lines} access lines: the checks below are not vacuous)"),
        lines > 60,
    );
    checks.check(
        "logs: ... and an error with its request",
        !lines_with(dead, &[r#""level":"error""#]).is_empty(),
    );
    let leaks = lines_with(
        all,
        &[
            "X-Amz-Signature",
            "X-Amz-Credential",
            "X-Amz-Algorithm",
            "X-Amz-Expires",
            "X-Amz-SignedHeaders",
            "response-content-",
            "response-cache-",
            "AWS4-HMAC",
            "minioadmin",
            "SECRETTOKEN",
            "Referer",
        ],
    );
    checks.is(
        "logs: no signature, no access key id, no signed member of a query, no Referer in any log line (Authorization is Caddy's REDACTED)",
        &leaks.len().to_string(),
        "0",
    );
    for leak in &leaks {
        eprintln!("{}", leak.chars().take(400).collect::<String>());
    }
    checks.is(
        "logs: no uri carries a query string",
        &uris_with_query(all).to_string(),
        "0",
    );
}

pub fn run() -> Result<()> {
    need(&["docker", "helm", "node", "curl", "openssl", "sha256sum"])?;
    let chart = chart_dir();
    let port: u16 = var("FILES_PROOF_PORT", "18080")
        .parse()
        .context("FILES_PROOF_PORT")?;
    // The signer first: a presigner that disagrees with object_store's own vectors would make every
    // check below prove nothing.
    let code = Cmd::new("node")
        .arg(chart.join("tests/presign.mjs"))
        .arg("selftest")
        .status()?;
    if code != 0 {
        return Err(stop(
            "presign.mjs does not agree with object_store's vectors",
        ));
    }
    let tmp = TempDir::new("files-host-proof")?;
    let work = tmp.path().to_path_buf();
    let mut started = Started {
        containers: Containers::default(),
        rustfs: false,
    };

    // 1. The render.
    println!("rendering the chart");
    let bucket = format!("orchestrator.artifacts.s3.bucket={BUCKET}");
    let uploads_values = chart
        .join("tests/files-host-uploads.values.yaml")
        .to_string_lossy()
        .into_owned();
    let image = render(
        &chart,
        &work.join("on"),
        &[
            "--set",
            &bucket,
            "-f",
            &uploads_values,
            "--set",
            "orchestrator.artifacts.upload.maxBytes=1024",
        ],
        "no proxy in the render",
    )?;
    let off = render(
        &chart,
        &work.join("off"),
        &["--set", &bucket],
        "no proxy in the render",
    )?;
    if image != off {
        return Err(stop("the two renders name different images"));
    }
    println!("proxy image: {image}");

    // 2. RustFS and the proxies.
    let running = compose()
        .args(["ps", "-q", "--status", "running", "rustfs"])
        .capture()?
        .1;
    started.rustfs = running.trim().is_empty();
    must(compose().args(["up", "-d", "--wait", "rustfs"]))?;
    let (_, out, err) = compose().args(["run", "--rm", "rustfs-bucket"]).capture()?;
    if let Some(line) = format!("{out}{err}").lines().last() {
        println!("{line}");
    }
    let id = out_of(compose().args(["ps", "-q", "rustfs"]))?;
    let inspect = |format: &str| {
        must(Cmd::new("docker").args(["inspect", "-f", format, &id])).map(|s| s.trim().to_string())
    };
    let address = inspect("{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}")?;
    let network = inspect("{{range $k, $v := .NetworkSettings.Networks}}{{$k}}{{end}}")?;

    let mut proof = Proof {
        checks: Checks::default(),
        work: work.clone(),
        port,
    };
    let on = work.join("on/Caddyfile");
    proof.start_proxy(
        &mut started,
        Proxy {
            image: &image,
            network: &network,
            name: "files-proof-on",
            caddyfile: &on,
            port,
            address: &address,
        },
    )?;
    // The file the second phase reads is put in by this one (the second proxy does not take a PUT).
    let got = proof.put("hello files host, defaults", &[])?;
    proof.is(
        "seed: the file of the second phase is put in through the first proxy",
        &got,
        "200",
    );
    proof.phase("uploads-and-cors", true, true)?;
    let log_on = save_logs("files-proof-on", &work.join("log-on"))?;
    Containers::remove("files-proof-on");
    proof.start_proxy(
        &mut started,
        Proxy {
            image: &image,
            network: &network,
            name: "files-proof-off",
            caddyfile: &work.join("off/Caddyfile"),
            port,
            address: &address,
        },
    )?;
    proof.phase("defaults", false, false)?;
    let log_off = save_logs("files-proof-off", &work.join("log-off"))?;

    // A proxy whose upstream is down logs its errors with the request in them.
    let dead = port + 1;
    proof.port = dead;
    proof.start_proxy(
        &mut started,
        Proxy {
            image: &image,
            network: &network,
            name: "files-proof-dead",
            caddyfile: &on,
            port: dead,
            address: "127.0.0.1",
        },
    )?;
    let referer = format!("Referer: {ORIGIN}/s/SECRETTOKEN-dead");
    let sha = proof.sha("x")?;
    let url = proof.sign("GET", &key_path(&sha), &[])?;
    let got = proof.status(&["-H", &referer, &proof.local(&url)])?;
    proof.is("dead upstream: a signed read is a 502", &got, "502");
    let log_dead = save_logs("files-proof-dead", &work.join("log-dead"))?;

    // 4. The logs.
    let all = format!("{log_on}{log_off}{log_dead}");
    log_checks(&mut proof.checks, &all, &log_dead);

    println!();
    let checks = proof.checks;
    if checks.failed {
        println!("files host proof FAILED ({} checks passed)", checks.passed);
        return Err(Exit(1).into());
    }
    println!("files host proof passed ({} checks)", checks.passed);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_head_is_read_for_its_status_and_cors_lines() {
        let head = "HTTP/1.1 204 No Content\r\nVary: Origin\r\nAccess-Control-Allow-Origin: x\r\n";
        assert_eq!(first_status(head), "204");
        assert_eq!(cors_lines(head, false), 1);
        assert_eq!(cors_lines(head, true), 2);
        assert_eq!(first_status(""), "");
    }

    #[test]
    fn the_logs_that_leak_fail() {
        let access = "{\"logger\":\"http.log.access\",\"uri\":\"/a\"}\n".repeat(61);
        let dead = "{\"level\":\"error\"}\n";
        let mut checks = Checks::default();
        log_checks(&mut checks, &access, dead);
        assert!(!checks.failed);
        for (all, dead) in [
            (access.replacen("/a", "/a?b", 1), dead),
            (format!("{access}minioadmin\n"), dead),
            (access.clone(), "{\"level\":\"info\"}\n"),
            ("{}\n".repeat(61), dead),
        ] {
            let mut checks = Checks::default();
            log_checks(&mut checks, &all, dead);
            assert!(checks.failed);
        }
    }
}
