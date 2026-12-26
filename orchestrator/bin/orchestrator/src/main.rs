//! The orchestrator service. Configuration is one YAML file (`ORCH_CONFIG_FILE`, ADR 0034, see
//! the README and `docs/api/config.md`) with the flags and variables of the transition release
//! over it, or the flags and variables alone; `boot` composes the adapters and `config` reads and
//! validates the file, the flags, the environment and the agent list.

mod artifacts;
mod auth;
mod boot;
mod cloud_agents;
mod config;
mod credentials;
#[cfg(feature = "surface-webhook-github-apps")]
mod github_apps;
mod limits;
mod links;
mod local;
mod logging;
mod migrate;
mod model;
mod model_keys;
mod model_relay;
mod owners;
/// The per-test schema helper of the Postgres store's own tests, shared instead of copied.
#[cfg(test)]
#[path = "../../../crates/store-postgres/tests/support/mod.rs"]
mod pgdb;
mod profile;
mod project_payer;
mod provisioner;
#[cfg(feature = "provisioner-dac-plane")]
mod provisioner_dac_plane;
mod push;
mod run_bindings;
mod search;
mod secrets;
mod skill_marketplace;
mod tls;
mod usage;
mod user_tools;

use std::process::ExitCode;

use adam_host::HostError;
use boot::Fatal;
use clap::{CommandFactory as _, FromArgMatches as _, parser::ValueSource};
use config::{Args, ConfigError, FlagSecrets, LogFormat};
use orch_core::{Classify as _, ErrorClass};
use orch_ports::{SecretError, StoreError};

/// Resolves on SIGTERM (Kubernetes) or SIGINT (Ctrl-C).
async fn termination() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut term) => {
                tokio::select! {
                    _ = tokio::signal::ctrl_c() => {}
                    _ = term.recv() => {}
                }
            }
            Err(e) => {
                tracing::warn!(error = %e, "cannot listen for SIGTERM; only Ctrl-C stops the service");
                let _ = tokio::signal::ctrl_c().await;
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}

/// sysexits.h: a configuration error.
const EX_CONFIG: u8 = 78;
/// sysexits.h: a service the process needs (Postgres) is unavailable.
const EX_UNAVAILABLE: u8 = 69;
/// sysexits.h: an operating system error (the listen address cannot be bound).
const EX_OSERR: u8 = 71;
/// sysexits.h: an internal software error (a component of the service stopped or panicked).
const EX_SOFTWARE: u8 = 70;

/// The exit code for a fatal error, found by walking its source chain for the first cause
/// that says what kind of failure it is (sysexits.h values, *unverified*: from memory of the
/// BSD header). Anything else exits 1.
fn exit_code(err: &anyhow::Error) -> u8 {
    // The deployment points at a PostgreSQL below the floor (ADR 0107 decision 4): either store's
    // migrations refused it before any DDL, and a restart changes nothing. Read before the walk
    // below, wherever it sits in the chain: the port error that carries it (the thread store's
    // `Internal`, the secret store's `Unavailable`, whose outage test depends on the build's
    // features) must not decide first.
    if err.chain().any(|cause| {
        matches!(
            cause.downcast_ref::<orch_pg_migrate::MigrateError>(),
            Some(orch_pg_migrate::MigrateError::ServerTooOld { .. })
        )
    }) {
        return EX_CONFIG;
    }
    for cause in err.chain() {
        if cause.downcast_ref::<ConfigError>().is_some() {
            return EX_CONFIG;
        }
        if let Some(store) = cause.downcast_ref::<StoreError>()
            && store.class() == ErrorClass::Transient
        {
            return EX_UNAVAILABLE;
        }
        // The secret store of people's own MCP servers (`userToolServers.enabled`) is in the same
        // database: the same outage. Not every `Unavailable` of that port is one (a statement the
        // database refuses, a missing privilege at `migrate`, is `Unavailable` too), and the thread
        // store's equivalent exits 1.
        if let Some(secrets) = cause.downcast_ref::<SecretError>()
            && user_tools::is_outage(secrets)
        {
            return EX_UNAVAILABLE;
        }
        // The local agents' database (a build with `agent-local`) is unreachable: same as the store.
        if local::is_unavailable(cause) {
            return EX_UNAVAILABLE;
        }
        if let Some(Fatal::Listen { .. }) = cause.downcast_ref::<Fatal>() {
            return EX_OSERR;
        }
        // The bucket's lifecycle rule could not be read: the bucket is down, not misconfigured.
        if let Some(Fatal::LifecycleRule(_)) = cause.downcast_ref::<Fatal>() {
            return EX_UNAVAILABLE;
        }
        // A component (the HTTP server, the dispatcher) stopped, ended early or panicked.
        if cause.downcast_ref::<HostError>().is_some() {
            return EX_SOFTWARE;
        }
        if cause.downcast_ref::<tokio::task::JoinError>().is_some() {
            return EX_SOFTWARE;
        }
    }
    1
}

/// The secret flags that were given on the command line: a flag wins over its variable, and a
/// secret that the file names as `{ env: NAME }` is read from the flag when there is one.
fn flag_secrets(args: &Args, matches: &clap::ArgMatches) -> FlagSecrets {
    config::secret_flags()
        .filter(|(_, id)| matches.value_source(id) == Some(ValueSource::CommandLine))
        .filter_map(|(var, _)| args.secret_value(var).map(|value| (var, value)))
        .collect()
}

#[tokio::main]
async fn main() -> ExitCode {
    // First thing, before any key is made (ADR 0126, adam-rs ADR 0109): no core file, and no process of the same user
    // may read this one's memory. A refusal by the kernel is fatal: the key of the leaf is in this memory.
    if let Err(e) = orch_leaf::forbid_memory_dumps() {
        eprintln!("cannot make the process undumpable: {e}");
        return ExitCode::from(EX_OSERR);
    }
    // `--help` and `--version` exit 0 here, and a malformed command line exits 2 (clap's usage
    // error); every problem with a *value* is a `ConfigError`, exit 78, after tracing is up.
    let matches = Args::command().get_matches();
    let mut args = Args::from_arg_matches(&matches).unwrap_or_else(|e| e.exit());
    // A command is not the service: it has its own configuration, logging and exit codes.
    if let Some(command) = args.command.take() {
        if args.print_config || args.check {
            Args::command()
                .error(
                    clap::error::ErrorKind::ArgumentConflict,
                    "--print-config and --check read the configuration of the service and take no command",
                )
                .exit();
        }
        if let Some(profile) = args.profile {
            Args::command()
                .error(
                    clap::error::ErrorKind::ArgumentConflict,
                    format!(
                        "--profile {} configures the service and takes no command",
                        profile.name()
                    ),
                )
                .exit();
        }
        return match command {
            migrate::Command::Artifacts(artifacts) => {
                migrate::run_command(artifacts, args, &matches).await
            }
            migrate::Command::Secrets(secrets) => {
                secrets::run_command(secrets, args, &matches).await
            }
            migrate::Command::Usage(usage) => usage::run_command(usage, args, &matches).await,
            migrate::Command::Search(search) => search::run_command(search, args, &matches).await,
            migrate::Command::Owners(owners) => owners::run_command(owners, args, &matches).await,
        };
    }
    let print = args.print_config;
    let check = args.check;
    let format = LogFormat::parse(args.log_format.as_deref());
    let flags = flag_secrets(&args, &matches);
    // The configuration is read before tracing is installed, so that every line carries the
    // role and the instance id. A bad configuration is logged like any other fatal error, just
    // without them (there is no role yet).
    let loaded = config::Loaded::from_process(args, flags);
    if check {
        // `--check` opens no connection, starts nothing and installs no subscriber: the file is
        // loaded, its references are resolved, and every error is printed for the operator.
        return match loaded {
            Ok(loaded) => {
                for note in &loaded.notes {
                    eprintln!("{}", note.describe());
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                report(&e);
                ExitCode::from(EX_CONFIG)
            }
        };
    }
    if print {
        // `--print-config` opens no connection and starts no logging: stdout is the YAML.
        return match loaded {
            Ok(loaded) => {
                for note in &loaded.notes {
                    eprintln!("{}", note.describe());
                }
                print!("{}", loaded.merged.unwrap_or_default());
                ExitCode::SUCCESS
            }
            Err(e) => {
                report(&e);
                ExitCode::from(EX_CONFIG)
            }
        };
    }
    let format = match &loaded {
        Ok(loaded) => loaded.config.log_format,
        Err(_) => format,
    };
    let filter = logging::spec_from_env_or_file(
        loaded
            .as_ref()
            .ok()
            .and_then(|loaded| loaded.config.log_filter.as_deref()),
    );
    logging::init(
        format,
        loaded.as_ref().ok().map(|loaded| logging::ProcessFields {
            role: loaded.config.role.as_str(),
            instance: loaded.config.instance_id.clone(),
        }),
        filter.as_deref(),
    );
    let outcome = match loaded {
        Ok(loaded) => {
            for note in &loaded.notes {
                note.log();
            }
            boot::run(loaded.config, termination()).await
        }
        Err(e) => {
            // The list of errors of a file, one per line, for the person who has to fix it.
            report(&e);
            Err(anyhow::Error::from(e).context("reading the configuration"))
        }
    };
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            // One structured line, so a log collector sees why the process died: every layer
            // once (`{:#}` joins the chain; no message repeats its source).
            let code = exit_code(&e);
            tracing::error!(error = %format!("{e:#}"), code, "orchestrator failed");
            ExitCode::from(code)
        }
    }
}

/// The errors of a configuration file on stderr, one line each (the other errors are one line,
/// which the structured log line carries).
fn report(error: &ConfigError) {
    if let ConfigError::Document(lines) = error {
        for line in lines {
            eprintln!("configuration error: {line}");
        }
    } else {
        eprintln!("configuration error: {error}");
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use std::io;

    use super::*;

    fn boxed(msg: &str) -> orch_core::BoxError {
        msg.into()
    }

    #[test]
    fn exit_codes_follow_the_root_cause() {
        let config = anyhow::Error::from(ConfigError::Missing("DATABASE_URL"))
            .context("reading the configuration");
        assert_eq!(exit_code(&config), 78);

        let no_local = anyhow::Error::from(ConfigError::LocalAgentsNotCompiled {
            agent: "helper".to_owned(),
            feature: "agent-local",
        })
        .context("reading the configuration");
        assert_eq!(exit_code(&no_local), 78);

        let removed = anyhow::Error::from(ConfigError::RemovedSurface {
            name: "chat-api",
            removed: "2026-09-30",
            what: "the legacy chat API interaction routes",
            replacement: "the AG-UI routes",
        })
        .context("reading the configuration");
        assert_eq!(exit_code(&removed), 78);

        // The errors of a configuration file are one error, 78, however many lines it lists.
        let document = anyhow::Error::from(ConfigError::Document(vec![
            "database.url: a secret is a reference".to_owned(),
            "server.role: not an allowed value".to_owned(),
        ]))
        .context("reading the configuration");
        assert_eq!(exit_code(&document), 78);

        let gate = anyhow::Error::from(ConfigError::Gate {
            context: "AGENTS_FILE",
            reason: "the ci source is not available yet".to_owned(),
        })
        .context("reading the configuration");
        assert_eq!(exit_code(&gate), 78);
        // A token variable that is missing, or a file that cannot be read, is a configuration error.
        let no_token = anyhow::Error::from(ConfigError::McpTokenEnvMissing {
            entry: 1,
            var: "MCP_TOKEN_ALICE".to_owned(),
        })
        .context("reading the configuration");
        assert_eq!(exit_code(&no_token), 78);
        let no_file = anyhow::Error::from(ConfigError::McpTokensFileRead {
            path: "/etc/orch/mcp-tokens.yaml".into(),
            source: io::Error::from(io::ErrorKind::NotFound),
        })
        .context("reading the configuration");
        assert_eq!(exit_code(&no_file), 78);

        let db_down = anyhow::Error::from(StoreError::unavailable(io::Error::other("refused")))
            .context("cannot connect to Postgres");
        assert_eq!(exit_code(&db_down), 69);

        // The local agents' database (the feature `agent-local`) is the same outage: 69.
        #[cfg(feature = "agent-local")]
        {
            let down = anyhow::Error::from(orch_agent_adam::LocalAgentsError::unavailable(
                io::Error::other("refused"),
            ))
            .context("cannot connect the local agents to Postgres");
            assert_eq!(exit_code(&down), 69);
        }

        // People's own MCP servers keep their secrets in the same database: its outage is the same.
        let secrets_down =
            anyhow::Error::from(SecretError::unavailable("the database cannot be reached"))
                .context("cannot connect the secret store to Postgres (secrets)");
        assert_eq!(exit_code(&secrets_down), 69);
        let secrets_corrupt =
            anyhow::Error::from(SecretError::corrupt("the applied migrations do not match"))
                .context("cannot apply the migrations of the secret store (secrets)");
        assert_eq!(
            exit_code(&secrets_corrupt),
            1,
            "only a transient failure is 69"
        );

        let db_bug = anyhow::Error::from(StoreError::internal(io::Error::other("syntax")))
            .context("cannot apply the database migrations");
        assert_eq!(
            exit_code(&db_bug),
            1,
            "only a transient store failure is 69"
        );

        let listen = anyhow::Error::from(Fatal::Listen {
            addr: "0.0.0.0:80".parse().unwrap(),
            source: io::Error::from(io::ErrorKind::AddrInUse),
        });
        assert_eq!(exit_code(&listen), 71);

        let stopped = anyhow::Error::from(HostError::Stopped {
            component: "the dispatcher".to_owned(),
            source: boxed("lost the database"),
        });
        assert_eq!(exit_code(&stopped), 70);
        let panicked = anyhow::Error::from(HostError::Panicked {
            component: "the HTTP server".to_owned(),
            source: boxed("boom"),
        });
        assert_eq!(exit_code(&panicked), 70);
        let early = anyhow::Error::from(HostError::EndedEarly {
            component: "the dispatcher".to_owned(),
        });
        assert_eq!(exit_code(&early), 70);
        assert_eq!(exit_code(&anyhow::Error::from(HostError::NothingToRun)), 70);

        assert_eq!(exit_code(&anyhow::anyhow!("something else")), 1);
    }

    /// ADR 0107 decision 4: a server below the floor, refused by either store's migrations, is a
    /// configuration error (78), never an outage that a restart would retry.
    #[test]
    fn a_server_below_the_floor_exits_78() {
        let too_old = || orch_pg_migrate::MigrateError::ServerTooOld {
            found: 170_006,
            required: orch_pg_migrate::MIN_SERVER_VERSION,
        };
        let store = anyhow::Error::from(StoreError::internal(too_old()))
            .context("cannot apply the database migrations");
        assert_eq!(exit_code(&store), 78, "{store:#}");
        let secrets = anyhow::Error::from(
            SecretError::unavailable("the database server is older than the secret store needs")
                .with_source(too_old()),
        )
        .context("cannot apply the migrations of the secret store (secrets)");
        assert_eq!(exit_code(&secrets), 78, "{secrets:#}");
    }

    /// The secret store's errors at startup, as its adapter makes them (no database needed): a
    /// server that cannot be reached is the outage (69); a connection string the driver cannot send
    /// is a refusal, the thread store's `Internal` (1), never a restart for ever.
    #[cfg(feature = "secrets-pg")]
    #[tokio::test]
    async fn the_secret_store_s_own_errors_have_their_exit_codes() {
        use std::time::Duration;

        use orch_secrets_pg::{KeyBytes, KeyId, Keyring, PgSecretStore};

        let keys = || {
            Keyring::new(
                KeyId::parse("k1").unwrap(),
                [(KeyId::parse("k1").unwrap(), KeyBytes::from_bytes([1; 32]))],
            )
            .unwrap()
        };
        let migrate = |url: String| {
            let keys = keys();
            async move {
                let options: orch_pg_connect::PgOptions = url.parse().unwrap();
                let pool = options.pool(1, Duration::from_millis(200)).unwrap();
                let error = PgSecretStore::from_pool(pool, keys)
                    .migrate()
                    .await
                    .unwrap_err();
                anyhow::Error::from(error)
                    .context("cannot apply the migrations of the secret store (secrets)")
            }
        };

        // nothing listens on port 1: the database is down, tried again until the wait runs out
        let down = migrate("postgres://u@127.0.0.1:1/db?sslmode=disable".to_owned()).await;
        assert_eq!(exit_code(&down), 69, "{down:#}");

        // a listener that never answers takes the connection; a NUL in the user cannot be sent
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let refused = migrate(format!(
            "postgres://a%00b@127.0.0.1:{port}/db?sslmode=disable"
        ))
        .await;
        assert_eq!(exit_code(&refused), 1, "{refused:#}");
        drop(listener);
    }
    #[tokio::test]
    async fn a_panicked_task_is_a_software_error_wherever_it_sits() {
        let join = tokio::spawn(async { panic!("boom") }).await.unwrap_err();
        let e = anyhow::Error::from(join).context("the dispatcher panicked");
        assert_eq!(exit_code(&e), 70);
    }

    #[test]
    fn the_first_cause_in_the_chain_decides() {
        // A Postgres outage carries an io::Error deep down; it is still 69, not an OS error.
        let e = anyhow::Error::from(StoreError::unavailable(io::Error::other("reset")))
            .context("cannot connect to Postgres");
        assert_eq!(exit_code(&e), 69);
    }

    #[test]
    fn a_fatal_error_prints_every_layer_once() {
        let e = anyhow::Error::from(StoreError::unavailable(io::Error::other(
            "connection refused",
        )))
        .context("cannot connect to Postgres");
        let line = format!("{e:#}");
        assert_eq!(
            line,
            "cannot connect to Postgres: store unavailable: connection refused"
        );
    }
}
