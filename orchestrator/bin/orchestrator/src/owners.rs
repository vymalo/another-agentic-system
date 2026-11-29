//! The subcommands `orchestrator owners report` and `orchestrator owners migrate` (ANR-1523 and
//! ANR-1524): the dry run of the owner-key migration (ANR-1517, ANR-Q181 *"Migrate to sub"*) and the
//! move itself.
//!
//! `report` prints, for every relation of the schema with an `owner` column, how many of its rows
//! `owner_sub_map` (migration `0041`) holds, and every owner it does not hold. `migrate` moves every
//! mapped owner to its `sub` through `orch_owner_move()` (migration `0042`), in one transaction; it
//! refuses (exit `75`) while an owner has no `sub`, unless `--allow-unmapped` says the operator has
//! decided those rows. `migrate --revert` moves every `sub` back to its e-mail, and is refused when
//! one `sub` has more than one e-mail in the map (a revert cannot say which row was whose).
//!
//! Both load **the database of the configuration file and nothing else** ([`crate::config::load_database`]):
//! no agents file, no thread-tools key, no model key is read. They apply the store's migrations (so
//! a database that has not run the service yet has the tables and the functions), then read or move.
//! The logs go to **stderr** so that stdout is the report: one line of JSON.
//!
//! Exit codes (sysexits.h values):
//!
//! | Code | Meaning |
//! |---|---|
//! | `0` | the report is complete, or the move (or its revert) ran |
//! | `2` | a usage error (clap) |
//! | `69` | the database could not be reached or failed; run it again |
//! | `70` | the history of the store's migrations does not match this build, the revert met an ambiguous map, or another internal error |
//! | `75` | nothing failed, but some owners have no `sub` (`complete: false`): the operator decides them (keep, erase, a support procedure) and runs it again, or `--allow-unmapped` |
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
    /// Move every mapped owner to the identity provider's `sub` (ANR-1524), or back with --revert.
    ///
    /// Reads only database.url, applies the store's migrations, then runs `orch_owner_move()` (or
    /// `orch_owner_revert()`) in one transaction: a failure moves nothing, and a second run moves
    /// nothing. A row whose owner is not in the map is left as it is; while any owner has no `sub`
    /// the command refuses (exit 75) unless --allow-unmapped says the operator has decided those
    /// rows. The revert is refused when one `sub` has more than one e-mail in the map.
    Migrate(MigrateArgs),
}

/// `orchestrator owners migrate ...`
#[derive(Debug, Clone, ClapArgs)]
pub struct MigrateArgs {
    /// Move every `sub` back to its e-mail instead (the map is read the other way).
    #[arg(long)]
    pub revert: bool,
    /// Move the mapped rows even though some owners have no `sub` (they are left as they are).
    #[arg(long)]
    pub allow_unmapped: bool,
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

/// What a report found: every relation, every unmapped owner, and whether the map holds them all.
#[derive(Debug, Serialize)]
pub(crate) struct Report {
    relations: Vec<Relation>,
    unmapped: Vec<Unmapped>,
    complete: bool,
}

/// One relation the move (or its revert) went through, and how many of its rows it moved.
#[derive(Debug, Serialize)]
struct Moved {
    relation: String,
    moved: i64,
}

/// What a move did, and (for a move) the owners it left as they were.
#[derive(Debug, Serialize)]
pub(crate) struct MoveReport {
    reverted: bool,
    moved: Vec<Moved>,
    total: i64,
    left: Vec<Unmapped>,
}

/// What a `migrate` run did: a move, or a refusal that prints the report.
enum MoveOutcome {
    Moved(MoveReport),
    Refused(Report),
}

/// Runs the command and returns the exit code. Usage errors exit 2 through clap.
pub async fn run_command(command: OwnersArgs, args: Args, matches: &ArgMatches) -> ExitCode {
    let command = command.command;
    refuse_service_flags(
        matches,
        match &command {
            OwnersCommand::Report => "owners report",
            OwnersCommand::Migrate(_) => "owners migrate",
        },
    );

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
    logging::init_stderr(format, None);
    let url = loaded.connection_url().expose_secret();

    match command {
        OwnersCommand::Report => match run_report(url).await {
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
                ExitCode::from(report_exit_code(&found))
            }
            Err(e) => failed(&e),
        },
        OwnersCommand::Migrate(args) => match run_migrate(url, &args).await {
            Ok(MoveOutcome::Moved(moved)) => {
                tracing::info!(
                    reverted = moved.reverted,
                    total = moved.total,
                    "the owner-key move ran"
                );
                println!("{}", move_summary(&moved));
                ExitCode::from(0)
            }
            Ok(MoveOutcome::Refused(found)) => {
                tracing::warn!(
                    owners = found.unmapped.len(),
                    "some owners have no sub: nothing was moved, decide them or pass --allow-unmapped"
                );
                println!("{}", summary(&found));
                ExitCode::from(EX_TEMPFAIL)
            }
            Err(e) => failed(&e),
        },
    }
}

/// Prints a failure and gives its exit code: the error's text only (the lower error is the driver's,
/// and a connection error can carry the address of the database).
fn failed(error: &StoreError) -> ExitCode {
    eprintln!("error: {error}");
    ExitCode::from(error_exit_code(error))
}

/// Connects, applies the migrations, reads the report.
async fn run_report(database_url: &str) -> Result<Report, StoreError> {
    let store = PgStore::connect_with(database_url, CONNECTIONS).await?;
    let outcome = async {
        store.migrate().await?;
        let found = store.owner_report().await?;
        Ok(report_of(found))
    }
    .await;
    store.pool().close().await;
    outcome
}

/// Connects, applies the migrations, then moves (or reverts) in one statement, or refuses while an
/// owner has no `sub` and `--allow-unmapped` is not given.
async fn run_migrate(database_url: &str, args: &MigrateArgs) -> Result<MoveOutcome, StoreError> {
    let store = PgStore::connect_with(database_url, CONNECTIONS).await?;
    let outcome = async {
        store.migrate().await?;
        if args.revert {
            let moved = store.owner_revert().await?;
            return Ok(MoveOutcome::Moved(MoveReport {
                reverted: true,
                total: total(&moved),
                moved: moved_of(moved),
                left: Vec::new(),
            }));
        }
        let found = store.owner_report().await?;
        if !found.is_complete() && !args.allow_unmapped {
            return Ok(MoveOutcome::Refused(report_of(found)));
        }
        let moved = store.owner_move().await?;
        Ok(MoveOutcome::Moved(MoveReport {
            reverted: false,
            total: total(&moved),
            moved: moved_of(moved),
            left: unmapped_of(found.unmapped),
        }))
    }
    .await;
    store.pool().close().await;
    outcome
}

/// The report of a dry run, as the JSON prints it.
fn report_of(found: orch_store_postgres::OwnerReport) -> Report {
    Report {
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
        unmapped: unmapped_of(found.unmapped),
    }
}

/// The owners a report left as they were.
fn unmapped_of(found: Vec<orch_store_postgres::OwnerUnmapped>) -> Vec<Unmapped> {
    found
        .into_iter()
        .map(|u| Unmapped {
            owner: u.owner,
            relation: u.relation,
            rows: u.rows,
        })
        .collect()
}

/// The relations a move went through, as the JSON prints them.
fn moved_of(moved: Vec<orch_store_postgres::OwnerMove>) -> Vec<Moved> {
    moved
        .into_iter()
        .map(|m| Moved {
            relation: m.relation,
            moved: m.moved,
        })
        .collect()
}

/// How many rows a move (or its revert) moved in all.
fn total(moved: &[orch_store_postgres::OwnerMove]) -> i64 {
    moved.iter().map(|m| m.moved).sum()
}

/// The exit code of a report: `0` when the map holds every owner, `75` when it does not (sysexits
/// `EX_TEMPFAIL`, as `usage backfill` uses it): nothing failed, decide them and run it again.
pub fn report_exit_code(found: &Report) -> u8 {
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

/// The move: one JSON object on one line.
pub fn move_summary(moved: &MoveReport) -> String {
    serde_json::to_string(moved).unwrap_or_else(|_| "{}".to_owned())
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
        assert_eq!(report_exit_code(&report(true)), 0);
        assert_eq!(report_exit_code(&report(false)), 75);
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

    #[test]
    fn the_move_is_one_json_object_with_the_total_and_what_was_left() {
        let moved = MoveReport {
            reverted: false,
            moved: vec![Moved {
                relation: "threads".to_owned(),
                moved: 10,
            }],
            total: 10,
            left: report(false).unmapped,
        };
        let value: serde_json::Value = serde_json::from_str(&move_summary(&moved)).expect("JSON");
        assert_eq!(value["reverted"], serde_json::json!(false));
        assert_eq!(value["total"], 10);
        assert_eq!(value["moved"][0]["relation"], "threads");
        assert_eq!(value["left"][0]["owner"], "old@example.com");
    }
}
