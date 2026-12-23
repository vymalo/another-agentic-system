/** Where the platform tests' parts listen. The two NodePorts are the ones of dev/platform/kind-config.yaml. */
// nosemgrep: opt.opengrep-rules.typescript.react.security.react-insecure-request -- loopback test server, never leaves the runner
export const ISSUER = "http://127.0.0.1:18104";
// nosemgrep: opt.opengrep-rules.typescript.react.security.react-insecure-request -- loopback test server, never leaves the runner
export const API = "http://127.0.0.1:18105";
// nosemgrep: opt.opengrep-rules.typescript.react.security.react-insecure-request -- loopback test server, never leaves the runner
export const ORCHESTRATOR = "http://127.0.0.1:4010";
export const EDGE_PORT = 4110;
// nosemgrep: opt.opengrep-rules.typescript.react.security.react-insecure-request -- loopback test server, never leaves the runner
export const EDGE = `http://127.0.0.1:${EDGE_PORT}`;

export const PERMISSIONS_COOKIE = "platform-permissions";
/** The kind cluster of `cargo xtask cluster platform-up`, and the namespace its agents live in. */
export const CONTEXT = "kind-platform";
export const NAMESPACE = "platform";
