//! The claimed Android/iOS HTTPS link (ADR 0047).
//!
//! The hostname's association documents are public only after the real release certificate and Apple
//! app identity are named. They live in the web static server; the edge exposes exactly those two
//! paths without oauth2-proxy.

use anyhow::Context;

use super::caddy::in_block;
use super::spec;
use super::text::{all_in, config_of, doc, has};
use super::{Chart, Plan};
use crate::util::root;

pub(super) fn plan(plan: &mut Plan, _chart: &Chart) {
    plan.require(spec(&["--set", "auth.browser.enabled=true", "--set", "mobileAppLinks.enabled=true", "--set", "mobileAppLinks.android.sha256CertFingerprints={AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99}", "--set", "mobileAppLinks.ios.appId=ABCDE12345.com.vymalo.agentic", "--set", "orchestrator.cors.allowedOrigins={tauri://localhost,http://tauri.localhost}"]));
    plan.check("mobile links: one public ConfigMap holds Android's association", spec(&["--set", "auth.browser.enabled=true", "--set", "mobileAppLinks.enabled=true", "--set", "mobileAppLinks.android.sha256CertFingerprints={AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99}", "--set", "mobileAppLinks.ios.appId=ABCDE12345.com.vymalo.agentic", "--set", "orchestrator.cors.allowedOrigins={tauri://localhost,http://tauri.localhost}"]), |out| { has(&doc(out, "ConfigMap", "another-agentic-web-mobile-app-links"), r#"package_name":"com\.vymalo\.agentic""#) });
    plan.check("mobile links: the Android release certificate fingerprint is rendered", spec(&["--set", "auth.browser.enabled=true", "--set", "mobileAppLinks.enabled=true", "--set", "mobileAppLinks.android.sha256CertFingerprints={AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99}", "--set", "mobileAppLinks.ios.appId=ABCDE12345.com.vymalo.agentic", "--set", "orchestrator.cors.allowedOrigins={tauri://localhost,http://tauri.localhost}"]), |out| { has(&doc(out, "ConfigMap", "another-agentic-web-mobile-app-links"), "AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99") });
    plan.check("mobile links: iOS's application identifier and only the mobile callback are rendered", spec(&["--set", "auth.browser.enabled=true", "--set", "mobileAppLinks.enabled=true", "--set", "mobileAppLinks.android.sha256CertFingerprints={AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99}", "--set", "mobileAppLinks.ios.appId=ABCDE12345.com.vymalo.agentic", "--set", "orchestrator.cors.allowedOrigins={tauri://localhost,http://tauri.localhost}"]), |out| { has(&doc(out, "ConfigMap", "another-agentic-web-mobile-app-links"), r#"ABCDE12345\.com\.vymalo\.agentic.*"/mobile/auth/callback""#) });
    plan.check("mobile links: the web pod mounts the association documents and rolls on their change", spec(&["--set", "auth.browser.enabled=true", "--set", "mobileAppLinks.enabled=true", "--set", "mobileAppLinks.android.sha256CertFingerprints={AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99}", "--set", "mobileAppLinks.ios.appId=ABCDE12345.com.vymalo.agentic", "--set", "orchestrator.cors.allowedOrigins={tauri://localhost,http://tauri.localhost}"]), |out| { let web = &doc(out, "Deployment", "another-agentic-web"); all_in(web, &["checksum/mobile-app-links: [0-9a-f]{64}$", "mountPath: /srv/mobile-app-links$", "name: another-agentic-web-mobile-app-links$"]) });
    plan.check("mobile links: only the two association paths bypass oauth2-proxy", spec(&["--set", "auth.browser.enabled=true", "--set", "mobileAppLinks.enabled=true", "--set", "mobileAppLinks.android.sha256CertFingerprints={AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99}", "--set", "mobileAppLinks.ios.appId=ABCDE12345.com.vymalo.agentic", "--set", "orchestrator.cors.allowedOrigins={tauri://localhost,http://tauri.localhost}"]), |out| { has(&doc(out, "ConfigMap", "another-agentic-edge"), r#"path /\.well-known/assetlinks\.json /\.well-known/apple-app-site-association"#) });
    plan.check("mobile links: the edge sends the documents to the web without an identity header", spec(&["--set", "auth.browser.enabled=true", "--set", "mobileAppLinks.enabled=true", "--set", "mobileAppLinks.android.sha256CertFingerprints={AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99}", "--set", "mobileAppLinks.ios.appId=ABCDE12345.com.vymalo.agentic", "--set", "orchestrator.cors.allowedOrigins={tauri://localhost,http://tauri.localhost}"]), |out| { Ok(in_block(out, "@mobileAppLinks", "reverse_proxy another-agentic-web:3000")? && in_block(out, "@mobileAppLinks", "header_up -Authorization")? && in_block(out, "@mobileAppLinks", "header_up -X-Auth-Request-Email")?) });
    plan.check("mobile links: CORS includes Android and iOS webview origins", spec(&["--set", "auth.browser.enabled=true", "--set", "mobileAppLinks.enabled=true", "--set", "mobileAppLinks.android.sha256CertFingerprints={AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99}", "--set", "mobileAppLinks.ios.appId=ABCDE12345.com.vymalo.agentic", "--set", "orchestrator.cors.allowedOrigins={tauri://localhost,http://tauri.localhost}"]), |out| { let cfg = &config_of(out, "config.yaml"); all_in(cfg, &[r#"^      - "tauri://localhost"$"#, r#"^      - "http://tauri.localhost"$"#]) });
    plan.plain(
        "mobile links: the static server serves association JSON rather than the HTML fallback",
        || {
            let caddy = std::fs::read_to_string(root().join("web/Caddyfile"))
                .context("read web/Caddyfile")?;
            all_in(
                &caddy,
                &[
                    r#"@androidAppLinks path /\.well-known/assetlinks\.json"#,
                    r#"@iosUniversalLinks path /\.well-known/apple-app-site-association"#,
                    r#"root \* /srv/mobile-app-links"#,
                    "header Content-Type application/json",
                ],
            )
        },
    );
    plan.require(spec(&[]));
    plan.refuses(
        "refused: mobile links without Android's release certificate",
        spec(&[
            "--set",
            "auth.browser.enabled=true",
            "--set",
            "mobileAppLinks.enabled=true",
            "--set",
            "mobileAppLinks.ios.appId=ABCDE12345.com.vymalo.agentic",
            "--set",
            "orchestrator.cors.allowedOrigins={tauri://localhost,http://tauri.localhost}",
        ]),
    );
    plan.refuses(
        "refused: mobile links with a malformed Android certificate fingerprint",
        spec(&[
            "--set",
            "auth.browser.enabled=true",
            "--set",
            "mobileAppLinks.enabled=true",
            "--set",
            "mobileAppLinks.android.sha256CertFingerprints={aa:bb}",
            "--set",
            "mobileAppLinks.ios.appId=ABCDE12345.com.vymalo.agentic",
            "--set",
            "orchestrator.cors.allowedOrigins={tauri://localhost,http://tauri.localhost}",
        ]),
    );
    plan.refuses("refused: mobile links without iOS's Apple Team ID", spec(&["--set", "auth.browser.enabled=true", "--set", "mobileAppLinks.enabled=true", "--set", "mobileAppLinks.android.sha256CertFingerprints={AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99}", "--set", "orchestrator.cors.allowedOrigins={tauri://localhost,http://tauri.localhost}"]));
    plan.refuses("refused: mobile links without Android's CORS origin", spec(&["--set", "auth.browser.enabled=true", "--set", "mobileAppLinks.enabled=true", "--set", "mobileAppLinks.android.sha256CertFingerprints={AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99}", "--set", "mobileAppLinks.ios.appId=ABCDE12345.com.vymalo.agentic", "--set", "orchestrator.cors.allowedOrigins={tauri://localhost}"]));
}
