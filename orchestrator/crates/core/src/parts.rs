//! The typed parts of a person's message (ADR 0128).
//!
//! A message keeps the person's words as its text and gains a list of parts beside it: small JSON
//! data (the pages a browser handed over, say) and files (an image, a PDF, a text file). The log
//! keeps **references**, never bytes: a file part names its content by hash, as [`FileRef`] does
//! for the files an agent makes (ADR 0032), and the bytes live in the artifact store.
//!
//! This module is pure. [`check_parts`] looks at the parts as the person sent them and holds the
//! owner's limits; it reads no file and no store. What needs I/O (that a named file exists, that
//! its bytes sniff as the type it claims) is the application's, before it commits.
//!
//! [`FileRef`]: crate::FileRef

use serde::{Deserialize, Serialize};

use crate::error::{Classify, ErrorClass};

/// The most parts one message may carry.
pub const MAX_PARTS: usize = 16;

/// The most of them that may be files.
pub const MAX_FILE_PARTS: usize = 10;

/// The most bytes one data part may hold, in its compact JSON form.
pub const MAX_DATA_PART_BYTES: usize = 8 * 1024;

/// The most bytes all the data parts of a message may hold together.
pub const MAX_DATA_BYTES: usize = 32 * 1024;

/// The most bytes one file may have: any file, an image included (ADR 0128, amended).
pub const MAX_FILE_BYTES: u64 = 10 * 1024 * 1024;

/// The most bytes all the files of a message may have together (ADR 0128, amended).
pub const MAX_FILES_BYTES: u64 = 100 * 1024 * 1024;

/// The most bytes a file name may have, as an artifact's name may.
pub const MAX_FILENAME_BYTES: usize = 255;

/// One typed part of a person's message, as the `user_message` event keeps it (`data.parts`,
/// omitted when a message has none).
///
/// The enum is closed: a new kind of part is a new variant, and every `match` on it stops
/// compiling until it decides what to do (ADR 0004).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum MessagePart {
    /// A small JSON object of a stated media type: `application/json` or `application/<x>+json`.
    Data {
        /// The media type of `data`.
        media_type: String,
        /// The object itself. It is part of the log, so it is small ([`MAX_DATA_PART_BYTES`]).
        data: serde_json::Value,
    },
    /// A file in the person's files, named by the hash of its content. It is at
    /// `files/<account>/<thread>/<sha256>`, and a call names it `file-<thread>-<sha256>`, the
    /// thread being the event's (ADR 0128, amended).
    File {
        /// The SHA-256 of the content: 64 lowercase hexadecimal digits.
        sha256: String,
        /// The size in bytes.
        size: u64,
        /// The media type of the bytes: `type/subtype` in lower case, with no parameters.
        media_type: String,
        /// The name the person's screen gave it, reduced to one name (no path, no control
        /// character).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        filename: Option<String>,
    },
}

impl MessagePart {
    /// The file's hash, when this part is a file.
    pub fn file_sha256(&self) -> Option<&str> {
        match self {
            MessagePart::File { sha256, .. } => Some(sha256),
            MessagePart::Data { .. } => None,
        }
    }
}

/// Why a list of parts was refused. Nothing is written for a refused message. The enum is closed
/// and every variant is [`ErrorClass::Invalid`]: the same input never succeeds.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PartsRefusal {
    /// More than [`MAX_PARTS`] parts.
    #[error("a message may have at most {max} parts")]
    TooMany {
        /// The limit.
        max: usize,
    },
    /// More than [`MAX_FILE_PARTS`] file parts.
    #[error("a message may have at most {max} files")]
    TooManyFiles {
        /// The limit.
        max: usize,
    },
    /// A data part whose `data` is not a JSON object.
    #[error("a data part must be a JSON object")]
    DataNotObject,
    /// A data part whose media type is neither `application/json` nor `application/<x>+json`.
    #[error("a data part must be application/json or application/<x>+json")]
    DataMediaType,
    /// One data part, or all of them together, over their limit.
    #[error("the data of a message may hold at most {max} bytes")]
    DataTooLarge {
        /// The limit that was passed: [`MAX_DATA_PART_BYTES`] for one part, [`MAX_DATA_BYTES`]
        /// for all of them.
        max: usize,
    },
    /// A file part whose hash is not 64 lowercase hexadecimal digits.
    #[error("a file's hash must be 64 lowercase hexadecimal digits")]
    BadHash,
    /// A file part whose media type is not `type/subtype` in lower case with no parameters.
    #[error("a file's media type must be type/subtype in lower case")]
    BadMediaType,
    /// A file part whose name is empty, has a path part, a control or direction-changing
    /// character, or is too long.
    #[error("a file's name must be one plain name of at most {MAX_FILENAME_BYTES} bytes")]
    BadFilename,
    /// A file named twice in one message.
    #[error("a message may name the same file only once")]
    SameFileTwice,
    /// One file over [`MAX_FILE_BYTES`].
    #[error("a file may have at most {max} bytes")]
    FileTooLarge {
        /// The limit.
        max: u64,
    },
    /// The files of a message, together, over [`MAX_FILES_BYTES`].
    #[error("the files of a message may have at most {max} bytes together")]
    FilesTooLarge {
        /// The limit.
        max: u64,
    },
}

impl Classify for PartsRefusal {
    fn class(&self) -> ErrorClass {
        match self {
            PartsRefusal::TooMany { .. }
            | PartsRefusal::TooManyFiles { .. }
            | PartsRefusal::DataNotObject
            | PartsRefusal::DataMediaType
            | PartsRefusal::DataTooLarge { .. }
            | PartsRefusal::BadHash
            | PartsRefusal::BadMediaType
            | PartsRefusal::BadFilename
            | PartsRefusal::SameFileTwice
            | PartsRefusal::FileTooLarge { .. }
            | PartsRefusal::FilesTooLarge { .. } => ErrorClass::Invalid,
        }
    }
}

/// Checks the parts of one message against the owner's limits (ADR 0128, decision 2 and its
/// amendment). No I/O: whether a named file is in the store, and whether its bytes are the type it
/// claims, are the application's to check before it commits.
///
/// The size of a data part is its compact JSON form, with the keys in order (what the log keeps
/// is the same value, so the size does not depend on how the person's client spaced it).
///
/// # Errors
///
/// The first [`PartsRefusal`] found, in the order of the parts.
pub fn check_parts(parts: &[MessagePart]) -> Result<(), PartsRefusal> {
    if parts.len() > MAX_PARTS {
        return Err(PartsRefusal::TooMany { max: MAX_PARTS });
    }
    let mut files = 0_usize;
    let mut file_bytes = 0_u64;
    let mut data_bytes = 0_usize;
    let mut seen: Vec<&str> = Vec::new();
    for part in parts {
        match part {
            MessagePart::Data { media_type, data } => {
                if !is_json_media_type(media_type) {
                    return Err(PartsRefusal::DataMediaType);
                }
                if !data.is_object() {
                    return Err(PartsRefusal::DataNotObject);
                }
                let size = data_size(data);
                // The answer to a question set has its own limit, the contract's 16 KiB
                // (`questions/v1`, section 4), checked again with the set by the application.
                if media_type == crate::QUESTIONS_ANSWER_MEDIA_TYPE {
                    if size > adam_questions::limits::MAX_ANSWER_BYTES {
                        return Err(PartsRefusal::DataTooLarge {
                            max: adam_questions::limits::MAX_ANSWER_BYTES,
                        });
                    }
                    continue;
                }
                if size > MAX_DATA_PART_BYTES {
                    return Err(PartsRefusal::DataTooLarge {
                        max: MAX_DATA_PART_BYTES,
                    });
                }
                data_bytes = data_bytes.saturating_add(size);
                if data_bytes > MAX_DATA_BYTES {
                    return Err(PartsRefusal::DataTooLarge {
                        max: MAX_DATA_BYTES,
                    });
                }
            }
            MessagePart::File {
                sha256,
                size,
                media_type,
                filename,
            } => {
                files += 1;
                if files > MAX_FILE_PARTS {
                    return Err(PartsRefusal::TooManyFiles {
                        max: MAX_FILE_PARTS,
                    });
                }
                if !is_sha256(sha256) {
                    return Err(PartsRefusal::BadHash);
                }
                if !is_media_type(media_type) {
                    return Err(PartsRefusal::BadMediaType);
                }
                if filename.as_deref().is_some_and(|name| !is_plain_name(name)) {
                    return Err(PartsRefusal::BadFilename);
                }
                if *size > MAX_FILE_BYTES {
                    return Err(PartsRefusal::FileTooLarge {
                        max: MAX_FILE_BYTES,
                    });
                }
                file_bytes = file_bytes.saturating_add(*size);
                if file_bytes > MAX_FILES_BYTES {
                    return Err(PartsRefusal::FilesTooLarge {
                        max: MAX_FILES_BYTES,
                    });
                }
                if seen.contains(&sha256.as_str()) {
                    return Err(PartsRefusal::SameFileTwice);
                }
                seen.push(sha256);
            }
        }
    }
    Ok(())
}

/// The bytes of a JSON value in its compact form. `serde_json` keeps the keys in order, and
/// writing a value cannot fail, so the `unwrap_or` is never taken.
fn data_size(data: &serde_json::Value) -> usize {
    serde_json::to_string(data).map_or(usize::MAX, |s| s.len())
}

fn is_sha256(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// `application/json` or `application/<x>+json`, in lower case, with no parameters.
fn is_json_media_type(text: &str) -> bool {
    if text == "application/json" {
        return true;
    }
    text.strip_prefix("application/")
        .and_then(|subtype| subtype.strip_suffix("+json"))
        .is_some_and(|x| !x.is_empty() && is_token(x))
}

/// `type/subtype` in lower case, each half a token, no parameters.
fn is_media_type(text: &str) -> bool {
    text.len() <= 255
        && text
            .split_once('/')
            .is_some_and(|(kind, sub)| is_token(kind) && is_token(sub))
}

/// A non-empty run of the characters a media type's halves may have, in lower case.
fn is_token(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"!#$&-^_.+".contains(&b))
}

/// One name that needs no cleaning: what the application's `clean_filename` would return
/// unchanged. No separator, no control or direction-changing character, no space or dot at an
/// end, at most [`MAX_FILENAME_BYTES`] bytes, not empty.
fn is_plain_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_FILENAME_BYTES
        && !name.starts_with([' ', '.'])
        && !name.ends_with([' ', '.'])
        && !name.chars().any(|c| {
            c == '/'
                || c == '\\'
                || c.is_control()
                || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}')
        })
}
