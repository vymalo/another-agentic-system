//! `POST /api/search/threads` (`searchThreads`, ADR 0068): a person searches their own threads.
//!
//! The rules are `docs/api/thread-search-v1.md` and `orch_core::search`; the store is only the index
//! ([`orch_ports::ThreadSearch`]). This module reads the request, decides the terms (the only text of a
//! query that goes anywhere), asks the application, cuts the snippets and writes the page. What is between
//! the words of a request and the page is [`search_page`], which the MCP server's `search_threads` calls too
//! (ADR 0019), so the two surfaces cannot disagree.
//!
//! **The words of a query are in no log line, no trace and no error text**: the route is a `POST` so they
//! are in no URL, a body that does not parse answers fixed words (never the parser's, which may quote the
//! value), and the one line this module logs says how many terms and results there were.

use axum::Json;
use axum::body::Bytes;
use axum::extract::{Extension, Request, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE, RETRY_AFTER};
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use orch_app::{App, AppError, Permission};
use orch_core::ThreadId;
use orch_core::search::{
    MAX_QUERY_LENGTH, MAX_TERMS, QueryError, SearchRole, SearchTerms, Snippet, snippet,
};
use orch_ports::{
    ArchivedFilter, Ports, Principal, SearchPosition, SearchRank, SearchRequest, StoreError,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::ApiState;
use crate::problem::{ApiError, Problem};
use crate::routes::thread_view;

type ApiResult<T> = Result<T, ApiError>;

/// The most threads a page holds.
const MAX_LIMIT: i64 = 50;
/// The default page.
const DEFAULT_LIMIT: u32 = 20;
/// The longest cursor accepted: longer cannot be one this server made.
const MAX_CURSOR_BYTES: usize = 512;
/// The largest body: a query is at most 200 characters.
const MAX_BODY_BYTES: usize = 16 * 1024;
/// What a client is told to wait when the store could not answer, in seconds.
const RETRY_AFTER_UNAVAILABLE: u64 = 5;
/// What a client is told to wait when this process is already running as many searches as it runs
/// ([`orch_app::MAX_CONCURRENT_SEARCHES`]), in seconds.
const RETRY_AFTER_BUSY: u64 = 1;

/// `search` of `GET /api/config`: its presence is the capability, its numbers what is enforced.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SearchCapability {
    max_query_length: usize,
    max_terms: usize,
}

impl Default for SearchCapability {
    fn default() -> Self {
        SearchCapability {
            max_query_length: MAX_QUERY_LENGTH,
            max_terms: MAX_TERMS,
        }
    }
}

/// A member that is there is its type: `null` is not absent, it is the wrong type, as for any other.
fn not_null<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

/// The body of the request: only these members, each of its type, none twice (serde refuses a member that
/// appears twice), whatever else is a 400. `limit` is a JSON integer literal: `20.0` and `2e1` are not.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SearchBody {
    q: String,
    #[serde(default, deserialize_with = "not_null")]
    limit: Option<i64>,
    #[serde(default, deserialize_with = "not_null")]
    cursor: Option<String>,
    #[serde(default, deserialize_with = "not_null")]
    archived: Option<String>,
    #[serde(default, deserialize_with = "not_null")]
    branches: Option<String>,
}

/// A 400 with the code `bad_request` and fixed words.
fn bad_request(detail: &str) -> ApiError {
    Problem::bad_request(detail).with_code("bad_request").into()
}

/// A search as a surface read it, before its rules are checked.
#[derive(Clone, Copy)]
pub struct SearchQuery<'a> {
    /// What the person typed.
    pub q: &'a str,
    /// Threads per page: 1 to 50, 20 when absent.
    pub limit: Option<i64>,
    /// The `next` of the page before.
    pub cursor: Option<&'a str>,
    /// `include` (the default), `exclude` or `only`.
    pub archived: Option<&'a str>,
    /// `include`, or absent for no branches.
    pub branches: Option<&'a str>,
}

/// Why a search has no page. No variant holds a word of the query.
#[derive(Debug)]
pub enum SearchRefusal {
    /// The request breaks a rule of the contract.
    Invalid {
        /// `query_empty`, `query_too_long`, `bad_cursor` or `bad_request`.
        code: &'static str,
        /// The rule, in fixed words.
        detail: String,
    },
    /// The store could not answer, or this process runs as many searches as it runs.
    Unavailable {
        /// When to ask again.
        retry_after_secs: u64,
    },
    /// What the application refused.
    App(AppError),
}

impl SearchRefusal {
    fn bad_request(detail: &str) -> Self {
        SearchRefusal::Invalid {
            code: "bad_request",
            detail: detail.to_owned(),
        }
    }
}

impl From<QueryError> for SearchRefusal {
    fn from(error: QueryError) -> Self {
        SearchRefusal::Invalid {
            code: error.code(),
            detail: error.to_string(),
        }
    }
}

/// The request as a JSON body: media type exactly `application/json` (parameters such as `charset` are
/// allowed, case does not matter; `application/problem+json` and the like are not) or 415, a body of at
/// most [`MAX_BODY_BYTES`], and fixed words for whatever does not parse.
async fn read_body(request: Request) -> Result<SearchBody, ApiError> {
    let json = request
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .is_some_and(|essence| essence.trim().eq_ignore_ascii_case("application/json"));
    if !json {
        return Err(Problem::new(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "the body is application/json",
        )
        .into());
    }
    let bytes: Bytes = axum::body::to_bytes(request.into_body(), MAX_BODY_BYTES)
        .await
        .map_err(|_| bad_request("the request is too large or could not be read"))?;
    serde_json::from_slice(&bytes)
        .map_err(|_| bad_request("the body is not a search request: `q` and optionally `limit`, `cursor`, `archived`, `branches`"))
}

/// What a cursor is: where the page before ended, and which request it was for.
fn fingerprint(terms: &SearchTerms, archived: ArchivedFilter, edits: bool) -> String {
    let mut hash = Sha256::new();
    for term in terms.as_slice() {
        hash.update(term.as_bytes());
        hash.update([0x1f]);
    }
    hash.update(match archived {
        ArchivedFilter::Exclude => b"exclude".as_slice(),
        ArchivedFilter::Only => b"only".as_slice(),
        ArchivedFilter::Include => b"include".as_slice(),
    });
    hash.update([u8::from(edits)]);
    let bytes = hash.finalize();
    bytes.iter().take(8).fold(String::new(), |mut out, b| {
        out.push_str(&format!("{b:02x}"));
        out
    })
}

fn encode_cursor(position: SearchPosition, fingerprint: &str) -> String {
    format!(
        "v1-{}-{}-{fingerprint}",
        position.rank.number(),
        position.thread
    )
}

fn decode_cursor(cursor: &str, fingerprint: &str) -> Option<SearchPosition> {
    if cursor.len() > MAX_CURSOR_BYTES {
        return None;
    }
    let rest = cursor.strip_prefix("v1-")?;
    let (rank_text, rest) = rest.split_once('-')?;
    // a UUID has hyphens itself: the fingerprint is what follows the last one
    let (thread_text, print) = rest.rsplit_once('-')?;
    (print == fingerprint).then_some(())?;
    // a position and nothing else: a rank 0 to 2 and a thread id, each in the one form this server writes
    let rank: u8 = rank_text.parse().ok()?;
    let thread: ThreadId = thread_text.parse().ok()?;
    (rank.to_string() == rank_text && thread.to_string() == thread_text).then_some(())?;
    Some(SearchPosition {
        rank: SearchRank::from_number(rank)?,
        thread,
    })
}

#[derive(Serialize)]
struct Query {
    terms: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Hit {
    field: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    seq: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    role: Option<SearchRole>,
    #[serde(skip_serializing_if = "Option::is_none")]
    at: Option<jiff::Timestamp>,
    snippet: Snippet,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ThreadHit {
    thread: serde_json::Value,
    rank: u8,
    hits: Vec<Hit>,
    message_hits: u32,
}

/// A page of results, the contract's `ThreadSearchPage`. It holds a person's words: never logged, never cached.
#[derive(Serialize)]
pub struct SearchPage {
    query: Query,
    results: Vec<ThreadHit>,
    #[serde(skip_serializing_if = "Option::is_none")]
    next: Option<String>,
}

/// 503 `search_unavailable` with `Retry-After` in seconds: the store could not answer, or this process
/// is running as many searches as it runs.
fn unavailable(retry_after_secs: u64) -> Response {
    let mut response = Problem::new(StatusCode::SERVICE_UNAVAILABLE, "search is unavailable now")
        .with_code("search_unavailable")
        .into_response();
    let headers = response.headers_mut();
    headers.insert(RETRY_AFTER, HeaderValue::from(retry_after_secs));
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// 429 for a search the limiter holds back, with `Retry-After`.
fn rate_limited(retry_after_secs: u64) -> Response {
    let mut response = Problem::new(
        StatusCode::TOO_MANY_REQUESTS,
        "too many searches: try again shortly",
    )
    .with_code("rate_limited")
    .into_response();
    let headers = response.headers_mut();
    headers.insert(RETRY_AFTER, HeaderValue::from(retry_after_secs));
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// `POST /api/search/threads` (`searchThreads`): see the module's docs and `docs/api/thread-search-v1.md`.
///
/// **Limited per person** ([`crate::ApiConfig::search_limits`], a burst of 20 and then two a second, in this
/// process): 429 with `Retry-After` and `code: rate_limited`, before anything else is looked at. 400 with
/// `query_empty`, `query_too_long`, `bad_cursor` or `bad_request`; 415 for a body that is not JSON; 403
/// without `thread.read`; 503 `search_unavailable` when the store could not answer.
pub(crate) async fn search_threads<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    request: Request,
) -> ApiResult<Response> {
    if let Err(limited) = state.search.admit(&principal.user) {
        return Ok(rate_limited(limited.retry_after_secs));
    }
    // who may search is decided before anything of the request is read
    if !state.app.access(&principal).has(Permission::ThreadRead) {
        return Err(AppError::missing_permission(Permission::ThreadRead).into());
    }
    let body = read_body(request).await?;
    let query = SearchQuery {
        q: &body.q,
        limit: body.limit,
        cursor: body.cursor.as_deref(),
        archived: body.archived.as_deref(),
        branches: body.branches.as_deref(),
    };
    let page = match search_page(&state.app, &principal, &query).await {
        Ok(page) => page,
        Err(SearchRefusal::Invalid { code, detail }) => {
            return Err(Problem::bad_request(detail).with_code(code).into());
        }
        Err(SearchRefusal::Unavailable { retry_after_secs }) => {
            return Ok(unavailable(retry_after_secs));
        }
        Err(SearchRefusal::App(error)) => return Err(error.into()),
    };
    let mut response = Json(page).into_response();
    // a person's words: never kept by a cache
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

/// One page of `principal`'s own threads that match `query`, by the rules of `docs/api/thread-search-v1.md`.
/// The caller limits how often a person asks ([`crate::AuthorizeLimiter`]); how many searches run at once is
/// bounded here, for every surface of the process together.
///
/// # Errors
/// [`SearchRefusal`]; roles without `thread.read` are refused before the query is looked at.
pub async fn search_page<P: Ports>(
    app: &App<P>,
    principal: &Principal,
    query: &SearchQuery<'_>,
) -> Result<SearchPage, SearchRefusal> {
    if !app.access(principal).has(Permission::ThreadRead) {
        return Err(SearchRefusal::App(AppError::missing_permission(
            Permission::ThreadRead,
        )));
    }
    let terms = SearchTerms::parse(query.q)?;
    let limit = query.limit.unwrap_or(i64::from(DEFAULT_LIMIT));
    if !(1..=MAX_LIMIT).contains(&limit) {
        return Err(SearchRefusal::bad_request(
            "`limit` must be between 1 and 50",
        ));
    }
    let limit = u32::try_from(limit).unwrap_or(DEFAULT_LIMIT);
    let archived = match query.archived {
        None | Some("include") => ArchivedFilter::Include,
        Some("exclude") => ArchivedFilter::Exclude,
        Some("only") => ArchivedFilter::Only,
        Some(_) => {
            return Err(SearchRefusal::bad_request(
                "`archived` must be `exclude`, `only` or `include`",
            ));
        }
    };
    let include_edits = match query.branches {
        None => false,
        Some("include") => true,
        Some(_) => return Err(SearchRefusal::bad_request("`branches` must be `include`")),
    };
    let print = fingerprint(&terms, archived, include_edits);
    let after = match query.cursor {
        None => None,
        Some(cursor) => {
            Some(
                decode_cursor(cursor, &print).ok_or_else(|| SearchRefusal::Invalid {
                    code: "bad_cursor",
                    detail: "the cursor is not the `next` of a page of this request".to_owned(),
                })?,
            )
        }
    };
    let asked = SearchRequest {
        terms: terms.clone(),
        archived,
        include_edits,
        after,
        limit,
    };
    // one bound for every surface of this process: over it, at once, no queue
    let Some(_slot) = app.search_slot() else {
        tracing::warn!("a search was refused: this process is running the most it runs at once");
        return Err(SearchRefusal::Unavailable {
            retry_after_secs: RETRY_AFTER_BUSY,
        });
    };
    let rows = match app.search_threads(principal, &asked).await {
        Ok(rows) => rows,
        Err(AppError::Store(StoreError::Unavailable { source })) => {
            // The cause is logged, never sent; and nothing of the query is in it.
            tracing::warn!(error = %source, "a search could not be answered");
            return Err(SearchRefusal::Unavailable {
                retry_after_secs: RETRY_AFTER_UNAVAILABLE,
            });
        }
        Err(other) => return Err(SearchRefusal::App(other)),
    };
    let next = rows.more.then(|| rows.rows.last()).flatten().map(|last| {
        encode_cursor(
            SearchPosition {
                rank: last.rank,
                thread: last.thread.id,
            },
            &print,
        )
    });
    let results: Vec<ThreadHit> = rows
        .rows
        .iter()
        .map(|row| {
            let mut hits = Vec::new();
            // the title and the description are the thread's own words; the snippet is cut by the rules
            // of the page, so a hit exists only where the words really match
            if let Some(found) = snippet_if_matching(&row.thread.title, &terms) {
                hits.push(Hit {
                    field: "title",
                    seq: None,
                    role: None,
                    at: None,
                    snippet: found,
                });
            }
            if let Some(found) = row
                .thread
                .description
                .as_deref()
                .and_then(|d| snippet_if_matching(d, &terms))
            {
                hits.push(Hit {
                    field: "description",
                    seq: None,
                    role: None,
                    at: None,
                    snippet: found,
                });
            }
            for message in &row.messages {
                if let Some(found) = snippet_if_matching(&message.text, &terms) {
                    hits.push(Hit {
                        field: "message",
                        seq: Some(message.seq),
                        role: Some(message.role),
                        at: Some(message.at),
                        snippet: found,
                    });
                }
            }
            ThreadHit {
                thread: thread_view(app, &row.thread, false),
                rank: row.rank.number(),
                hits,
                message_hits: row.message_hits,
            }
        })
        .collect();
    // how many terms and how many threads: nothing of what was typed
    tracing::debug!(
        terms = terms.len(),
        results = results.len(),
        "threads searched"
    );
    Ok(SearchPage {
        query: Query {
            terms: terms.as_slice().to_vec(),
        },
        results,
        next,
    })
}

/// The snippet of `text` when it matches every term (a document matches only as a whole).
fn snippet_if_matching(text: &str, terms: &SearchTerms) -> Option<Snippet> {
    if terms.matches(text) {
        snippet(text, terms)
    } else {
        None
    }
}
