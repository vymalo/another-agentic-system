//! The subcommand `orchestrator owners report` (ANR-1523): the dry run of the owner-key migration
//! (ANR-1517, ANR-Q181 *"Migrate to sub"*). It prints, for every relation of the schema with an
//! `owner` column, how many of its rows `owner_sub_map` (migration `0041`) holds, and every owner
//! it does not hold. It moves nothing, writes nothing and is safe on a live database.
//!
//! It loads **the database of the configuration file and nothing else** ([`crate::config::load_database`]):
//! no agents file, no thread-tools key, no model key is read. It applies the store's migrations (so
//! a database that has not run the service yet has the map and the two functions), then reads the
//! two read-only functions the migration defines. The logs go to **stderr** so that stdout is the
//! report: one line of JSON.
//!
//! Exit codes (sysexits.h values):
//!
//! | Code | Meaning |
//! |---|---|
//! | `0` | the map holds every owner: the migration can move every row |
//! | `2` | a usage error (clap) |
//! | `69` | the database could not be reached or failed; run it again |
//! | `70` | the history of the store's migrations does not match this build, or another internal error |
//! | `75` | nothing failed, but some owners have no `sub` (`complete: false`): the operator decides them (keep, erase, a support procedure) and runs it again |
//! | `78` | the configuration (no file, no `database.url`) |

use std::process::ExitCode;

use clap::{ArgMatches, Args as ClapArgs, Subcommand};
use orch_core::Classify as _;
use orch_ports::StoreError;
use orch_store_postgres::PgStore;
use secrecy::ExposeSecret as _;
use serde::Serialize;

use crate::config::{self, Args, LogFormat};
use crate::migrate::refuse_service_flags;
use crate::{EX_CONFIG, EX_SOFTWARE, EX_UNAVAILABLE, logging, report};

/// `orchestrator owners ...`
#[derive(Debug, ClapArgs)]
pub struct OwnersArgs {
    #[command(subcommand)]
    pub command: OwnersCommand,
}

/// `orchestrator owners <command>`
#[derive(Debug, Subcommand)]
pub enum OwnersCommand {
    /// Report, for every relation with an `owner` column, how many rows the e-mail -> `sub` map holds,
    /// and every owner it does not hold (ANR-1523, the dry run of the owner-key migration).
    ///
    /// Reads the configuration file (ORCH_CONFIG_FILE or --config), but only database.url. Applies
    /// the store's migrations, then reads `orch_owner_report()` and `orch_owner_unmapped()`. Writes
    /// nothing. Logs go to stderr; stdout is one line of JSON. Exit 0: the map holds every owner.
    /// 75: some owners have no `sub`, decide them and run it again. 69: the database failed;
    /// 70: an internal error; 78: the configuration.
    Report,
}

/// The connections the run holds: one to migrate, one to report.
const CONNECTIONS: u32 = 2;

/// sysexits `EX_TEMPFAIL`: a temporary failure, run it again.
const EX_TEMPFAIL: u8 = 75;

/// One relation with an `owner` column, and how many of its rows the map holds.
#[derive(Debug, Serialize)]
struct Relation {
    relation: String,
    total: i64,
    mapped: i64,
    unmapped: i64,
}

/// One owner the map does not hold, and how many rows of a relation name them.
#[derive(Debug, Serialize)]
struct Unmapped {
    owner: String,
    relation: String,
    rows: i64,
}

/// What a run found: every relation, every unmapped owner, and whether the map holds them all.
#[derive(Debug, Serialize)]
struct Report {
    relations: Vec<Relation>,
    unmapped: Vec<Unmapped>,
    complete: bool,
}

/// Runs the command and returns the exit code. Usage errors exit 2 through clap.
pub async fn run_command(command: OwnersArgs, args: Args, matches: &ArgMatches) -> ExitCode {
    let OwnersArgs {
        command: OwnersCommand::Report,
    } = command;
    refuse_service_flags(matches, "owners report");

    let loaded = match config::load_database(&args) {
        Ok(loaded) => loaded,
        Err(e) => {
            report(&e);
            return ExitCode::from(EX_CONFIG);
        }
    };
    // A flag or variable wins over the file, as it does for the service.
    let format = args
        .log_format
        .as_deref()
        .map_or(loaded.log_format, |v| LogFormat::parse(Some(v)));
    logging::init_stderr(format);

    match run(loaded.connection_url().expose_secret()).await {
        Ok(found) => {
            if found.complete {
                tracing::info!(
                    relations = found.relations.len(),
                    "the map holds every owner: the owner-key migration can move every row"
                );
            } else {
                tracing::warn!(
                    relations = found.relations.len(),
                    owners = found.unmapped.len(),
                    "some owners have no sub: decide them before the owner-key migration"
                );
            }
            // after the last log line, so that the report is the last line of a log that merges both streams
            println!("{}", summary(&found));
            ExitCode::from(exit_code(&found))
        }
        Err(e) => {
            // the error's text only: the lower error is the driver's, and a connection error can
            // carry the address of the database
            eprintln!("error: {e}");
            ExitCode::from(error_exit_code(&e))
        }
    }
}

/// Connects, applies the migrations, reads the report.
async fn run(database_url: &str) -> Result<Report, StoreError> {
    let store = PgStore::connect_with(database_url, CONNECTIONS).await?;
    let outcome = async {
        store.migrate().await?;
        let found = store.owner_report().await?;
        Ok(Report {
            complete: found.is_complete(),
            relations: found
                .relations
                .into_iter()
                .map(|r| Relation {
                    relation: r.relation,
                    total: r.total,
                    mapped: r.mapped,
                    unmapped: r.unmapped,
                })
                .collect(),
            unmapped: found
                .unmapped
                .into_iter()
                .map(|u| Unmapped {
                    owner: u.owner,
                    relation: u.relation,
                    rows: u.rows,
                })
                .collect(),
        })
    }
    .await;
    store.pool().close().await;
    outcome
}

/// The exit code of a run that got to a report: `0` when the map holds every owner, `75` when it does
/// not (sysexits `EX_TEMPFAIL`, as `usage backfill` uses it): nothing failed, decide them and run it
/// again.
pub fn exit_code(found: &Report) -> u8 {
    if found.complete { 0 } else { EX_TEMPFAIL }
}

/// The exit code of a run that failed: transient (the database, the pool) is `69`, anything else
/// `70`.
pub fn error_exit_code(error: &StoreError) -> u8 {
    match error.class() {
        orch_core::ErrorClass::Transient => EX_UNAVAILABLE,
        _ => EX_SOFTWARE,
    }
}

/// The report: one JSON object on one line, for the Job's log and for a script.
pub fn summary(found: &Report) -> String {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Summary<'a> {
        complete: bool,
        relations: &'a [Relation],
        unmapped: &'a [Unmapped],
    }
    serde_json::to_string(&Summary {
        complete: found.complete,
        relations: &found.relations,
        unmapped: &found.unmapped,
    })
    .unwrap_or_else(|_| "{}".to_owned())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn report(complete: bool) -> Report {
        Report {
            relations: vec![Relation {
                relation: "threads".to_owned(),
                total: 12,
                mapped: 10,
                unmapped: 2,
            }],
            unmapped: if complete {
                Vec::new()
            } else {
                vec![Unmapped {
                    owner: "old@example.com".to_owned(),
                    relation: "threads".to_owned(),
                    rows: 2,
                }]
            },
            complete,
        }
    }

    #[test]
    fn a_complete_report_exits_zero_and_an_incomplete_one_75() {
        assert_eq!(exit_code(&report(true)), 0);
        assert_eq!(exit_code(&report(false)), 75);
    }

    #[test]
    fn the_report_is_one_json_object_with_the_counts_and_no_owner_of_a_complete_map() {
        let text = summary(&report(false));
        let value: serde_json::Value = serde_json::from_str(&text).expect("JSON");
        assert_eq!(value["complete"], serde_json::json!(false));
        assert_eq!(value["relations"][0]["relation"], "threads");
        assert_eq!(value["relations"][0]["unmapped"], 2);
        assert_eq!(value["unmapped"][0]["owner"], "old@example.com");
        assert_eq!(value["unmapped"][0]["rows"], 2);
        assert!(!summary(&report(true)).contains("old@example.com"));
    }
}
