//! `ArtifactStore` conformance cases: what the worker and the API rely on from any store, stated
//! once and run against the in-memory store, the directory store and the S3 store.
//!
//! An implementation supplies a fresh, isolated store (`async fn() -> Option<S>`; `None` skips the
//! suite, as for a bucket nobody gave the test). Each case is `async fn(store)` and gives up after
//! 60 seconds. A case uses thread ids of its own, so a store shared by the tests of one run (a
//! bucket) is never confused by the case beside it.
//!
//! What is deliberately not asserted: where or how the bytes are kept, the size of the pieces a
//! file is streamed in, and the wording of any error.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use futures::StreamExt as _;
use orch_core::{Classify, ErrorClass, ThreadId};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{
    ArtifactError, ArtifactKey, ArtifactMeta, ArtifactStore, ByteStream, PresignedGet,
    PresignedPut, ResponseOverrides,
};

/// How long a case may take before it fails.
const CASE_TIMEOUT: Duration = Duration::from_secs(60);

/// The size of the file of the streaming case: well over any buffer a store or a server has, so a
/// store that reads it whole is at least noticed in a profile.
pub const LARGE_FILE_BYTES: usize = 8 * 1024 * 1024;

async fn within<T>(f: impl Future<Output = T>) -> T {
    tokio::time::timeout(CASE_TIMEOUT, f)
        .await
        .expect("the case took too long")
}

/// A thread no other case uses.
fn thread() -> ThreadId {
    ThreadId(Uuid::now_v7())
}

/// `len` bytes that are not repeating (a xorshift sequence), so a store that drops, repeats or
/// reorders a piece does not give the same hash back.
fn noise(len: usize, seed: u64) -> Vec<u8> {
    let mut x = seed | 1;
    (0..len)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x.to_le_bytes()[3]
        })
        .collect()
}

/// A file: its bytes, its meta and its key in `thread`.
fn file(
    thread: ThreadId,
    bytes: Vec<u8>,
    media_type: &str,
    filename: Option<&str>,
) -> (ArtifactKey, ArtifactMeta, Bytes) {
    let meta = ArtifactMeta::of(media_type, filename.map(str::to_owned), &bytes);
    (meta.key(thread), meta, Bytes::from(bytes))
}

/// What a stream gave, without keeping it: its size, its hash and how many pieces it came in.
struct Drained {
    size: u64,
    sha256: [u8; 32],
    pieces: usize,
}

/// Reads the stream to its end, hashing each piece as it comes. The case never holds the file.
async fn drain(mut stream: ByteStream) -> Drained {
    let mut hash = Sha256::new();
    let mut size = 0u64;
    let mut pieces = 0usize;
    while let Some(piece) = stream.next().await {
        let piece = piece.expect("a piece of the file");
        size += piece.len() as u64;
        hash.update(&piece);
        pieces += 1;
    }
    Drained {
        size,
        sha256: hash.finalize().into(),
        pieces,
    }
}

/// The whole of a small file, for a case that compares bytes.
async fn read_all(mut stream: ByteStream) -> Vec<u8> {
    let mut all = Vec::new();
    while let Some(piece) = stream.next().await {
        all.extend_from_slice(&piece.expect("a piece of the file"));
    }
    all
}

async fn found<S: ArtifactStore>(store: &S, key: &ArtifactKey) -> (ArtifactMeta, ByteStream) {
    store
        .get(key)
        .await
        .expect("get does not fail")
        .expect("the file is kept")
}

/// What was put is what comes back: the same meta and the same bytes.
pub async fn put_then_get_round_trips<S: ArtifactStore>(store: S) {
    within(async {
        let (key, meta, bytes) = file(thread(), noise(100_000, 1), "image/png", Some("chart.png"));
        store.put(&key, bytes.clone(), &meta).await.expect("put");
        let (got, stream) = found(&store, &key).await;
        assert_eq!(got, meta);
        assert_eq!(read_all(stream).await, bytes.to_vec());
    })
    .await;
}

/// A file of no bytes is a file.
pub async fn an_empty_file_round_trips<S: ArtifactStore>(store: S) {
    within(async {
        let (key, meta, bytes) = file(thread(), Vec::new(), "text/plain", None);
        store.put(&key, bytes, &meta).await.expect("put");
        let (got, stream) = found(&store, &key).await;
        assert_eq!(got.size, 0);
        assert_eq!(got, meta);
        assert!(read_all(stream).await.is_empty());
    })
    .await;
}

/// The meta comes back whole: the media type as given, the size, the hash, and a file name with
/// spaces, quotes and other scripts; a file with no name has none.
pub async fn the_meta_is_kept_whole<S: ArtifactStore>(store: S) {
    within(async {
        let thread = thread();
        let names = [
            None,
            Some("report.pdf"),
            Some("My résumé (final) \"v2\" 日本語 ✓.txt"),
            Some("100% a+b=c; d&e?f#g.csv"),
        ];
        for (i, name) in names.into_iter().enumerate() {
            let (key, meta, bytes) = file(
                thread,
                noise(1000 + i, 10 + i as u64),
                "application/vnd.example+json; charset=utf-8",
                name,
            );
            store.put(&key, bytes, &meta).await.expect("put");
            let (got, _) = found(&store, &key).await;
            assert_eq!(got.media_type, meta.media_type, "{name:?}");
            assert_eq!(got.filename, meta.filename, "{name:?}");
            assert_eq!(got.size, meta.size, "{name:?}");
            assert_eq!(got.sha256, meta.sha256, "{name:?}");
        }
    })
    .await;
}

/// Putting a file again is not an error and changes nothing: not the bytes, not the meta.
pub async fn putting_twice_is_the_same_as_once<S: ArtifactStore>(store: S) {
    within(async {
        let (key, meta, bytes) = file(thread(), noise(5000, 2), "text/plain", Some("a.txt"));
        for _ in 0..3 {
            store.put(&key, bytes.clone(), &meta).await.expect("put");
        }
        let (got, stream) = found(&store, &key).await;
        assert_eq!(got, meta);
        assert_eq!(read_all(stream).await, bytes.to_vec());
    })
    .await;
}

/// The same content put again under another name is kept once, under one of the two names, whole.
pub async fn the_same_content_under_another_name_is_one_file<S: ArtifactStore>(store: S) {
    within(async {
        let thread = thread();
        let content = noise(3000, 3);
        let (key, first, bytes) = file(thread, content.clone(), "text/plain", Some("one.txt"));
        let (_, second, _) = file(thread, content, "text/plain", Some("two.txt"));
        store.put(&key, bytes.clone(), &first).await.expect("put");
        store.put(&key, bytes.clone(), &second).await.expect("put");
        let (got, stream) = found(&store, &key).await;
        assert!(got == first || got == second, "{got:?}");
        assert_eq!(read_all(stream).await, bytes.to_vec());
    })
    .await;
}

/// A key nothing was put under has no file, and asking is not an error; neither is removing it.
pub async fn a_missing_key_is_none<S: ArtifactStore>(store: S) {
    within(async {
        let (key, _, _) = file(thread(), noise(10, 4), "text/plain", None);
        assert!(store.get(&key).await.expect("get").is_none());
        store.delete(&key).await.expect("delete of a missing file");
        assert!(store.get(&key).await.expect("get").is_none());
    })
    .await;
}

/// A file of several MiB is read as a stream, to the byte, and the case never holds it whole: it
/// hashes the pieces as they come.
pub async fn a_large_file_streams<S: ArtifactStore>(store: S) {
    within(async {
        let (key, meta, bytes) = file(
            thread(),
            noise(LARGE_FILE_BYTES, 5),
            "application/octet-stream",
            Some("big.bin"),
        );
        store.put(&key, bytes, &meta).await.expect("put");
        let (got, stream) = found(&store, &key).await;
        assert_eq!(got.size, LARGE_FILE_BYTES as u64);
        let drained = drain(stream).await;
        assert_eq!(drained.size, meta.size);
        assert_eq!(drained.sha256, meta.sha256, "the stream is not the file");
        assert!(drained.pieces >= 1);
    })
    .await;
}

/// Puts of one key at once all succeed and leave one whole file.
pub async fn concurrent_puts_of_one_key_leave_one_whole_file<S: ArtifactStore>(store: S) {
    within(async {
        let store = Arc::new(store);
        let (key, meta, bytes) = file(thread(), noise(1_500_000, 6), "image/png", Some("same.png"));
        let puts: Vec<_> = (0..16)
            .map(|_| {
                let store = Arc::clone(&store);
                let (bytes, meta) = (bytes.clone(), meta.clone());
                tokio::spawn(async move { store.put(&key, bytes, &meta).await })
            })
            .collect();
        for put in puts {
            put.await.expect("the task").expect("every put succeeds");
        }
        let (got, stream) = found(&*store, &key).await;
        assert_eq!(got, meta);
        let drained = drain(stream).await;
        assert_eq!((drained.size, drained.sha256), (meta.size, meta.sha256));
    })
    .await;
}

/// Puts of different files at once keep each one.
pub async fn concurrent_puts_of_different_files_keep_each<S: ArtifactStore>(store: S) {
    within(async {
        let store = Arc::new(store);
        let thread = thread();
        let files: Vec<_> = (0..8u64)
            .map(|i| {
                file(
                    thread,
                    noise(200_000 + i as usize, 100 + i),
                    "text/plain",
                    None,
                )
            })
            .collect();
        let puts: Vec<_> = files
            .iter()
            .map(|(key, meta, bytes)| {
                let store = Arc::clone(&store);
                let (key, meta, bytes) = (*key, meta.clone(), bytes.clone());
                tokio::spawn(async move { store.put(&key, bytes, &meta).await })
            })
            .collect();
        for put in puts {
            put.await.expect("the task").expect("put");
        }
        for (key, meta, bytes) in &files {
            let (got, stream) = found(&*store, key).await;
            assert_eq!(&got, meta);
            assert_eq!(read_all(stream).await, bytes.to_vec());
        }
    })
    .await;
}

/// A deleted file is gone, deleting it again is fine, and the file beside it is untouched.
pub async fn delete_removes_the_file_and_only_that_file<S: ArtifactStore>(store: S) {
    within(async {
        let thread = thread();
        let (gone, gone_meta, gone_bytes) = file(thread, noise(2000, 7), "text/plain", None);
        let (kept, kept_meta, kept_bytes) = file(thread, noise(2000, 8), "text/plain", None);
        store.put(&gone, gone_bytes, &gone_meta).await.expect("put");
        store
            .put(&kept, kept_bytes.clone(), &kept_meta)
            .await
            .expect("put");
        store.delete(&gone).await.expect("delete");
        assert!(store.get(&gone).await.expect("get").is_none());
        store.delete(&gone).await.expect("delete again");
        let (got, stream) = found(&store, &kept).await;
        assert_eq!(got, kept_meta);
        assert_eq!(read_all(stream).await, kept_bytes.to_vec());
        // and it can be put again
        let (key, meta, bytes) = file(thread, noise(2000, 7), "text/plain", None);
        store
            .put(&key, bytes, &meta)
            .await
            .expect("put after delete");
        assert!(store.get(&key).await.expect("get").is_some());
    })
    .await;
}

/// The same content in two threads is two files: the key holds the thread, and removing one
/// leaves the other.
pub async fn threads_do_not_share_a_file<S: ArtifactStore>(store: S) {
    within(async {
        let content = noise(4000, 9);
        let (one, meta, bytes) = file(thread(), content.clone(), "text/plain", Some("n.txt"));
        let (two, _, _) = file(thread(), content, "text/plain", Some("n.txt"));
        assert_ne!(one, two);
        store.put(&one, bytes.clone(), &meta).await.expect("put");
        assert!(
            store.get(&two).await.expect("get").is_none(),
            "a thread read a file of another thread"
        );
        store.put(&two, bytes.clone(), &meta).await.expect("put");
        store.delete(&one).await.expect("delete");
        assert!(store.get(&one).await.expect("get").is_none());
        let (got, stream) = found(&store, &two).await;
        assert_eq!(got, meta);
        assert_eq!(read_all(stream).await, bytes.to_vec());
    })
    .await;
}

/// A store keeps only what its key says it is: bytes that do not hash to the key, a meta that does
/// not describe them, or a name a header cannot carry are refused as invalid, and nothing is kept.
pub async fn bytes_that_are_not_the_key_are_refused<S: ArtifactStore>(store: S) {
    within(async {
        let thread = thread();
        let (key, meta, bytes) = file(thread, noise(3000, 11), "text/plain", Some("f.txt"));

        let mut other = bytes.to_vec();
        other[0] ^= 0xff;
        let wrong_bytes = store
            .put(&key, Bytes::from(other), &meta)
            .await
            .expect_err("bytes of another hash");
        let mut short = meta.clone();
        short.size -= 1;
        let wrong_size = store
            .put(&key, bytes.clone(), &short)
            .await
            .expect_err("a meta with another size");
        let mut lie = meta.clone();
        lie.sha256[0] ^= 1;
        let wrong_hash = store
            .put(&key, bytes.clone(), &lie)
            .await
            .expect_err("a meta with another hash");
        let mut header = meta.clone();
        header.media_type = "text/plain\r\nX-Injected: 1".to_owned();
        let wrong_type = store
            .put(&key, bytes.clone(), &header)
            .await
            .expect_err("a media type that is not plain text");
        let mut name = meta.clone();
        name.filename = Some("a\nb".to_owned());
        let wrong_name = store
            .put(&key, bytes.clone(), &name)
            .await
            .expect_err("a file name with a control character");
        for err in [wrong_bytes, wrong_size, wrong_hash, wrong_type, wrong_name] {
            assert!(matches!(err, ArtifactError::Invalid(_)), "{err}");
            assert_eq!(err.class(), ErrorClass::Invalid);
            assert!(!err.is_retryable());
        }
        assert!(
            store.get(&key).await.expect("get").is_none(),
            "a refused put kept something"
        );
    })
    .await;
}

/// A copy is a file of its own under the new key: same meta, same bytes, and it outlives the
/// source. The source is untouched, and the file beside it in the new thread is not disturbed.
pub async fn a_copy_is_a_file_of_its_own<S: ArtifactStore>(store: S) {
    within(async {
        let (from, meta, bytes) = file(thread(), noise(70_000, 12), "image/png", Some("c.png"));
        let to = meta.key(thread());
        let (beside, beside_meta, beside_bytes) =
            file(to.thread(), noise(500, 13), "text/plain", None);
        store.put(&from, bytes.clone(), &meta).await.expect("put");
        store
            .put(&beside, beside_bytes.clone(), &beside_meta)
            .await
            .expect("put");
        assert!(store.get(&to).await.expect("get").is_none());

        store.copy(&from, &to).await.expect("copy");
        let (got, stream) = found(&store, &to).await;
        assert_eq!(got, meta);
        assert_eq!(read_all(stream).await, bytes.to_vec());
        let (got, stream) = found(&store, &from).await;
        assert_eq!(got, meta);
        assert_eq!(read_all(stream).await, bytes.to_vec());

        // the copy outlives the source
        store.delete(&from).await.expect("delete the source");
        assert!(store.get(&from).await.expect("get").is_none());
        let (got, stream) = found(&store, &to).await;
        assert_eq!(got, meta);
        assert_eq!(read_all(stream).await, bytes.to_vec());
        let (got, stream) = found(&store, &beside).await;
        assert_eq!(got, beside_meta);
        assert_eq!(read_all(stream).await, beside_bytes.to_vec());

        // and deleting the copy does not reach back to a source put again
        store
            .put(&from, bytes.clone(), &meta)
            .await
            .expect("put again");
        store.delete(&to).await.expect("delete the copy");
        assert!(store.get(&to).await.expect("get").is_none());
        let (_, stream) = found(&store, &from).await;
        assert_eq!(read_all(stream).await, bytes.to_vec());
    })
    .await;
}

/// Copying again, and copying a file onto its own key, succeed and change nothing.
pub async fn copying_twice_is_the_same_as_once<S: ArtifactStore>(store: S) {
    within(async {
        let (from, meta, bytes) = file(thread(), noise(4000, 14), "text/plain", Some("a.txt"));
        let to = meta.key(thread());
        store.put(&from, bytes.clone(), &meta).await.expect("put");
        for _ in 0..3 {
            store.copy(&from, &to).await.expect("copy");
        }
        store.copy(&from, &from).await.expect("copy onto itself");
        for key in [&from, &to] {
            let (got, stream) = found(&store, key).await;
            assert_eq!(got, meta);
            assert_eq!(read_all(stream).await, bytes.to_vec());
        }
    })
    .await;
}

/// Copies of one file to several threads at once all succeed and leave each one whole.
pub async fn concurrent_copies_of_one_file_leave_each_whole<S: ArtifactStore>(store: S) {
    within(async {
        let store = Arc::new(store);
        let (from, meta, bytes) = file(thread(), noise(300_000, 15), "image/png", Some("n.png"));
        store.put(&from, bytes.clone(), &meta).await.expect("put");
        let targets: Vec<ArtifactKey> = (0..8).map(|_| meta.key(thread())).collect();
        let copies: Vec<_> = targets
            .iter()
            // two copies of each target race: the second is the idempotent one
            .chain(targets.iter())
            .map(|to| {
                let store = Arc::clone(&store);
                let to = *to;
                tokio::spawn(async move { store.copy(&from, &to).await })
            })
            .collect();
        for copy in copies {
            copy.await.expect("the task").expect("every copy succeeds");
        }
        for to in &targets {
            let (got, stream) = found(&*store, to).await;
            assert_eq!(got, meta);
            assert_eq!(read_all(stream).await, bytes.to_vec());
        }
    })
    .await;
}

/// A source that is not there is [`ArtifactError::NotFound`], and nothing appears under the new key.
pub async fn copying_a_missing_file_is_not_found<S: ArtifactStore>(store: S) {
    within(async {
        let (from, meta, _) = file(thread(), noise(100, 16), "text/plain", None);
        let to = meta.key(thread());
        let err = store.copy(&from, &to).await.expect_err("no such file");
        assert!(matches!(err, ArtifactError::NotFound), "{err}");
        assert_eq!(err.class(), ErrorClass::NotFound);
        assert!(store.get(&to).await.expect("get").is_none());

        // a file that was there and was deleted is missing too
        let (gone, gone_meta, gone_bytes) = file(thread(), noise(100, 23), "text/plain", None);
        store.put(&gone, gone_bytes, &gone_meta).await.expect("put");
        store.delete(&gone).await.expect("delete");
        let err = store
            .copy(&gone, &gone_meta.key(thread()))
            .await
            .expect_err("deleted");
        assert!(matches!(err, ArtifactError::NotFound), "{err}");
    })
    .await;
}

/// A copy keeps the content: two keys that hold different hashes are refused as invalid, and
/// nothing is kept under the second.
pub async fn a_copy_to_another_hash_is_refused<S: ArtifactStore>(store: S) {
    within(async {
        let (from, meta, bytes) = file(thread(), noise(100, 18), "text/plain", None);
        let (other, _, _) = file(thread(), noise(100, 21), "text/plain", None);
        store.put(&from, bytes, &meta).await.expect("put");
        let err = store.copy(&from, &other).await.expect_err("another hash");
        assert!(matches!(err, ArtifactError::Invalid(_)), "{err}");
        assert_eq!(err.class(), ErrorClass::Invalid);
        assert!(store.get(&other).await.expect("get").is_none());
    })
    .await;
}

/// The erasure of a deleted thread's files: `delete_prefix` removes every file of the thread and
/// says how many, none of another thread's (even one that holds the same hash), and it leaves a
/// copy that was made of one of them (a fork's file is its own).
pub async fn delete_prefix_removes_every_file_of_the_thread_and_no_other<S: ArtifactStore>(
    store: S,
) {
    within(async {
        let doomed = thread();
        let other = thread();
        let content = noise(3000, 31);
        let (a, a_meta, a_bytes) = file(doomed, content.clone(), "text/plain", Some("a.txt"));
        let (b, b_meta, b_bytes) = file(doomed, noise(5000, 32), "image/png", None);
        let (c, c_meta, c_bytes) = file(doomed, noise(0, 33), "text/plain", None);
        // the same bytes in another thread: a file of its own
        let (same, same_meta, same_bytes) = file(other, content, "text/plain", Some("a.txt"));
        let (beside, beside_meta, beside_bytes) = file(other, noise(700, 34), "text/plain", None);
        // a file of another thread that was copied from one of the doomed thread's
        let copied = b_meta.key(other);
        for (key, meta, bytes) in [
            (&a, &a_meta, &a_bytes),
            (&b, &b_meta, &b_bytes),
            (&c, &c_meta, &c_bytes),
            (&same, &same_meta, &same_bytes),
            (&beside, &beside_meta, &beside_bytes),
        ] {
            store.put(key, bytes.clone(), meta).await.expect("put");
        }
        store.copy(&b, &copied).await.expect("copy");

        let removed = store.delete_prefix(doomed).await.expect("delete_prefix");
        assert_eq!(removed, 3, "it says how many files it removed");
        for key in [&a, &b, &c] {
            assert!(
                store.get(key).await.expect("get").is_none(),
                "a file of the deleted thread is still there"
            );
        }
        for (key, meta, bytes) in [
            (&same, &same_meta, &same_bytes),
            (&beside, &beside_meta, &beside_bytes),
            (&copied, &b_meta, &b_bytes),
        ] {
            let (got, stream) = found(&store, key).await;
            assert_eq!(&got, meta);
            assert_eq!(read_all(stream).await, bytes.to_vec());
        }

        // the thread can keep files afterwards: it is a prefix, not a tombstone
        store
            .put(&a, a_bytes.clone(), &a_meta)
            .await
            .expect("put again");
        assert!(store.get(&a).await.expect("get").is_some());
    })
    .await;
}

/// Erasing twice is fine: a thread with no file left, or that never had one, is `Ok(0)`. The
/// inline purge of a delete and the sweep that finishes one that failed may both run.
pub async fn delete_prefix_twice_is_the_same_as_once<S: ArtifactStore>(store: S) {
    within(async {
        let doomed = thread();
        let (key, meta, bytes) = file(doomed, noise(1500, 35), "text/plain", None);
        store.put(&key, bytes, &meta).await.expect("put");
        assert_eq!(store.delete_prefix(doomed).await.expect("first"), 1);
        assert_eq!(store.delete_prefix(doomed).await.expect("second"), 0);
        assert_eq!(
            store
                .delete_prefix(thread())
                .await
                .expect("a thread of no file"),
            0
        );
        assert!(store.get(&key).await.expect("get").is_none());
    })
    .await;
}

/// A thread with many files is erased whole, as a bucket lists them in pages.
pub async fn delete_prefix_removes_a_thread_of_many_files<S: ArtifactStore>(store: S) {
    within(async {
        let doomed = thread();
        let mut keys = Vec::new();
        for seed in 0..25u64 {
            let (key, meta, bytes) = file(doomed, noise(64, 1001 + 2 * seed), "text/plain", None);
            store.put(&key, bytes, &meta).await.expect("put");
            keys.push(key);
        }
        assert_eq!(
            store.delete_prefix(doomed).await.expect("delete_prefix"),
            25
        );
        for key in &keys {
            assert!(store.get(key).await.expect("get").is_none());
        }
    })
    .await;
}

/// Every key of `threads` the store lists as kept before `before`, read in pages of `page`.
async fn listed<S: ArtifactStore>(
    store: &S,
    before: jiff::Timestamp,
    threads: &[ThreadId],
    page: u32,
) -> Vec<crate::ArtifactListing> {
    let mut all = Vec::new();
    let mut after = None;
    loop {
        let got = store
            .list_older(before, after, page)
            .await
            .expect("a listing");
        assert!(got.len() <= page as usize, "a page is at most the limit");
        let Some(last) = got.last() else { break };
        after = Some(last.key);
        all.extend(
            got.into_iter()
                .filter(|l| threads.contains(&l.key.thread())),
        );
    }
    all
}

/// A listing by age names a file kept before a time and not one kept after it, with its size, and
/// says nothing of a file that is not there. The time is the store's own: the case uses an hour
/// either side of now, so a store whose clock is a little off still agrees.
pub async fn a_listing_by_age_names_the_files_kept_before_a_time<S: ArtifactStore>(store: S) {
    within(async {
        let mine = thread();
        let (key, meta, bytes) = file(mine, noise(900, 61), "text/plain", None);
        store.put(&key, bytes, &meta).await.expect("put");
        let now = jiff::Timestamp::now();
        let hour = jiff::SignedDuration::from_hours(1);

        let later = listed(&store, now + hour, &[mine], 100).await;
        assert_eq!(later.len(), 1, "the file was kept before an hour from now");
        assert_eq!(later[0].key, key);
        assert_eq!(later[0].size, 900);
        assert!(later[0].last_modified < now + hour);

        let earlier = listed(&store, now - hour, &[mine], 100).await;
        assert!(earlier.is_empty(), "the file was not kept an hour ago");

        store.delete(&key).await.expect("delete");
        assert!(listed(&store, now + hour, &[mine], 100).await.is_empty());
    })
    .await;
}

/// The removal by age takes the files of the thread kept before the time, no newer one and none of
/// another thread, and a repeat removes nothing.
pub async fn delete_prefix_older_removes_only_the_threads_files_kept_before_the_time<
    S: ArtifactStore,
>(
    store: S,
) {
    within(async {
        let (mine, theirs) = (thread(), thread());
        let mut keys = Vec::new();
        for (owner, seed) in [(mine, 91u64), (mine, 93), (theirs, 95)] {
            let (key, meta, bytes) = file(owner, noise(120, seed), "text/plain", None);
            store.put(&key, bytes, &meta).await.expect("put");
            keys.push(key);
        }
        let now = jiff::Timestamp::now();
        let hour = jiff::SignedDuration::from_hours(1);

        let none = store.delete_prefix_older(mine, now - hour).await;
        assert_eq!(none.expect("delete"), 0, "nothing was kept an hour ago");
        assert!(store.get(&keys[0]).await.expect("get").is_some());

        let both = store.delete_prefix_older(mine, now + hour).await;
        assert_eq!(both.expect("delete"), 2);
        for key in &keys[..2] {
            assert!(store.get(key).await.expect("get").is_none());
        }
        assert!(store.get(&keys[2]).await.expect("get").is_some());
        let again = store.delete_prefix_older(mine, now + hour).await;
        assert_eq!(again.expect("delete"), 0);
    })
    .await;
}

/// A listing is in the order of the keys' text, a page ends at its limit, the next starts strictly
/// after the cursor, and paging through reads every file once.
pub async fn a_listing_pages_in_key_order_after_a_cursor<S: ArtifactStore>(store: S) {
    within(async {
        let (one, two) = (thread(), thread());
        let mut keys = Vec::new();
        for (owner, seed) in [(one, 71u64), (one, 73), (two, 75), (two, 77), (one, 79)] {
            let (key, meta, bytes) = file(owner, noise(80, seed), "text/plain", None);
            store.put(&key, bytes, &meta).await.expect("put");
            keys.push(key);
        }
        keys.sort_by_key(ToString::to_string);
        let before = jiff::Timestamp::now() + jiff::SignedDuration::from_hours(1);
        for page in [1u32, 2, 5, 100] {
            let got: Vec<_> = listed(&store, before, &[one, two], page)
                .await
                .into_iter()
                .map(|l| l.key)
                .collect();
            assert_eq!(got, keys, "page of {page}");
        }
        // a cursor that is a key of the store starts after it; one that is not, after its place
        let first = store
            .list_older(before, Some(keys[1]), 100)
            .await
            .expect("a listing");
        assert!(
            first
                .iter()
                .all(|l| l.key.to_string() > keys[1].to_string())
        );
        assert!(first.iter().any(|l| l.key == keys[2]));
        assert!(first.iter().all(|l| l.key != keys[1]));
        assert!(
            store
                .list_older(before, None, 0)
                .await
                .expect("a listing")
                .is_empty()
        );
    })
    .await;
}

/// A copy is a new object: it is not as old as what it was made from, which is what lets a sweep by
/// age leave the copy a fork has made and not yet committed. (The case cannot age the original, so
/// it checks the copy is listed with a time of its own, not before the time the case began.)
pub async fn a_copy_is_kept_now<S: ArtifactStore>(store: S) {
    within(async {
        let (from, to) = (thread(), thread());
        let (key, meta, bytes) = file(from, noise(200, 81), "text/plain", None);
        store.put(&key, bytes.clone(), &meta).await.expect("put");
        let began = jiff::Timestamp::now() - jiff::SignedDuration::from_secs(5);
        let copy = meta.key(to);
        store.copy(&key, &copy).await.expect("copy");
        let before = jiff::Timestamp::now() + jiff::SignedDuration::from_hours(1);
        let got = listed(&store, before, &[from, to], 100).await;
        let copied: Vec<_> = got.iter().filter(|l| l.key == copy).collect();
        assert_eq!(copied.len(), 1, "the copy is listed once");
        assert!(
            copied[0].last_modified >= began,
            "kept at {}, the case began at {began}",
            copied[0].last_modified
        );
    })
    .await;
}

/// The first bytes of a file are the start of the file: all of it when it is shorter, an exact
/// prefix when it is longer, and none for an empty one. The ingest of an upload reads this to sniff
/// the type; a store that asks for a range answers the same as one that reads the stream.
pub async fn read_prefix_is_the_start_of_the_file<S: ArtifactStore>(store: S) {
    within(async {
        let (key, meta, bytes) = file(thread(), noise(70_000, 41), "text/plain", None);
        store.put(&key, bytes.clone(), &meta).await.expect("put");
        for len in [0usize, 1, 12, 4096, 65_536, 70_000, 70_001, 1_000_000] {
            let got = store
                .read_prefix(&key, len)
                .await
                .expect("read_prefix")
                .expect("the file is kept");
            assert_eq!(
                got.as_ref(),
                &bytes[..len.min(bytes.len())],
                "the first {len} bytes"
            );
        }
        let (empty, empty_meta, empty_bytes) = file(thread(), Vec::new(), "text/plain", None);
        store
            .put(&empty, empty_bytes, &empty_meta)
            .await
            .expect("put");
        let got = store.read_prefix(&empty, 4096).await.expect("read_prefix");
        assert_eq!(got.expect("the file is kept").len(), 0);
    })
    .await;
}

/// A key nothing was put under has no prefix, and asking is not an error.
pub async fn read_prefix_of_a_missing_file_is_none<S: ArtifactStore>(store: S) {
    within(async {
        let (key, _, _) = file(thread(), noise(10, 42), "text/plain", None);
        assert!(
            store
                .read_prefix(&key, 4096)
                .await
                .expect("read_prefix")
                .is_none()
        );
    })
    .await;
}

// ---- presigned uploads (ADR 0058) --------------------------------------------------------------

/// How a case plays the agent: sends `bytes` the way a [`PresignedPut`] says (its URL, its method
/// `PUT`, **every** header with exactly its value) and tells whether the bucket took them. `Err` is
/// the bucket's refusal, as text.
pub type Uploader = Arc<
    dyn Fn(PresignedPut, Bytes) -> futures::future::BoxFuture<'static, Result<(), String>>
        + Send
        + Sync,
>;

/// What a browser is given by a presigned `GET`: the bytes and the headers of the answer a case
/// compares with what was signed.
#[derive(Clone, PartialEq, Eq)]
pub struct Downloaded {
    /// The body.
    pub bytes: Bytes,
    /// `Content-Disposition`, when the answer has one.
    pub content_disposition: Option<String>,
    /// `Content-Type`, when the answer has one.
    pub content_type: Option<String>,
    /// `Cache-Control`, when the answer has one.
    pub cache_control: Option<String>,
}

impl std::fmt::Debug for Downloaded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // a failing case must not print the file
        f.debug_struct("Downloaded")
            .field("bytes", &format_args!("{} bytes", self.bytes.len()))
            .field("content_disposition", &self.content_disposition)
            .field("content_type", &self.content_type)
            .field("cache_control", &self.cache_control)
            .finish()
    }
}

/// How a case plays the browser: sends **only** a `GET` of the URL a [`PresignedGet`] holds (no
/// credential, no header) and tells what came back. `Err` is the bucket's refusal, as text.
pub type Downloader = Arc<
    dyn Fn(PresignedGet) -> futures::future::BoxFuture<'static, Result<Downloaded, String>>
        + Send
        + Sync,
>;

/// A store that can presign, with the means to send it a request the way an agent does (a `PUT`)
/// and the way a browser does (a `GET`).
pub struct PresignFixture<S> {
    /// The store.
    pub store: S,
    /// Plays the agent's `PUT`.
    pub upload: Uploader,
    /// Plays the browser's `GET` of a presigned download.
    pub download: Downloader,
}

/// How long the slots of the cases live.
const SLOT_TTL: Duration = Duration::from_secs(300);

/// A store that presigns says so.
pub async fn a_store_that_presigns_says_so<S: ArtifactStore>(fixture: PresignFixture<S>) {
    within(async {
        assert!(fixture.store.can_presign());
    })
    .await;
}

/// The point of the call: what the URL and its headers allow is what ends up in the store, as the
/// meta declared it. The agent sends the declared bytes the way the answer says; `head` finds an
/// object of the declared size (and type, and checksum, when the store says them); `get` gives the
/// meta and the bytes back.
pub async fn a_presigned_put_stores_the_declared_file<S: ArtifactStore>(
    fixture: PresignFixture<S>,
) {
    within(async {
        let PresignFixture { store, upload, .. } = fixture;
        let (key, meta, bytes) = file(
            thread(),
            noise(200_000, 51),
            "application/pdf",
            Some("My report (final) é.pdf"),
        );
        assert!(
            store.head(&key).await.expect("head").is_none(),
            "nothing is there before the upload"
        );
        let put = store
            .presign_put(&key, &meta, SLOT_TTL)
            .await
            .expect("presign_put");
        assert!(
            store.head(&key).await.expect("head").is_none(),
            "signing writes nothing"
        );
        upload(put, bytes.clone())
            .await
            .expect("the bucket takes the declared bytes");

        let head = store
            .head(&key)
            .await
            .expect("head")
            .expect("the file is there");
        assert_eq!(head.size, meta.size);
        if let Some(media_type) = &head.media_type {
            assert_eq!(media_type, &meta.media_type);
        }
        if let Some(filename) = &head.filename {
            assert_eq!(Some(filename), meta.filename.as_ref());
        }
        if let Some(sha256) = head.sha256 {
            assert_eq!(
                sha256, meta.sha256,
                "a store that says the checksum says the right one"
            );
        }
        let (got, stream) = found(&store, &key).await;
        assert_eq!(got.media_type, meta.media_type);
        assert_eq!(got.size, meta.size);
        assert_eq!(got.sha256, meta.sha256);
        assert_eq!(read_all(stream).await, bytes.to_vec());
        let prefix = store
            .read_prefix(&key, 16)
            .await
            .expect("read_prefix")
            .expect("the file is there");
        assert_eq!(prefix.as_ref(), &bytes[..16]);
    })
    .await;
}

/// Asking about a file nobody sent is not an error: there is none.
pub async fn head_of_a_missing_file_is_none<S: ArtifactStore>(fixture: PresignFixture<S>) {
    within(async {
        let (key, _, _) = file(thread(), noise(10, 52), "text/plain", None);
        assert!(fixture.store.head(&key).await.expect("head").is_none());
    })
    .await;
}

/// Bytes that are not the declared ones are never taken for them: a bucket that enforces the signed
/// checksum refuses them (the upload fails, or leaves nothing the key vouches for); one that does
/// not takes them, and then `head` shows a size that is not the declaration's or a checksum that is
/// not the key's, or says no checksum at all, which the caller reads as "read the file and hash it".
pub async fn other_bytes_than_declared_are_refused_or_never_vouched_for<S: ArtifactStore>(
    fixture: PresignFixture<S>,
) {
    within(async {
        let PresignFixture { store, upload, .. } = fixture;
        // other bytes of another length, and of the same length
        let declared = noise(5000, 53);
        let longer = noise(5001, 54);
        let same_length = noise(5000, 55);
        for (what, sent) in [("longer", longer), ("same length", same_length)] {
            let (key, meta, _) = file(thread(), declared.clone(), "text/plain", None);
            let put = store
                .presign_put(&key, &meta, SLOT_TTL)
                .await
                .expect("presign_put");
            match upload(put, Bytes::from(sent.clone())).await {
                Err(_) => {
                    // refused: whatever the bucket holds is not the sent bytes under this key
                    if let Some(head) = store.head(&key).await.expect("head") {
                        assert_ne!(head.sha256, Some(Sha256::digest(&sent).into()), "{what}");
                    }
                }
                Ok(()) => {
                    let head = store
                        .head(&key)
                        .await
                        .expect("head")
                        .expect("the bucket took it");
                    let vouched = head.size == meta.size && head.sha256 == Some(meta.sha256);
                    assert!(
                        !vouched,
                        "{what}: a store must not vouch for bytes that are not the declared ones"
                    );
                }
            }
        }
    })
    .await;
}

/// A slot is for the file the meta declares and the key it goes under: another hash is refused
/// before anything is signed, and so is a lifetime of zero, so a URL never exists for a request
/// that was wrong.
pub async fn a_slot_is_for_a_file_that_agrees_with_its_key<S: ArtifactStore>(
    fixture: PresignFixture<S>,
) {
    within(async {
        let store = fixture.store;
        let (key, meta, _) = file(thread(), noise(100, 56), "text/plain", None);
        let other = ArtifactMeta::of("text/plain", None, b"other bytes");
        let err = store
            .presign_put(&key, &other, SLOT_TTL)
            .await
            .expect_err("a meta that names another hash");
        assert!(matches!(err, ArtifactError::Invalid(_)), "{err}");
        let mut bad = meta.clone();
        bad.media_type = "text/plain\r\nx-evil: 1".to_owned();
        let err = store
            .presign_put(&key, &bad, SLOT_TTL)
            .await
            .expect_err("a type a header cannot carry");
        assert!(matches!(err, ArtifactError::Invalid(_)), "{err}");
        for ttl in [
            Duration::ZERO,
            crate::MAX_PRESIGN_TTL + Duration::from_secs(1),
        ] {
            let err = store
                .presign_put(&key, &meta, ttl)
                .await
                .expect_err("a lifetime out of range");
            assert!(matches!(err, ArtifactError::Invalid(_)), "{ttl:?}: {err}");
        }
    })
    .await;
}

/// The headers a download is signed to carry, for a file with an awkward name: the spaces, quotes,
/// semicolons, `&`, `=`, `+`, `?`, `#`, `%` and the non-ASCII of a real one, in the plain and the
/// percent-encoded form the API sends.
fn awkward_overrides() -> ResponseOverrides {
    ResponseOverrides {
        content_disposition: Some(
            "attachment; filename=\"r&d = 50+50? #1 (final) _.pdf\"; \
             filename*=UTF-8''r%26d%20%3D%2050%2B50%3F%20%231%20%28final%29%20%C3%A9.pdf"
                .to_owned(),
        ),
        content_type: Some("application/octet-stream".to_owned()),
        cache_control: Some("private, max-age=300".to_owned()),
    }
}

/// The point of the call: a presigned `GET` opens the file under the key and makes the answer carry
/// exactly the overrides that were signed, whatever characters they hold. Signing reads nothing.
pub async fn a_presigned_get_serves_the_file_with_the_signed_overrides<S: ArtifactStore>(
    fixture: PresignFixture<S>,
) {
    within(async {
        let PresignFixture {
            store, download, ..
        } = fixture;
        let (key, meta, bytes) = file(
            thread(),
            noise(100_000, 61),
            "application/zip",
            Some("r&d.zip"),
        );
        store.put(&key, bytes.clone(), &meta).await.expect("put");

        let overrides = awkward_overrides();
        let before = jiff::Timestamp::now();
        let get = store
            .presign_get(&key, &overrides, SLOT_TTL)
            .await
            .expect("presign_get");
        // the expiry is the lifetime from now (the clock of the store is this machine's), in whole
        // seconds: a signature is dated in whole seconds, and the expiry is never later than it
        assert!(
            get.expires_at > before && get.expires_at <= jiff::Timestamp::now() + SLOT_TTL,
            "{:?} not within {SLOT_TTL:?} of {before}",
            get.expires_at
        );
        assert_eq!(
            get.expires_at.subsec_nanosecond(),
            0,
            "the expiry is in whole seconds"
        );

        let got = download(get).await.expect("the browser's GET is served");
        assert_eq!(got.bytes, bytes, "the file under the key");
        assert_eq!(got.content_disposition, overrides.content_disposition);
        assert_eq!(got.content_type, overrides.content_type);
        assert_eq!(got.cache_control, overrides.cache_control);
    })
    .await;
}

/// Only the overrides that were asked for are signed: with none, the answer is the object as it was
/// kept (its type), and a type override alone changes the type and nothing else.
pub async fn a_presigned_get_changes_only_what_it_was_asked_to<S: ArtifactStore>(
    fixture: PresignFixture<S>,
) {
    within(async {
        let PresignFixture {
            store, download, ..
        } = fixture;
        let (key, meta, bytes) = file(thread(), noise(2_000, 69), "image/png", Some("c.png"));
        store.put(&key, bytes.clone(), &meta).await.expect("put");

        let plain = store
            .presign_get(&key, &ResponseOverrides::default(), SLOT_TTL)
            .await
            .expect("presign_get");
        let got = download(plain).await.expect("served");
        assert_eq!(got.bytes, bytes);
        assert_eq!(got.content_type.as_deref(), Some("image/png"));

        let typed = ResponseOverrides {
            content_type: Some("application/octet-stream".to_owned()),
            ..ResponseOverrides::default()
        };
        let got = download(
            store
                .presign_get(&key, &typed, SLOT_TTL)
                .await
                .expect("presign_get"),
        )
        .await
        .expect("served");
        assert_eq!(got.bytes, bytes);
        assert_eq!(
            got.content_type.as_deref(),
            Some("application/octet-stream")
        );
        assert_eq!(got.content_disposition, None);
    })
    .await;
}

/// A URL opens the key it was signed for: two files of one thread each come back under their own
/// URL and never the other's; the same content in another thread is another key; and a key with no
/// file is the bucket's refusal (signing does not look, and writes nothing).
pub async fn a_presigned_get_opens_that_key_and_no_other<S: ArtifactStore>(
    fixture: PresignFixture<S>,
) {
    within(async {
        let PresignFixture {
            store, download, ..
        } = fixture;
        let t = thread();
        let (a, a_meta, a_bytes) = file(t, noise(3_000, 63), "text/plain", Some("a.txt"));
        let (b, b_meta, b_bytes) = file(t, noise(3_000, 65), "text/plain", Some("b.txt"));
        // the same content as `a`, in another thread, and a file that was never put
        let beside = a_meta.key(thread());
        let (missing, _, _) = file(t, noise(3_000, 67), "text/plain", None);
        store.put(&a, a_bytes.clone(), &a_meta).await.expect("put");
        store.put(&b, b_bytes.clone(), &b_meta).await.expect("put");
        assert_ne!(a_bytes, b_bytes);

        let overrides = ResponseOverrides::default();
        let url = |key: ArtifactKey| {
            let store = &store;
            let overrides = &overrides;
            async move {
                store
                    .presign_get(&key, overrides, SLOT_TTL)
                    .await
                    .expect("presign_get")
            }
        };
        assert_eq!(download(url(a).await).await.expect("a").bytes, a_bytes);
        assert_eq!(download(url(b).await).await.expect("b").bytes, b_bytes);

        // `beside` is a key of its own, and nothing is there yet
        download(url(beside).await)
            .await
            .expect_err("another thread's key holds nothing yet");
        // a key with no file: signed, and refused by the bucket; nothing was written
        download(url(missing).await)
            .await
            .expect_err("no file under the key");
        assert!(store.head(&missing).await.map_or(true, |h| h.is_none()));
    })
    .await;
}

/// A request that is wrong gets no URL: an override a header cannot carry, a lifetime of zero or
/// over seven days.
pub async fn a_presigned_get_is_for_a_request_that_is_right<S: ArtifactStore>(
    fixture: PresignFixture<S>,
) {
    within(async {
        let store = fixture.store;
        let (key, _, _) = file(thread(), noise(100, 71), "text/plain", None);
        let ok = awkward_overrides();
        for bad in [
            ResponseOverrides {
                content_disposition: Some("inline\r\nx-evil: 1".to_owned()),
                ..ok.clone()
            },
            ResponseOverrides {
                content_type: Some(String::new()),
                ..ok.clone()
            },
            ResponseOverrides {
                cache_control: Some("tëxt".to_owned()),
                ..ok.clone()
            },
        ] {
            let err = store
                .presign_get(&key, &bad, SLOT_TTL)
                .await
                .expect_err("an override a header cannot carry");
            assert!(matches!(err, ArtifactError::Invalid(_)), "{err}");
        }
        for ttl in [
            Duration::ZERO,
            crate::MAX_PRESIGN_TTL + Duration::from_secs(1),
        ] {
            let err = store
                .presign_get(&key, &ok, ttl)
                .await
                .expect_err("a lifetime out of range");
            assert!(matches!(err, ArtifactError::Invalid(_)), "{ttl:?}: {err}");
        }
    })
    .await;
}

/// A store that cannot presign says so, and does not pretend: no capability, "not supported" from
/// `presign_put` and `presign_get` (a class that is not retryable), and the rest of the port works
/// as it did. `head`
/// is its own call: a store may answer it without being able to presign (S3 with no public endpoint
/// can), and one that cannot says "not supported" too.
pub async fn a_store_that_cannot_presign_says_so<S: ArtifactStore>(store: S) {
    within(async {
        let (key, meta, bytes) = file(thread(), noise(300, 57), "text/plain", None);
        assert!(!store.can_presign());
        let presign = store
            .presign_put(&key, &meta, SLOT_TTL)
            .await
            .expect_err("presign_put");
        assert!(matches!(presign, ArtifactError::Unsupported), "{presign}");
        assert_eq!(presign.class(), ErrorClass::Unsupported);
        assert!(!presign.is_retryable());
        let get = store
            .presign_get(&key, &ResponseOverrides::default(), SLOT_TTL)
            .await
            .expect_err("presign_get");
        assert!(matches!(get, ArtifactError::Unsupported), "{get}");
        assert_eq!(get.class(), ErrorClass::Unsupported);
        assert!(!get.is_retryable());
        match store.head(&key).await {
            Ok(head) => assert!(head.is_none(), "nothing was put"),
            Err(err) => assert!(matches!(err, ArtifactError::Unsupported), "{err}"),
        }
        store.put(&key, bytes.clone(), &meta).await.expect("put");
        let (_, stream) = found(&store, &key).await;
        assert_eq!(read_all(stream).await, bytes.to_vec());
    })
    .await;
}
