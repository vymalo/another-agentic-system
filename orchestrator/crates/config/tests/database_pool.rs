//! `database.pool` (the owner, 2026-11-28): the pool's size, minimum, wait, idle timeout and
//! lifetime, and `database.maxConnections` as the alias of `database.pool.maxConnections`.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_config::PoolValues;
use support::{Fake, lines, load};

const HEAD: &str =
    "version: 1\nagents:\n  file: agents.yaml\ndatabase:\n  url: { env: DATABASE_URL }\n";

fn env() -> Fake {
    Fake::default().env("DATABASE_URL", "postgres://u:pw@db:5432/orch")
}

fn with(extra: &str) -> String {
    format!("{HEAD}{extra}")
}

#[test]
fn without_a_key_the_pool_is_what_it_always_was() {
    let valid = load(&with(""), &env()).unwrap();
    assert_eq!(
        valid.config.database.pool_values(),
        PoolValues {
            max_connections: 10,
            min_connections: 0,
            acquire_timeout_ms: 30_000,
            idle_timeout_ms: 0,
            max_lifetime_ms: 0,
        }
    );
    // nothing is printed that the file did not say, in the file's own form
    let shown = serde_norway::to_string(&valid.config).unwrap();
    assert!(!shown.contains("pool"), "{shown}");
}

#[test]
fn every_key_is_read() {
    let valid = load(
        &with(
            "  pool:\n    maxConnections: 20\n    minConnections: 3\n    acquireTimeoutMs: 5000\n    idleTimeoutMs: 60000\n    maxLifetimeMs: 1800000\n",
        ),
        &env(),
    )
    .unwrap();
    let v = valid.config.database.pool_values();
    assert_eq!(
        (v.max_connections, v.min_connections, v.acquire_timeout_ms),
        (20, 3, 5000)
    );
    assert_eq!((v.idle_timeout_ms, v.max_lifetime_ms), (60_000, 1_800_000));
}

#[test]
fn the_effective_configuration_names_the_pool_and_folds_the_alias_in() {
    let valid = load(&with("  maxConnections: 12\n"), &env()).unwrap();
    let shown = serde_norway::to_string(&valid.config.effective()).unwrap();
    assert!(shown.contains("pool:"), "{shown}");
    assert!(shown.contains("maxConnections: 12"), "{shown}");
    assert_eq!(shown.matches("maxConnections").count(), 1, "{shown}");
}

#[test]
fn the_alias_is_the_size_and_the_same_number_twice_is_fine() {
    let alias = load(&with("  maxConnections: 12\n"), &env()).unwrap();
    assert_eq!(alias.config.database.pool_values().max_connections, 12);
    let same = load(
        &with("  maxConnections: 12\n  pool:\n    maxConnections: 12\n"),
        &env(),
    );
    assert!(same.is_ok());
}

#[test]
fn two_different_sizes_are_refused_at_the_alias() {
    let errors = lines(load(
        &with("  maxConnections: 12\n  pool:\n    maxConnections: 14\n"),
        &env(),
    ));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0]
            .starts_with("database.maxConnections: is the alias of database.pool.maxConnections"),
        "{errors:?}"
    );
}

#[test]
fn the_bounds_are_checked_and_name_their_key() {
    for (yaml, key) in [
        (
            "  pool:\n    maxConnections: 1\n",
            "database.pool.maxConnections",
        ),
        ("  maxConnections: 1\n", "database.maxConnections"),
        (
            "  pool:\n    acquireTimeoutMs: 0\n",
            "database.pool.acquireTimeoutMs",
        ),
        (
            "  pool:\n    minConnections: -1\n",
            "database.pool.minConnections",
        ),
    ] {
        let errors = lines(load(&with(yaml), &env()));
        assert!(
            errors.iter().any(|e| e.starts_with(key)),
            "{yaml:?}: {errors:?}"
        );
    }
}

#[test]
fn a_minimum_above_the_size_is_refused_whatever_names_the_size() {
    for yaml in [
        "  pool:\n    maxConnections: 4\n    minConnections: 5\n",
        "  maxConnections: 4\n  pool:\n    minConnections: 5\n",
        // the default size is 10
        "  pool:\n    minConnections: 11\n",
    ] {
        let errors = lines(load(&with(yaml), &env()));
        assert_eq!(errors.len(), 1, "{yaml:?}: {errors:?}");
        assert!(
            errors[0].starts_with("database.pool.minConnections: must be at most"),
            "{errors:?}"
        );
    }
    assert!(
        load(
            &with("  pool:\n    maxConnections: 4\n    minConnections: 4\n"),
            &env()
        )
        .is_ok()
    );
}

#[test]
fn an_unknown_key_of_the_pool_is_refused() {
    let errors = lines(load(&with("  pool:\n    size: 4\n"), &env()));
    assert!(
        errors.iter().any(|e| e.starts_with("database.pool")),
        "{errors:?}"
    );
}
