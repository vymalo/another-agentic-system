//! The pool's knobs beyond deadpool's: the decision of which idle connection goes is pure; the
//! task that keeps a minimum, an idle timeout and a lifetime runs against a server, so those tests
//! are skipped unless `ORCH_TEST_DATABASE_URL` is set.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Duration;

use orch_pg_connect::{ConnectionTasks, PgOptions, PoolSettings};

const S: Duration = Duration::from_secs(1);

fn settings() -> PoolSettings {
    PoolSettings::new(4, Duration::from_secs(5))
}

#[test]
fn the_default_settings_need_no_task() {
    assert!(!settings().needs_keeper());
    let mut spare = 4;
    assert!(!settings().evicts(S * 1000, S * 1000, &mut spare));
    assert_eq!(spare, 4);
}

#[test]
fn any_of_the_three_extra_knobs_needs_the_task() {
    for s in [
        PoolSettings {
            min_idle: 1,
            ..settings()
        },
        PoolSettings {
            idle_timeout: Some(S),
            ..settings()
        },
        PoolSettings {
            max_lifetime: Some(S),
            ..settings()
        },
    ] {
        assert!(s.needs_keeper());
    }
}

#[test]
fn an_idle_connection_goes_only_while_the_minimum_is_kept() {
    let s = PoolSettings {
        idle_timeout: Some(S * 10),
        min_idle: 2,
        ..settings()
    };
    // four connections, a minimum of two: two may go for being idle
    let mut spare = 4_usize.saturating_sub(s.min_idle);
    assert!(!s.evicts(S, S * 9, &mut spare), "not idle long enough");
    assert!(s.evicts(S, S * 10, &mut spare));
    assert!(s.evicts(S, S * 11, &mut spare));
    assert!(!s.evicts(S, S * 99, &mut spare), "the minimum is kept");
    assert_eq!(spare, 0);
}

#[test]
fn a_connection_past_its_lifetime_goes_whatever_the_minimum() {
    let s = PoolSettings {
        max_lifetime: Some(S * 60),
        min_idle: 4,
        ..settings()
    };
    let mut spare = 0;
    assert!(!s.evicts(S * 59, S, &mut spare));
    assert!(s.evicts(S * 60, S, &mut spare));
}

#[test]
fn the_interval_follows_the_shorter_knob_within_bounds() {
    let mut s = settings();
    assert_eq!(s.keeper_interval(), Duration::from_secs(30));
    s.idle_timeout = Some(S * 40);
    assert_eq!(s.keeper_interval(), S * 10);
    s.max_lifetime = Some(S);
    assert_eq!(s.keeper_interval(), Duration::from_millis(250));
    s.max_lifetime = Some(Duration::from_millis(10));
    assert_eq!(s.keeper_interval(), Duration::from_millis(100));
    s.idle_timeout = Some(S * 3600);
    s.max_lifetime = None;
    assert_eq!(s.keeper_interval(), Duration::from_secs(30));
    s.keeper_interval = Some(S);
    assert_eq!(s.keeper_interval(), S);
}

#[test]
fn the_pool_is_built_with_the_values() {
    let options: PgOptions = "postgres://u:p@localhost/db?sslmode=disable"
        .parse()
        .unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let s = PoolSettings {
            max_size: 7,
            acquire_timeout: Duration::from_millis(1234),
            ..settings()
        };
        let pool = options.pool_with(&s, &ConnectionTasks::default()).unwrap();
        assert_eq!(pool.status().max_size, 7);
        let t = pool.timeouts();
        let ms = Some(Duration::from_millis(1234));
        assert_eq!((t.wait, t.create, t.recycle), (ms, ms, ms));
    });
}

#[test]
fn a_pool_with_a_keeper_needs_a_runtime() {
    let options: PgOptions = "postgres://u:p@localhost/db?sslmode=disable"
        .parse()
        .unwrap();
    let s = PoolSettings {
        idle_timeout: Some(S),
        ..settings()
    };
    let err = options
        .pool_with(&s, &ConnectionTasks::default())
        .unwrap_err();
    assert!(err.to_string().contains("runtime"), "{err}");
}

fn url() -> Option<PgOptions> {
    let Ok(url) = std::env::var("ORCH_TEST_DATABASE_URL") else {
        eprintln!("skipped: ORCH_TEST_DATABASE_URL unset");
        return None;
    };
    Some(url.parse().unwrap())
}

async fn until(what: &str, mut ok: impl FnMut() -> bool) {
    for _ in 0..200 {
        if ok() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("never: {what}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_minimum_is_opened_and_kept_and_idle_connections_above_it_go() {
    let Some(options) = url() else { return };
    let s = PoolSettings {
        min_idle: 2,
        idle_timeout: Some(Duration::from_millis(300)),
        keeper_interval: Some(Duration::from_millis(100)),
        ..PoolSettings::new(4, Duration::from_secs(5))
    };
    let pool = options.pool_with(&s, &ConnectionTasks::default()).unwrap();
    until("the minimum is opened", || pool.status().size == 2).await;
    // four in use at once, then idle: two go, two stay
    let held: Vec<_> = futures_util_join(&pool, 4).await;
    assert_eq!(pool.status().size, 4);
    drop(held);
    until("the idle ones above the minimum close", || {
        pool.status().size == 2
    })
    .await;
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(pool.status().size, 2, "the minimum stays");
    pool.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connection_past_its_lifetime_is_replaced() {
    let Some(options) = url() else { return };
    let s = PoolSettings {
        min_idle: 1,
        max_lifetime: Some(Duration::from_millis(400)),
        keeper_interval: Some(Duration::from_millis(100)),
        ..PoolSettings::new(2, Duration::from_secs(5))
    };
    let pool = options.pool_with(&s, &ConnectionTasks::default()).unwrap();
    let pid = |pool: deadpool_postgres::Pool| async move {
        let c = pool.get().await.unwrap();
        let row = c.query_one("SELECT pg_backend_pid()", &[]).await.unwrap();
        row.get::<_, i32>(0)
    };
    until("opened", || pool.status().size == 1).await;
    let first = pid(pool.clone()).await;
    tokio::time::sleep(Duration::from_millis(900)).await;
    let second = pid(pool.clone()).await;
    assert_ne!(first, second, "the old connection was replaced");
    pool.close();
}

async fn futures_util_join(
    pool: &deadpool_postgres::Pool,
    n: usize,
) -> Vec<deadpool_postgres::Object> {
    let mut set = tokio::task::JoinSet::new();
    for _ in 0..n {
        let pool = pool.clone();
        set.spawn(async move { pool.get().await.unwrap() });
    }
    let mut out = Vec::new();
    while let Some(o) = set.join_next().await {
        out.push(o.unwrap());
    }
    out
}
