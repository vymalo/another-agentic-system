//! `PersonFiles` conformance cases: what the routes and the model gateway rely on from any store of
//! a person's files, stated once and run against the in-memory store, the directory store and the
//! S3 store.
//!
//! An implementation supplies a fresh, isolated store (`async fn() -> Option<S>`; `None` skips the
//! suite, as for a bucket nobody gave the test). Each case is `async fn(store)` and gives up after
//! 60 seconds. A case uses an account and thread ids of its own, so a store shared by the tests of
//! one run (a bucket) is never confused by the case beside it.
//!
//! What is deliberately not asserted: where or how the bytes are kept, and the wording of any
//! error. That a stored object which no longer hashes to its key is `Corrupt` is the adapter's own
//! test: the port gives a case no way to damage a file.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use orch_core::{Classify, ErrorClass, ThreadId};
use uuid::Uuid;

use crate::{AccountSegment, ArtifactError, ArtifactMeta, FileId, PersonFileKey, PersonFiles};

/// How long a case may take before it fails.
const CASE_TIMEOUT: Duration = Duration::from_secs(60);

async fn within<T>(f: impl Future<Output = T>) -> T {
    tokio::time::timeout(CASE_TIMEOUT, f)
        .await
        .expect("the case took too long")
}

/// A thread no other case uses.
fn thread() -> ThreadId {
    ThreadId(Uuid::now_v7())
}

/// An account no other case uses.
fn account() -> AccountSegment {
    AccountSegment::of(&format!("conformance-{}", Uuid::now_v7()))
}

/// `len` bytes that are not repeating, so a store that drops, repeats or reorders a piece does not
/// give the same hash back.
fn noise(len: usize, seed: u64) -> Vec<u8> {
    let mut x = seed * 2 + 1;
    (0..len)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x.to_le_bytes()[3]
        })
        .collect()
}

/// A file: its bytes, its meta and its key for `account` in `thread`.
fn file(
    account: &AccountSegment,
    thread: ThreadId,
    bytes: Vec<u8>,
    media_type: &str,
    filename: Option<&str>,
) -> (PersonFileKey, ArtifactMeta, Bytes) {
    let meta = ArtifactMeta::of(media_type, filename.map(str::to_owned), &bytes);
    let key = PersonFileKey::new(account.clone(), FileId::new(thread, meta.sha256));
    (key, meta, Bytes::from(bytes))
}

async fn kept<S: PersonFiles>(store: &S, key: &PersonFileKey) -> (ArtifactMeta, Bytes) {
    store
        .get(key, u64::MAX)
        .await
        .expect("get does not fail")
        .expect("the file is kept")
}

async fn absent<S: PersonFiles>(store: &S, key: &PersonFileKey) -> bool {
    store.head(key).await.expect("head").is_none()
        && store.get(key, u64::MAX).await.expect("get").is_none()
}

/// What was put is what comes back: the same meta and the same bytes.
pub async fn put_then_get_round_trips<S: PersonFiles>(store: S) {
    within(async {
        let (key, meta, bytes) = file(
            &account(),
            thread(),
            noise(100_000, 1),
            "image/png",
            Some("chart.png"),
        );
        store.put(&key, bytes.clone(), &meta).await.expect("put");
        let (got, body) = kept(&store, &key).await;
        assert_eq!(got, meta);
        assert_eq!(body, bytes);
        assert_eq!(store.head(&key).await.expect("head"), Some(meta));
    })
    .await;
}

/// A file of no bytes is a file.
pub async fn an_empty_file_round_trips<S: PersonFiles>(store: S) {
    within(async {
        let (key, meta, bytes) = file(&account(), thread(), Vec::new(), "text/plain", None);
        store.put(&key, bytes, &meta).await.expect("put");
        let (got, body) = kept(&store, &key).await;
        assert_eq!(got.size, 0);
        assert!(body.is_empty());
    })
    .await;
}

/// The meta comes back whole: the media type as given, the size, the hash, and a file name with
/// spaces, quotes and other scripts; a file with no name has none.
pub async fn the_meta_is_kept_whole<S: PersonFiles>(store: S) {
    within(async {
        let acct = account();
        for (n, name) in [
            Some("plain.txt"),
            Some("with space \"and quotes\" ü 文件.md"),
            None,
        ]
        .into_iter()
        .enumerate()
        {
            let (key, meta, bytes) = file(
                &acct,
                thread(),
                noise(64, 10 + n as u64),
                "text/markdown",
                name,
            );
            store.put(&key, bytes, &meta).await.expect("put");
            let (got, _) = kept(&store, &key).await;
            assert_eq!(got.media_type, "text/markdown");
            assert_eq!(got.filename.as_deref(), name);
            assert_eq!(got.sha256, meta.sha256);
            assert_eq!(got.size, 64);
        }
    })
    .await;
}

/// Nothing is there until it is put: a missing key is `None` for `head` and for `get`.
pub async fn a_missing_key_is_none<S: PersonFiles>(store: S) {
    within(async {
        let (key, ..) = file(&account(), thread(), noise(10, 2), "text/plain", None);
        assert!(absent(&store, &key).await);
    })
    .await;
}

/// Putting what is already there succeeds and changes nothing.
pub async fn putting_twice_is_the_same_as_once<S: PersonFiles>(store: S) {
    within(async {
        let (key, meta, bytes) = file(
            &account(),
            thread(),
            noise(5_000, 3),
            "application/pdf",
            Some("a.pdf"),
        );
        store
            .put(&key, bytes.clone(), &meta)
            .await
            .expect("first put");
        store
            .put(&key, bytes.clone(), &meta)
            .await
            .expect("second put");
        let (got, body) = kept(&store, &key).await;
        assert_eq!(got.sha256, meta.sha256);
        assert_eq!(body, bytes);
    })
    .await;
}

/// A file larger than the caller's `max` is refused as `Invalid` and none of it is returned; a
/// file of exactly `max` is returned.
pub async fn a_read_past_max_is_invalid<S: PersonFiles>(store: S) {
    within(async {
        let (key, meta, bytes) = file(&account(), thread(), noise(1_000, 4), "text/plain", None);
        store.put(&key, bytes.clone(), &meta).await.expect("put");
        let err = store.get(&key, 999).await.expect_err("one byte too many");
        assert_eq!(err.class(), ErrorClass::Invalid, "{err}");
        let (_, body) = store.get(&key, 1_000).await.expect("get").expect("kept");
        assert_eq!(body, bytes);
    })
    .await;
}

/// Bytes that are not the key's hash, a meta that does not describe the bytes, and a name that is
/// not plain text are refused as `Invalid`, and nothing is kept.
pub async fn bytes_that_are_not_the_id_are_refused<S: PersonFiles>(store: S) {
    within(async {
        let acct = account();
        let (key, meta, bytes) = file(&acct, thread(), noise(500, 5), "image/png", None);
        let other = Bytes::from(noise(500, 6));
        let err = store
            .put(&key, other, &meta)
            .await
            .expect_err("other bytes");
        assert_eq!(err.class(), ErrorClass::Invalid, "{err}");
        assert!(absent(&store, &key).await, "nothing is kept");

        let mut short = meta.clone();
        short.size = 499;
        let err = store
            .put(&key, bytes.clone(), &short)
            .await
            .expect_err("wrong size");
        assert_eq!(err.class(), ErrorClass::Invalid, "{err}");

        let mut named = meta.clone();
        named.filename = Some("bad\nname".to_owned());
        let err = store
            .put(&key, bytes.clone(), &named)
            .await
            .expect_err("control character");
        assert_eq!(err.class(), ErrorClass::Invalid, "{err}");

        // the key of other content
        let (wrong, ..) = file(&acct, thread(), noise(500, 7), "image/png", None);
        let err = store
            .put(&wrong, bytes, &meta)
            .await
            .expect_err("another key");
        assert_eq!(err.class(), ErrorClass::Invalid, "{err}");
        assert!(absent(&store, &wrong).await);
    })
    .await;
}

/// An account never reads, replaces or removes another account's file: the same thread and the
/// same content under two accounts are two files.
pub async fn accounts_do_not_share_a_file<S: PersonFiles>(store: S) {
    within(async {
        let (a, b) = (account(), account());
        let t = thread();
        let (key_a, meta, bytes) = file(&a, t, noise(2_000, 8), "image/png", Some("a.png"));
        let key_b = PersonFileKey::new(b.clone(), *key_a.id());
        store
            .put(&key_a, bytes.clone(), &meta)
            .await
            .expect("put a");
        assert!(absent(&store, &key_b).await, "b sees nothing of a's file");
        assert_eq!(
            store
                .copy(&key_b, thread())
                .await
                .expect_err("copy")
                .class(),
            ErrorClass::NotFound
        );

        store
            .put(&key_b, bytes.clone(), &meta)
            .await
            .expect("put b");
        store.delete(&key_b).await.expect("delete b");
        assert!(absent(&store, &key_b).await);
        let (got, body) = kept(&store, &key_a).await;
        assert_eq!(got, meta);
        assert_eq!(body, bytes);

        store.put(&key_b, bytes, &meta).await.expect("put b again");
        assert_eq!(store.delete_thread(&b, t).await.expect("delete thread"), 1);
        assert_eq!(store.delete_account(&b).await.expect("delete account"), 0);
        kept(&store, &key_a).await;
    })
    .await;
}

/// A file of one thread is not a file of another, though the content is the same.
pub async fn threads_do_not_share_a_file<S: PersonFiles>(store: S) {
    within(async {
        let acct = account();
        let (key_1, meta, bytes) = file(&acct, thread(), noise(300, 9), "text/plain", None);
        let key_2 = key_1.in_thread(thread());
        store.put(&key_1, bytes, &meta).await.expect("put");
        assert!(absent(&store, &key_2).await);
    })
    .await;
}

/// `delete` removes that file and no other; removing what is not there succeeds.
pub async fn delete_removes_the_file_and_only_that_file<S: PersonFiles>(store: S) {
    within(async {
        let (acct, t) = (account(), thread());
        let (gone, meta1, bytes1) = file(&acct, t, noise(100, 21), "text/plain", None);
        let (stays, meta2, bytes2) = file(&acct, t, noise(100, 22), "text/plain", None);
        store.put(&gone, bytes1, &meta1).await.expect("put");
        store.put(&stays, bytes2, &meta2).await.expect("put");
        store.delete(&gone).await.expect("delete");
        assert!(absent(&store, &gone).await);
        kept(&store, &stays).await;
        store
            .delete(&gone)
            .await
            .expect("deleting what is gone succeeds");
    })
    .await;
}

/// `delete_thread` removes every file of the account's thread and no other: not another thread's,
/// not another account's in the same thread. It says how many, and removing twice removes none.
pub async fn delete_thread_removes_every_file_of_the_thread_and_no_other<S: PersonFiles>(store: S) {
    within(async {
        let (a, other_account) = (account(), account());
        let (t, other_thread) = (thread(), thread());
        let mut mine = Vec::new();
        for seed in 30..35 {
            let (key, meta, bytes) = file(&a, t, noise(200, seed), "text/plain", None);
            store.put(&key, bytes, &meta).await.expect("put");
            mine.push(key);
        }
        let (elsewhere, m1, b1) = file(&a, other_thread, noise(200, 40), "text/plain", None);
        let (theirs, m2, b2) = file(&other_account, t, noise(200, 41), "text/plain", None);
        store.put(&elsewhere, b1, &m1).await.expect("put");
        store.put(&theirs, b2, &m2).await.expect("put");

        assert_eq!(store.delete_thread(&a, t).await.expect("delete thread"), 5);
        for key in &mine {
            assert!(absent(&store, key).await);
        }
        kept(&store, &elsewhere).await;
        kept(&store, &theirs).await;
        assert_eq!(store.delete_thread(&a, t).await.expect("again"), 0);
    })
    .await;
}

/// `delete_account` removes every file of the account, in every thread, and no other account's.
pub async fn delete_account_removes_every_file_of_the_account_and_no_other<S: PersonFiles>(
    store: S,
) {
    within(async {
        let (a, b) = (account(), account());
        let mut mine = Vec::new();
        for seed in 50..53 {
            let (key, meta, bytes) = file(&a, thread(), noise(150, seed), "text/plain", None);
            store.put(&key, bytes, &meta).await.expect("put");
            mine.push(key);
        }
        let (theirs, meta, bytes) = file(&b, thread(), noise(150, 60), "text/plain", None);
        store.put(&theirs, bytes, &meta).await.expect("put");

        assert_eq!(store.delete_account(&a).await.expect("delete account"), 3);
        for key in &mine {
            assert!(absent(&store, key).await);
        }
        kept(&store, &theirs).await;
        assert_eq!(store.delete_account(&a).await.expect("again"), 0);
    })
    .await;
}

/// A copy is a file of its own, in the other thread and of the same account, with the same meta:
/// removing the original leaves it.
pub async fn a_copy_is_a_file_of_its_own<S: PersonFiles>(store: S) {
    within(async {
        let acct = account();
        let (from, meta, bytes) = file(
            &acct,
            thread(),
            noise(4_000, 70),
            "image/webp",
            Some("w.webp"),
        );
        let to_thread = thread();
        store.put(&from, bytes.clone(), &meta).await.expect("put");
        store.copy(&from, to_thread).await.expect("copy");
        let to = from.in_thread(to_thread);
        let (got, body) = kept(&store, &to).await;
        assert_eq!(got, meta);
        assert_eq!(body, bytes);
        store.delete(&from).await.expect("delete the original");
        let (got, body) = kept(&store, &to).await;
        assert_eq!(got, meta);
        assert_eq!(body, bytes);
    })
    .await;
}

/// Copying twice is copying once.
pub async fn copying_twice_is_the_same_as_once<S: PersonFiles>(store: S) {
    within(async {
        let (from, meta, bytes) = file(&account(), thread(), noise(900, 71), "text/csv", None);
        let to_thread = thread();
        store.put(&from, bytes.clone(), &meta).await.expect("put");
        store.copy(&from, to_thread).await.expect("copy");
        store.copy(&from, to_thread).await.expect("copy again");
        let (_, body) = kept(&store, &from.in_thread(to_thread)).await;
        assert_eq!(body, bytes);
    })
    .await;
}

/// Copying a file that is not there is `NotFound`, and nothing appears at the target.
pub async fn copying_a_missing_file_is_not_found<S: PersonFiles>(store: S) {
    within(async {
        let (from, ..) = file(&account(), thread(), noise(20, 72), "text/plain", None);
        let to_thread = thread();
        let err = store
            .copy(&from, to_thread)
            .await
            .expect_err("nothing to copy");
        assert!(matches!(err, ArtifactError::NotFound), "{err}");
        assert!(absent(&store, &from.in_thread(to_thread)).await);
    })
    .await;
}

/// Concurrent puts of one key all succeed and leave one whole file.
pub async fn concurrent_puts_of_one_key_leave_one_whole_file<S: PersonFiles>(store: S) {
    within(async {
        let store = Arc::new(store);
        let (key, meta, bytes) = file(
            &account(),
            thread(),
            noise(200_000, 80),
            "image/jpeg",
            Some("j.jpg"),
        );
        let tasks: Vec<_> = (0..8)
            .map(|_| {
                let (store, key, meta, bytes) =
                    (store.clone(), key.clone(), meta.clone(), bytes.clone());
                tokio::spawn(async move { store.put(&key, bytes, &meta).await })
            })
            .collect();
        for task in tasks {
            task.await.expect("task").expect("put");
        }
        let (got, body) = kept(&*store, &key).await;
        assert_eq!(got.sha256, meta.sha256);
        assert_eq!(body, bytes);
    })
    .await;
}

/// `account_bytes` sums the sizes of the account's files in every thread, counts a copy in the thread it was copied
/// to, reads `0` for an account with no file, never counts another account's files, and falls when a file goes.
pub async fn account_bytes_sums_the_accounts_files_and_no_others<S: PersonFiles>(store: S) {
    within(async {
        let (alice, bob, nobody) = (account(), account(), account());
        assert_eq!(store.account_bytes(&nobody).await.expect("none"), 0);
        let (one, meta_one, bytes_one) =
            file(&alice, thread(), noise(1_000, 90), "text/plain", None);
        let (two, meta_two, bytes_two) = file(&alice, thread(), noise(250, 91), "text/plain", None);
        let (other, meta_other, bytes_other) =
            file(&bob, thread(), noise(9_000, 92), "text/plain", None);
        store.put(&one, bytes_one, &meta_one).await.expect("put");
        store
            .put(&two, bytes_two.clone(), &meta_two)
            .await
            .expect("put");
        store
            .put(&other, bytes_other, &meta_other)
            .await
            .expect("put");
        // the same bytes put twice are one file
        store.put(&two, bytes_two, &meta_two).await.expect("again");
        assert_eq!(store.account_bytes(&alice).await.expect("alice"), 1_250);
        assert_eq!(store.account_bytes(&bob).await.expect("bob"), 9_000);
        assert_eq!(store.account_bytes(&nobody).await.expect("none"), 0);
        // a copy is a file of its own in the thread it was copied to
        store.copy(&one, thread()).await.expect("copy");
        assert_eq!(store.account_bytes(&alice).await.expect("alice"), 2_250);
        store.delete(&two).await.expect("delete");
        assert_eq!(store.account_bytes(&alice).await.expect("alice"), 2_000);
        store.delete_account(&alice).await.expect("erase");
        assert_eq!(store.account_bytes(&alice).await.expect("alice"), 0);
        assert_eq!(store.account_bytes(&bob).await.expect("bob"), 9_000);
    })
    .await;
}

/// A listing of an account names each of its files once, in key order, with its size and a time, a copy in the thread it
/// was copied to, and never another account's; with a thread it names that thread's alone.
pub async fn a_listing_of_an_account_names_its_files_and_no_others<S: PersonFiles>(store: S) {
    within(async {
        let (alice, bob, nobody) = (account(), account(), account());
        let before = jiff::Timestamp::now() - jiff::SignedDuration::from_mins(10);
        let (here, there) = (thread(), thread());
        let mut keys = Vec::new();
        for (owner, at, len, seed) in [
            (&alice, here, 10, 121),
            (&alice, here, 20, 122),
            (&alice, there, 30, 123),
            (&bob, here, 40, 124),
        ] {
            let (key, meta, bytes) = file(owner, at, noise(len, seed), "text/plain", None);
            store.put(&key, bytes, &meta).await.expect("put");
            keys.push((key, len as u64));
        }
        let copied = thread();
        store.copy(&keys[0].0, copied).await.expect("copy");
        keys.push((keys[0].0.in_thread(copied), 10));
        keys.sort();

        let of = |account: &AccountSegment, thread: Option<ThreadId>| {
            let wanted = |key: &PersonFileKey| {
                key.account() == account && thread.is_none_or(|thread| key.thread() == thread)
            };
            keys.iter()
                .filter(|(key, _)| wanted(key))
                .cloned()
                .collect::<Vec<_>>()
        };
        for (owner, at) in [
            (&alice, None),
            (&alice, Some(here)),
            (&alice, Some(thread())),
            (&bob, None),
            (&bob, Some(there)),
            (&nobody, None),
        ] {
            let listed = store.list_account(owner, at).await.expect("a listing");
            assert!(
                listed
                    .iter()
                    .all(|file| file.kept_at.is_some_and(|at| at > before)),
                "each says when it was kept"
            );
            let listed: Vec<_> = listed.into_iter().map(|f| (f.key, f.size)).collect();
            assert_eq!(listed, of(owner, at));
        }
    })
    .await;
}

/// A file that is the newer version of another says which, and a copy of it says so too.
pub async fn a_newer_version_names_the_file_it_replaces<S: PersonFiles>(store: S) {
    within(async {
        let (key, meta, bytes) = file(&account(), thread(), noise(70, 131), "text/plain", None);
        let meta = meta.replacing(Some([7; 32]));
        // put before as a file of its own: the meta of the last put counts
        let own = meta.clone().replacing(None);
        store.put(&key, bytes.clone(), &own).await.expect("put");
        store.put(&key, bytes, &meta).await.expect("put");
        let to = thread();
        store.copy(&key, to).await.expect("copy");
        for key in [key.clone(), key.in_thread(to)] {
            let got = store.head(&key).await.expect("head").expect("kept");
            assert_eq!(got.replaces, Some([7; 32]));
            assert_eq!(kept(&store, &key).await.0, meta);
        }
    })
    .await;
}

/// Every file of `accounts` the store lists as kept before `before`, read in pages of `page`.
async fn listed<S: PersonFiles>(
    store: &S,
    before: jiff::Timestamp,
    accounts: &[&AccountSegment],
    page: u32,
) -> Vec<PersonFileKey> {
    let mut all = Vec::new();
    let mut after = None;
    loop {
        let got = store
            .list_older(before, after.as_ref(), page)
            .await
            .expect("a listing");
        assert!(got.len() <= page as usize, "a page is at most the limit");
        let Some(last) = got.last() else { break };
        after = Some(last.clone());
        all.extend(
            got.into_iter()
                .filter(|key| accounts.contains(&key.account())),
        );
    }
    all
}

/// A listing by age names the files of every account kept before a time, once each and in key order, whatever the page.
pub async fn a_listing_by_age_names_the_old_files_of_every_account<S: PersonFiles>(store: S) {
    within(async {
        let (alice, bob) = (account(), account());
        let mut keys = Vec::new();
        for (owner, seed) in [(&alice, 101), (&alice, 102), (&bob, 103)] {
            let (key, meta, bytes) = file(owner, thread(), noise(90, seed), "text/plain", None);
            store.put(&key, bytes, &meta).await.expect("put");
            keys.push(key);
        }
        keys.sort();
        let now = jiff::Timestamp::now();
        let hour = jiff::SignedDuration::from_hours(1);
        for page in [2, 100] {
            let found = listed(&store, now + hour, &[&alice, &bob], page).await;
            assert_eq!(found, keys);
        }
        let young = listed(&store, now - hour, &[&alice, &bob], 100).await;
        assert!(young.is_empty(), "none was kept an hour ago");
    })
    .await;
}

/// A put of a file that is there starts its age again.
pub async fn a_put_again_starts_the_age_again<S: PersonFiles>(store: S) {
    within(async {
        let alice = account();
        let (key, meta, bytes) = file(&alice, thread(), noise(90, 111), "text/plain", None);
        store.put(&key, bytes.clone(), &meta).await.expect("put");
        // A bucket tells its times in whole seconds.
        tokio::time::sleep(Duration::from_millis(2_100)).await;
        let between = jiff::Timestamp::now();
        assert_eq!(
            listed(&store, between, &[&alice], 100).await,
            std::slice::from_ref(&key)
        );
        tokio::time::sleep(Duration::from_millis(1_100)).await;
        store.put(&key, bytes, &meta).await.expect("again");
        assert!(listed(&store, between, &[&alice], 100).await.is_empty());
    })
    .await;
}

/// Generates one `#[tokio::test]` per `PersonFiles` conformance case. `$make` is an
/// `async fn() -> Option<S>` returning a fresh, isolated store (`None` skips the suite). Each case
/// gives up after 60 s. The calling crate needs `tokio` (with `macros` and `rt-multi-thread`) as a
/// dev-dependency.
#[macro_export]
macro_rules! person_files_conformance {
    ($make:path) => {
        $crate::person_files_conformance!(@cases $make;
            put_then_get_round_trips an_empty_file_round_trips the_meta_is_kept_whole
            a_missing_key_is_none putting_twice_is_the_same_as_once a_read_past_max_is_invalid
            bytes_that_are_not_the_id_are_refused accounts_do_not_share_a_file
            threads_do_not_share_a_file delete_removes_the_file_and_only_that_file
            delete_thread_removes_every_file_of_the_thread_and_no_other
            delete_account_removes_every_file_of_the_account_and_no_other
            a_copy_is_a_file_of_its_own copying_twice_is_the_same_as_once
            copying_a_missing_file_is_not_found
            concurrent_puts_of_one_key_leave_one_whole_file
            account_bytes_sums_the_accounts_files_and_no_others
            a_listing_of_an_account_names_its_files_and_no_others
            a_newer_version_names_the_file_it_replaces
            a_listing_by_age_names_the_old_files_of_every_account a_put_again_starts_the_age_again
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                match $make().await {
                    Some(store) => $crate::testkit::person_files::$case(store).await,
                    None => eprintln!("skipped: no person-files store available"),
                }
            }
        )*
    };
}
