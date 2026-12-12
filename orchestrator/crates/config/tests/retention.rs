//! `retention.*` (ADR 0094, slice R1): one age per class of data, a number of days or `forever`,
//! 90 days when the key is absent. Every refusal names the key path and quotes nothing; an inbox
//! age below the redelivery floor of an enabled webhook sender is refused and names the sender.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_config::{
    DEFAULT_RETENTION_DAYS, DEFAULT_SWEEP_INTERVAL_SECS, INBOX_REDELIVERY_FLOOR_DAYS,
    MAX_RETENTION_DAYS, RetentionAge,
};
use support::{Fake, lines, load};

const MINIMAL: &str = "\
version: 1
database:
  url: { env: DATABASE_URL }
agents:
  file: agents.yaml
";

fn env() -> Fake {
    Fake::default()
        .env("DATABASE_URL", "postgres://u:pw@db/orch")
        .env("WEBHOOK_SECRET", support::LONG)
}

fn with(retention: &str) -> String {
    format!("{MINIMAL}retention:\n{retention}")
}

/// The same, with the two webhook senders mounted.
fn with_webhooks(retention: &str) -> String {
    format!(
        "{MINIMAL}server:\n  surfaces: [agui, webhook-generic, webhook-github]\n\
         webhooks:\n  generic:\n    secrets: [{{ env: WEBHOOK_SECRET }}]\n  github:\n    secrets: [{{ env: WEBHOOK_SECRET }}]\n\
         retention:\n{retention}"
    )
}

fn only(text: &str) -> String {
    let mut found = lines(load(text, &env()));
    assert_eq!(found.len(), 1, "{found:?}");
    found.remove(0)
}

const DAYS: RetentionAge = RetentionAge::Days(90);

#[test]
fn an_unset_key_reads_ninety_days() {
    assert_eq!(DEFAULT_RETENTION_DAYS, 90);
    assert_eq!(DEFAULT_SWEEP_INTERVAL_SECS, 600);
    for text in [
        MINIMAL.to_owned(),
        format!("{MINIMAL}retention: {{}}\n"),
        with("  threads: { days: 90 }\n"),
    ] {
        let r = load(&text, &env()).unwrap().config.retention;
        assert_eq!(r.agent_journal_days, DAYS);
        assert_eq!(r.inbox_days, DAYS);
        assert_eq!(r.orphan_files_days, DAYS);
        assert_eq!(r.files_days, DAYS);
        assert_eq!(r.sweep_interval_secs, 600);
        assert_eq!(r.threads.days, 90);
    }
}

#[test]
fn every_class_has_a_key_of_its_own() {
    let r = load(
        &with(
            "  agentJournalDays: 30\n  inboxDays: 45\n  orphanFilesDays: 7\n  filesDays: 365\n  sweepIntervalSecs: 60\n",
        ),
        &env(),
    )
    .unwrap()
    .config
    .retention;
    assert_eq!(r.agent_journal_days, RetentionAge::Days(30));
    assert_eq!(r.inbox_days, RetentionAge::Days(45));
    assert_eq!(r.orphan_files_days, RetentionAge::Days(7));
    assert_eq!(r.files_days, RetentionAge::Days(365));
    assert_eq!(r.sweep_interval_secs, 60);
}

#[test]
fn forever_keeps_a_class_and_the_ends_of_the_range_are_valid() {
    let r = load(
        &with("  agentJournalDays: forever\n  inboxDays: forever\n  orphanFilesDays: 1\n  filesDays: 36500\n"),
        &env(),
    )
    .unwrap()
    .config
    .retention;
    assert_eq!(r.agent_journal_days, RetentionAge::Forever);
    assert_eq!(r.inbox_days, RetentionAge::Forever);
    assert_eq!(r.orphan_files_days, RetentionAge::Days(1));
    assert_eq!(r.files_days, RetentionAge::Days(MAX_RETENTION_DAYS));
    assert_eq!(RetentionAge::Forever.days(), None);
    assert_eq!(RetentionAge::Days(3).days(), Some(3));
}

#[test]
fn a_bad_age_is_refused_naming_its_key_and_quoting_nothing() {
    for key in [
        "agentJournalDays",
        "inboxDays",
        "orphanFilesDays",
        "filesDays",
    ] {
        for bad in [
            "0",
            "-1",
            "36501",
            "1.5",
            "never",
            "Forever",
            "\"90\"",
            "SECRETVALUE",
            "[1]",
        ] {
            let line = only(&with(&format!("  {key}: {bad}\n")));
            assert!(line.starts_with(&format!("retention.{key}: ")), "{line}");
            assert!(line.contains("forever"), "{line}");
            assert!(!line.contains("SECRETVALUE"), "{line}");
        }
    }
}

#[test]
fn the_sweep_interval_is_a_positive_number_of_seconds() {
    for bad in ["0", "-1", "86401", "1.5", "\"600\"", "forever"] {
        let line = only(&with(&format!("  sweepIntervalSecs: {bad}\n")));
        assert!(line.starts_with("retention.sweepIntervalSecs: "), "{line}");
    }
    for ok in [1, 86_400] {
        load(&with(&format!("  sweepIntervalSecs: {ok}\n")), &env()).unwrap();
    }
}

#[test]
fn a_key_that_is_not_one_of_the_classes_is_unknown() {
    // the lifecycle-rule mode of ADR 0094 (slice R7) is not built: no key stands for it yet
    let line = only(&with("  files: bucket\n"));
    assert!(line.starts_with("retention.files: "), "{line}");
}

#[test]
fn an_inbox_age_below_the_floor_is_refused_naming_the_senders() {
    assert_eq!(INBOX_REDELIVERY_FLOOR_DAYS, 7);
    let line = only(&with_webhooks("  inboxDays: 6\n"));
    assert!(line.starts_with("retention.inboxDays: "), "{line}");
    assert!(line.contains("webhook-github"), "{line}");
    assert!(line.contains("webhook-generic"), "{line}");
    assert!(line.contains("7 days"), "{line}");
}

#[test]
fn only_the_senders_the_deployment_enables_count() {
    let github_only = format!(
        "{MINIMAL}server:\n  surfaces: [agui, webhook-github]\nwebhooks:\n  github:\n    secrets: [{{ env: WEBHOOK_SECRET }}]\nretention:\n  inboxDays: 1\n"
    );
    let line = only(&github_only);
    assert!(line.contains("webhook-github"), "{line}");
    assert!(!line.contains("webhook-generic"), "{line}");
    // no webhook sender: nothing redelivers, so there is no floor
    load(&with("  inboxDays: 1\n"), &env()).unwrap();
}

#[test]
fn the_floor_itself_ninety_days_and_forever_start() {
    for ok in ["7", "90", "forever"] {
        load(&with_webhooks(&format!("  inboxDays: {ok}\n")), &env()).unwrap();
    }
    load(&with_webhooks("  threads: { days: 90 }\n"), &env()).unwrap();
}

#[test]
fn the_floor_is_about_the_inbox_alone() {
    load(
        &with_webhooks("  agentJournalDays: 1\n  filesDays: 1\n  orphanFilesDays: 1\n"),
        &env(),
    )
    .unwrap();
}
