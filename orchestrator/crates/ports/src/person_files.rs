//! The person's files port: where the files a person attaches to a message are kept (ADR 0128,
//! amended, ADR 0009).
//!
//! A client uploads a file once, and every message names it by id. The bytes live here, under the
//! person's own account, and the log keeps only the reference. This is not the artifact store
//! ([`ArtifactStore`](crate::ArtifactStore)): that one keeps the files an **agent** hands over, by
//! `threads/<thread>/<sha256>`, and names no account. A person's file is addressed by the person
//! too, so the key is
//!
//! ```text
//! files/<hex(sha256(account id))>/<thread uuid>/<sha256 of the content>
//! ```
//!
//! and the id a call names it by is `file-<thread uuid>-<sha256 of the content>`. The id holds no
//! account: whoever reads a file builds the key from **its own** caller's account, so an id of
//! another account names nothing and the answer is "not there", the same as for an id that never
//! existed.
//!
//! The account is hashed so that a key holds no raw account id (which may hold `..`, `:` or `@`),
//! no path character, and nothing a listing would show of a person. The three types are built
//! from their parts or parsed from their one canonical text, never from a free string, so
//! whatever an adapter maps a key to is made of hex digits, a UUID and fixed words.
//!
//! The model gateway builds the same key and the same id with its own copy of
//! [`AccountSegment::of`] and [`FileId`]; the test vectors in this module's tests are shared with
//! it.
//!
//! The port is **idempotent by content**, as the artifact store is: the same bytes put twice under
//! one key are one object. A store never accepts bytes that do not hash to their key, and never
//! returns bytes that do not ([`ArtifactError::Corrupt`]). It does not enforce a size limit
//! (the application does, before it calls) and does not decide who may read a file (the caller
//! builds the key from the caller's account).

use std::fmt;
use std::future::Future;
use std::str::FromStr;

use bytes::Bytes;
use orch_core::ThreadId;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::artifacts::{ArtifactError, ArtifactKey, ArtifactMeta, hex, unhex};

/// The prefix of every object key of a person's files.
pub const PERSON_FILES_PREFIX: &str = "files";

/// The prefix of every file id.
const ID_PREFIX: &str = "file-";

/// The length of a hyphenated UUID.
const UUID_CHARS: usize = 36;

/// The segment of an object key that stands for an account: the SHA-256 of the account id, in 64
/// lowercase hexadecimal digits.
///
/// It is made only by [`AccountSegment::of`], so a key cannot hold a raw account id, a `..` or a
/// separator.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AccountSegment(String);

impl AccountSegment {
    /// The segment of this account: `hex(sha256(account_id))`. The account id is the token's `sub`
    /// in the orchestrator, taken as its bytes, without trimming or case change.
    pub fn of(account_id: &str) -> Self {
        let digest: [u8; 32] = Sha256::digest(account_id.as_bytes()).into();
        AccountSegment(hex(&digest))
    }

    /// The 64 hexadecimal digits.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AccountSegment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Debug for AccountSegment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "AccountSegment({})", self.0)
    }
}

/// The id a call names a person's file by: the thread it was uploaded into and the SHA-256 of its
/// content, `file-<thread uuid>-<64 lowercase hex digits>`. It names no account.
///
/// [`FromStr`] is strict: it reads only the canonical text, matched whole by
/// `^file-[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}-[0-9a-f]{64}$`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FileId {
    thread: ThreadId,
    sha256: [u8; 32],
}

impl FileId {
    /// The id of the file with this hash in this thread.
    pub const fn new(thread: ThreadId, sha256: [u8; 32]) -> Self {
        FileId { thread, sha256 }
    }

    /// The thread the file was uploaded into.
    pub const fn thread(&self) -> ThreadId {
        self.thread
    }

    /// The SHA-256 of the content.
    pub const fn sha256(&self) -> &[u8; 32] {
        &self.sha256
    }

    /// The SHA-256 of the content as 64 lowercase hexadecimal digits.
    pub fn sha256_hex(&self) -> String {
        hex(&self.sha256)
    }

    /// Reads the canonical text of an id.
    ///
    /// # Errors
    /// [`ArtifactError::InvalidKey`] for anything else: another prefix, a UUID that is not
    /// lowercase and hyphenated, a hash that is not 64 lowercase hex digits, a missing or an extra
    /// part.
    pub fn parse(text: &str) -> Result<Self, ArtifactError> {
        let invalid = || ArtifactError::InvalidKey("expected file-<uuid>-<sha256 in hex>".into());
        let rest = text.strip_prefix(ID_PREFIX).ok_or_else(invalid)?;
        // Cut by length, not by `-`: the UUID holds hyphens of its own.
        let thread = rest.get(..UUID_CHARS).ok_or_else(invalid)?;
        let hash = rest
            .get(UUID_CHARS..)
            .and_then(|tail| tail.strip_prefix('-'))
            .ok_or_else(invalid)?;
        let uuid = Uuid::parse_str(thread).map_err(|_| invalid())?;
        // `Uuid::parse_str` also reads upper case, braces and URNs; only the canonical text is an id.
        if uuid.hyphenated().to_string() != thread {
            return Err(invalid());
        }
        Ok(FileId {
            thread: ThreadId(uuid),
            sha256: unhex(hash).ok_or_else(invalid)?,
        })
    }
}

impl fmt::Display for FileId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{ID_PREFIX}{}-{}", self.thread, self.sha256_hex())
    }
}

impl fmt::Debug for FileId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FileId({self})")
    }
}

impl FromStr for FileId {
    type Err = ArtifactError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        FileId::parse(text)
    }
}

/// The address of a person's file: an account and the file's id,
/// `files/<account segment>/<thread uuid>/<sha256>`.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PersonFileKey {
    account: AccountSegment,
    id: FileId,
}

impl PersonFileKey {
    /// The key of the file `id` of this account.
    pub const fn new(account: AccountSegment, id: FileId) -> Self {
        PersonFileKey { account, id }
    }

    /// The account the file belongs to.
    pub const fn account(&self) -> &AccountSegment {
        &self.account
    }

    /// The file's id.
    pub const fn id(&self) -> &FileId {
        &self.id
    }

    /// The thread the file was uploaded into.
    pub const fn thread(&self) -> ThreadId {
        self.id.thread
    }

    /// The same file of the same account, in another thread (a fork gives its own thread to what
    /// it inherits).
    #[must_use]
    pub fn in_thread(&self, thread: ThreadId) -> Self {
        PersonFileKey {
            account: self.account.clone(),
            id: FileId::new(thread, self.id.sha256),
        }
    }

    /// The directory that holds every file of `account`'s `thread`, as an object-key prefix with
    /// its trailing slash: `files/<account segment>/<thread uuid>/`.
    pub fn thread_prefix(account: &AccountSegment, thread: ThreadId) -> String {
        format!("{PERSON_FILES_PREFIX}/{account}/{thread}/")
    }

    /// The prefix that holds every file of `account`, with its trailing slash:
    /// `files/<account segment>/`.
    pub fn account_prefix(account: &AccountSegment) -> String {
        format!("{PERSON_FILES_PREFIX}/{account}/")
    }

    /// Reads the canonical text of a key.
    ///
    /// # Errors
    /// [`ArtifactError::InvalidKey`] for anything else: another prefix, more or fewer segments, an
    /// account segment that is not 64 lowercase hex digits, a UUID that is not lowercase and
    /// hyphenated, a hash that is not 64 lowercase hex digits.
    pub fn parse(text: &str) -> Result<Self, ArtifactError> {
        let invalid = || {
            ArtifactError::InvalidKey(
                "expected files/<account sha256 in hex>/<uuid>/<sha256 in hex>".into(),
            )
        };
        let mut parts = text.split('/');
        let (Some(PERSON_FILES_PREFIX), Some(account), Some(thread), Some(hash), None) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        ) else {
            return Err(invalid());
        };
        // Only the canonical digits are a segment; `hex` of what `unhex` read is that text.
        let digits = unhex(account).ok_or_else(invalid)?;
        let id = FileId::parse(&format!("{ID_PREFIX}{thread}-{hash}")).map_err(|_| invalid())?;
        Ok(PersonFileKey {
            account: AccountSegment(hex(&digits)),
            id,
        })
    }

    /// Checks what every store checks before it keeps anything: `meta` describes `bytes` (the size
    /// and the hash are the content's own), the key's hash is that hash, and the media type and
    /// file name are text a header can carry.
    ///
    /// # Errors
    /// [`ArtifactError::Invalid`], naming what disagrees (never the content).
    pub fn check(&self, meta: &ArtifactMeta, bytes: &[u8]) -> Result<(), ArtifactError> {
        meta.check(&ArtifactKey::new(self.id.thread, self.id.sha256), bytes)
    }
}

impl fmt::Display for PersonFileKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{PERSON_FILES_PREFIX}/{}/{}/{}",
            self.account,
            self.id.thread,
            self.id.sha256_hex()
        )
    }
}

impl fmt::Debug for PersonFileKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PersonFileKey({self})")
    }
}

impl FromStr for PersonFileKey {
    type Err = ArtifactError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        PersonFileKey::parse(text)
    }
}

/// One file of a listing ([`PersonFiles::list_account`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptPersonFile {
    /// Its key.
    pub key: PersonFileKey,
    /// The size of its content in bytes.
    pub size: u64,
    /// When it was last put or copied; `None` when the store cannot tell.
    pub kept_at: Option<jiff::Timestamp>,
}

/// Where the files a person attaches to messages are kept.
///
/// An implementation keeps them durably, never reads or writes outside its own root, never puts a
/// credential into an error, and never answers a key of one account with a file of another. Its
/// calls are those of [`ArtifactStore`](crate::ArtifactStore) that a person's files need, keyed by
/// [`PersonFileKey`]; its errors are [`ArtifactError`]s, so a caller classifies them as it does
/// the artifact store's.
pub trait PersonFiles: Send + Sync + 'static {
    /// Keeps `bytes` under `key`, with `meta` beside them.
    ///
    /// **Idempotent by content**: a file that is already there is the same file, and putting it
    /// again succeeds and changes only its meta, which becomes the one given, and its age, which starts again
    /// ([`list_older`](Self::list_older)): a device that still uses a file it sent long ago sends
    /// it again. Concurrent puts of one key all succeed and leave one whole object. When this returns `Ok` the file is durable and `get` finds it.
    ///
    /// # Errors
    /// [`ArtifactError::Invalid`] when `bytes` do not hash to `key` or `meta` does not describe
    /// them ([`PersonFileKey::check`]); the store's own errors otherwise.
    fn put(
        &self,
        key: &PersonFileKey,
        bytes: Bytes,
        meta: &ArtifactMeta,
    ) -> impl Future<Output = Result<(), ArtifactError>> + Send;

    /// What is kept of the file under `key` without its bytes; `None` when there is none.
    ///
    /// # Errors
    /// [`ArtifactError`] when the store cannot be reached or holds a meta it cannot read.
    fn head(
        &self,
        key: &PersonFileKey,
    ) -> impl Future<Output = Result<Option<ArtifactMeta>, ArtifactError>> + Send;

    /// The meta and the bytes of the file under `key`; `None` when there is none. A file is at most
    /// `max` bytes, so a caller never holds more than it chose to.
    ///
    /// # Errors
    /// [`ArtifactError::Invalid`] when the file is larger than `max` (nothing of it is returned);
    /// [`ArtifactError::Corrupt`] when what is kept does not hash to the key, and then no byte is
    /// returned; the store's own errors otherwise.
    fn get(
        &self,
        key: &PersonFileKey,
        max: u64,
    ) -> impl Future<Output = Result<Option<(ArtifactMeta, Bytes)>, ArtifactError>> + Send;

    /// Removes the file under `key`. Removing what is not there succeeds.
    ///
    /// # Errors
    /// [`ArtifactError`] when the store cannot be reached.
    fn delete(&self, key: &PersonFileKey)
    -> impl Future<Output = Result<(), ArtifactError>> + Send;

    /// Makes the file under `from` also the file of the same account in `to_thread`, with its
    /// meta, without the bytes passing through the caller (a fork gives its own thread to what it
    /// inherits). Copying twice is copying once.
    ///
    /// # Errors
    /// [`ArtifactError::NotFound`] when there is no file under `from`; the store's own errors
    /// otherwise.
    fn copy(
        &self,
        from: &PersonFileKey,
        to_thread: ThreadId,
    ) -> impl Future<Output = Result<(), ArtifactError>> + Send;

    /// Removes every file of `account`'s `thread`, and no other: not another thread's, not another
    /// account's in the same thread. Answers how many files were removed. Removing what is not
    /// there succeeds with `0`.
    ///
    /// # Errors
    /// [`ArtifactError`] when the store cannot be reached.
    fn delete_thread(
        &self,
        account: &AccountSegment,
        thread: ThreadId,
    ) -> impl Future<Output = Result<u64, ArtifactError>> + Send;

    /// Removes every file of `account`, and no other account's. Answers how many files were
    /// removed. Removing what is not there succeeds with `0`.
    ///
    /// # Errors
    /// [`ArtifactError`] when the store cannot be reached.
    fn delete_account(
        &self,
        account: &AccountSegment,
    ) -> impl Future<Output = Result<u64, ArtifactError>> + Send;

    /// The bytes `account` keeps in all its threads: the sizes of the files' contents, a file copied into a
    /// fork counted in each thread that holds it, the meta beside a file not counted. What the `fileStorage`
    /// limit reads. `0` for an account with no file; another account's files never count.
    ///
    /// # Errors
    /// [`ArtifactError`] when the store cannot be reached. Never `0` for a failure: the caller refuses.
    fn account_bytes(
        &self,
        account: &AccountSegment,
    ) -> impl Future<Output = Result<u64, ArtifactError>> + Send;

    /// The files `account` keeps, in `thread` alone when one is given, in key order: each with its size and when it was
    /// last put or copied. A name that is not a key is left out. Empty for an account with no file; another account's
    /// files are never in it.
    ///
    /// # Errors
    /// [`ArtifactError`] when the store cannot be reached. Never an empty or a partial list for a failure.
    fn list_account(
        &self,
        account: &AccountSegment,
        thread: Option<ThreadId>,
    ) -> impl Future<Output = Result<Vec<KeptPersonFile>, ArtifactError>> + Send;

    /// The files of every account that were last kept **before** `before`, in key order, strictly after the key `after`
    /// (from the start when `None`), at most `limit` of them: what the orphan sweep reads (`retention.orphanFilesDays`).
    ///
    /// The time is the store's own, of the last put or copy. A file whose time the store cannot tell is never returned, nor is
    /// a name that is not a key.
    ///
    /// # Errors
    /// [`ArtifactError::Unsupported`] for a store that cannot: the sweep then removes nothing; the store's own
    /// errors otherwise.
    fn list_older(
        &self,
        before: jiff::Timestamp,
        after: Option<&PersonFileKey>,
        limit: u32,
    ) -> impl Future<Output = Result<Vec<PersonFileKey>, ArtifactError>> + Send;
}

/// The files of a deployment that has no store for them: every call is
/// [`ArtifactError::NotConfigured`].
#[derive(Debug, Clone, Copy, Default)]
pub struct NoPersonFiles;

impl PersonFiles for NoPersonFiles {
    async fn put(
        &self,
        _key: &PersonFileKey,
        _bytes: Bytes,
        _meta: &ArtifactMeta,
    ) -> Result<(), ArtifactError> {
        Err(ArtifactError::NotConfigured)
    }

    async fn head(&self, _key: &PersonFileKey) -> Result<Option<ArtifactMeta>, ArtifactError> {
        Err(ArtifactError::NotConfigured)
    }

    async fn get(
        &self,
        _key: &PersonFileKey,
        _max: u64,
    ) -> Result<Option<(ArtifactMeta, Bytes)>, ArtifactError> {
        Err(ArtifactError::NotConfigured)
    }

    async fn delete(&self, _key: &PersonFileKey) -> Result<(), ArtifactError> {
        Err(ArtifactError::NotConfigured)
    }

    async fn copy(&self, _from: &PersonFileKey, _to_thread: ThreadId) -> Result<(), ArtifactError> {
        Err(ArtifactError::NotConfigured)
    }

    async fn delete_thread(
        &self,
        _account: &AccountSegment,
        _thread: ThreadId,
    ) -> Result<u64, ArtifactError> {
        Err(ArtifactError::NotConfigured)
    }

    async fn delete_account(&self, _account: &AccountSegment) -> Result<u64, ArtifactError> {
        Err(ArtifactError::NotConfigured)
    }

    async fn account_bytes(&self, _account: &AccountSegment) -> Result<u64, ArtifactError> {
        Err(ArtifactError::NotConfigured)
    }

    async fn list_account(
        &self,
        _account: &AccountSegment,
        _thread: Option<ThreadId>,
    ) -> Result<Vec<KeptPersonFile>, ArtifactError> {
        Err(ArtifactError::NotConfigured)
    }

    async fn list_older(
        &self,
        _before: jiff::Timestamp,
        _after: Option<&PersonFileKey>,
        _limit: u32,
    ) -> Result<Vec<PersonFileKey>, ArtifactError> {
        Err(ArtifactError::NotConfigured)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    /// Shared with the model gateway's `S3FileSource`: both sides must build the same key.
    /// `(account id, hex(sha256(account id)))`.
    const ACCOUNT_VECTORS: [(&str, &str); 3] = [
        (
            "alice",
            "2bd806c97f0e00af1a1fc3328fa763a9269723c8db8fac4f93af71db186d6e90",
        ),
        (
            "..",
            "5ec1f7e700f37c3d0b2981d04855fc34b94aaa15457b05ca571817442d228f81",
        ),
        (
            "user:123@example.com",
            "8e8b9e4960684f2ce3b9d97951785d5770a6ab84cf9a69ba89dba70c3b22e679",
        ),
    ];

    const THREAD: &str = "0190f3a2-7b1c-7d2e-8f40-5a6b7c8d9e0f";
    const HASH: &str = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";

    fn thread() -> ThreadId {
        ThreadId(Uuid::parse_str(THREAD).unwrap())
    }

    #[test]
    fn the_account_segment_is_the_hash_of_the_account_id() {
        for (account, digits) in ACCOUNT_VECTORS {
            assert_eq!(AccountSegment::of(account).as_str(), digits);
        }
        // not trimmed, not folded
        assert_ne!(AccountSegment::of("Alice"), AccountSegment::of("alice"));
        assert_ne!(AccountSegment::of("alice "), AccountSegment::of("alice"));
    }

    #[test]
    fn an_id_and_a_key_have_one_canonical_text() {
        let id: FileId = format!("file-{THREAD}-{HASH}").parse().unwrap();
        assert_eq!(id.to_string(), format!("file-{THREAD}-{HASH}"));
        assert_eq!(id.thread(), thread());
        assert_eq!(id.sha256_hex(), HASH);

        let key = PersonFileKey::new(AccountSegment::of("alice"), id);
        let text = format!("files/{}/{THREAD}/{HASH}", ACCOUNT_VECTORS[0].1);
        assert_eq!(key.to_string(), text);
        assert_eq!(text.parse::<PersonFileKey>().unwrap(), key);
        assert_eq!(key.thread(), thread());
        assert_eq!(
            PersonFileKey::thread_prefix(key.account(), thread()),
            format!("files/{}/{THREAD}/", ACCOUNT_VECTORS[0].1)
        );
        assert!(text.starts_with(&PersonFileKey::account_prefix(key.account())));
        assert!(text.starts_with(&PersonFileKey::thread_prefix(key.account(), thread())));
    }

    #[test]
    fn in_thread_changes_only_the_thread() {
        let key = PersonFileKey::new(AccountSegment::of("alice"), FileId::new(thread(), [7; 32]));
        let other = ThreadId(Uuid::from_u128(9));
        let moved = key.in_thread(other);
        assert_eq!(moved.account(), key.account());
        assert_eq!(moved.id().sha256(), key.id().sha256());
        assert_eq!(moved.thread(), other);
    }

    #[test]
    fn an_id_is_read_strictly() {
        let good = format!("file-{THREAD}-{HASH}");
        let upper_hash = good.to_uppercase().replace("FILE-", "file-");
        let braces = format!("file-{{{THREAD}}}-{HASH}");
        let urn = format!("file-urn:uuid:{THREAD}-{HASH}");
        let no_hyphens = format!("file-{}-{HASH}", THREAD.replace('-', ""));
        let short_hash = format!("file-{THREAD}-{}", &HASH[..63]);
        let long_hash = format!("file-{THREAD}-{HASH}0");
        let trailing = format!("{good}/");
        let spaced = format!(" {good}");
        let wrong_prefix = format!("File-{THREAD}-{HASH}");
        let no_prefix = format!("{THREAD}-{HASH}");
        let artifact = format!("threads/{THREAD}/{HASH}");
        let double = format!("file-{THREAD}--{HASH}");
        for bad in [
            upper_hash.as_str(),
            &braces,
            &urn,
            &no_hyphens,
            &short_hash,
            &long_hash,
            &trailing,
            &spaced,
            &wrong_prefix,
            &no_prefix,
            &artifact,
            &double,
            "",
            "file-",
            "file-é",
            "file-0190f3a2-7b1c-7d2e-8f40-5a6b7c8d9e0é-2cf24dba",
        ] {
            assert!(
                matches!(bad.parse::<FileId>(), Err(ArtifactError::InvalidKey(_))),
                "{bad:?} is not an id"
            );
        }
        assert!(good.parse::<FileId>().is_ok());
    }

    #[test]
    fn a_key_is_read_strictly() {
        let account = ACCOUNT_VECTORS[0].1;
        assert!(
            format!("files/{account}/{THREAD}/{HASH}")
                .parse::<PersonFileKey>()
                .is_ok()
        );
        let upper = account.to_uppercase();
        let short = &account[..63];
        for bad in [
            format!("files/{upper}/{THREAD}/{HASH}"),
            format!("files/{short}/{THREAD}/{HASH}"),
            format!("files/alice/{THREAD}/{HASH}"),
            format!("files/../{THREAD}/{HASH}"),
            format!("files/{account}/{THREAD}"),
            format!("files/{account}/{THREAD}/{HASH}/"),
            format!("files/{account}/{THREAD}/{HASH}/x"),
            format!("/files/{account}/{THREAD}/{HASH}"),
            format!("threads/{THREAD}/{HASH}"),
            format!("files/{account}/{}/{HASH}", THREAD.to_uppercase()),
            format!("files/{account}/{THREAD}/{}", HASH.to_uppercase()),
            format!("files/{account}/{THREAD}-{HASH}"),
            String::new(),
        ] {
            assert!(
                matches!(
                    bad.parse::<PersonFileKey>(),
                    Err(ArtifactError::InvalidKey(_))
                ),
                "{bad:?} is not a key"
            );
        }
    }

    #[test]
    fn a_person_file_key_does_not_parse_as_an_artifact_key_and_back() {
        let key = format!("files/{}/{THREAD}/{HASH}", ACCOUNT_VECTORS[0].1);
        assert!(ArtifactKey::parse(&key).is_err());
        assert!(PersonFileKey::parse(&format!("threads/{THREAD}/{HASH}")).is_err());
    }

    #[test]
    fn check_holds_what_a_store_must_hold() {
        let bytes = b"hello";
        let meta = ArtifactMeta::of("text/plain", None, bytes);
        let key = PersonFileKey::new(
            AccountSegment::of("alice"),
            FileId::new(thread(), meta.sha256),
        );
        assert_eq!(meta.sha256, unhex(HASH).unwrap());
        key.check(&meta, bytes).unwrap();
        assert!(matches!(
            key.check(&meta, b"hellp"),
            Err(ArtifactError::Invalid(_))
        ));
        let other = PersonFileKey::new(AccountSegment::of("alice"), FileId::new(thread(), [1; 32]));
        assert!(matches!(
            other.check(&meta, bytes),
            Err(ArtifactError::Invalid(_))
        ));
    }

    #[test]
    fn debug_names_the_key_and_no_bytes() {
        let key = PersonFileKey::new(AccountSegment::of("alice"), FileId::new(thread(), [0; 32]));
        let text = format!("{key:?}");
        assert!(text.starts_with("PersonFileKey(files/"), "{text}");
        assert!(!text.contains("alice"));
    }
}
