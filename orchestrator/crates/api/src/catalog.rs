//! `GET` and `HEAD /.well-known/api-catalog`: the public catalogue of the APIs this deployment serves
//! (ADR 0117, RFC 9727), outside sign-in.
//!
//! The binary reads the `catalog` section of the configuration file (or derives one), turns it into a
//! [`CatalogSpec`] and builds a [`Catalog`]: the whole answer, written once at start, so a request copies a
//! few hundred bytes. [`ApiConfig::catalog`](crate::ApiConfig::catalog) mounts it **beside** the identity layer,
//! never under it: the catalogue lists links and never data, and a client reads it before it has a token.
//! The rules of [`Catalog::new`] refuse a link that names an operator path (`admin`, `internal`, `metrics`,
//! `debug`, `pprof`, `actuator`), carries credentials or a fragment, or an anchor with a query. A refusal
//! names the key and never the value. The shape is in `docs/api/api-catalog.md`.

use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::Request;
use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, Method, Response, StatusCode, header};
use axum::middleware::{Next, from_fn_with_state};
use axum::response::IntoResponse;
use axum::routing::any;
use serde::Serialize;
use sha2::{Digest, Sha256};
use url::Url;

use crate::limiter::{LinkKey, PublicLimiter, Refusal};
use crate::problem::Problem;

/// The key the catalogue is limited under (see [`router`]).
const LIMIT_KEY: &str = "api-catalog";

/// The path the catalogue is served on (RFC 9727, section 2).
pub const WELL_KNOWN_PATH: &str = "/.well-known/api-catalog";
/// The media type of the document (RFC 9727, section 4.2).
pub const MEDIA_TYPE: &str = "application/linkset+json";
/// The profile that marks a Linkset as an API catalogue (RFC 9727, section 4.2).
pub const PROFILE: &str = "https://www.rfc-editor.org/info/rfc9727";
/// How long a client may keep the answer when the file does not say: five minutes.
pub const DEFAULT_MAX_AGE_SECS: u64 = 300;
/// The longest `maxAgeSecs` a file may set: one day.
pub const MAX_AGE_LIMIT_SECS: u64 = 86_400;

/// Path segments a public catalogue never links to.
const INTERNAL_SEGMENTS: [&str; 6] = ["admin", "internal", "metrics", "debug", "pprof", "actuator"];

/// A rule of the `catalog` block that the file breaks: the key, and why. Never the value.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{key}: {reason}")]
pub struct CatalogError {
    /// The key in the file, such as `catalog.apis[1].status[0].href`.
    pub key: String,
    /// What is wrong, in a fixed sentence.
    pub reason: String,
}

impl CatalogError {
    fn new(key: impl Into<String>, reason: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            reason: reason.into(),
        }
    }
}

/// `catalog`: what the service publishes at `/.well-known/api-catalog`.
#[derive(Clone, Debug)]
pub struct CatalogSpec {
    /// The public origin: `https://host[:port]`, no path. It makes every `/path` in this block absolute.
    pub base_url: String,
    /// The APIs, one entry for each version of each. At least one.
    pub apis: Vec<ApiSpec>,
    /// Other catalogues this one points to (`api-catalog`, RFC 9727 section 4.3).
    pub catalogs: Vec<String>,
    /// Seconds a client may keep the answer (default 300, at most 86400).
    pub max_age_secs: Option<u64>,
}

/// One API: a context of the Linkset.
#[derive(Clone, Debug)]
pub struct ApiSpec {
    /// The API's root: an absolute URL or a `/path` on `baseUrl`. No query, no fragment.
    pub anchor: String,
    /// A name a person reads, 1 to 120 characters.
    pub title: String,
    /// `service-desc`: the machine-readable description (an OpenAPI document).
    pub service_desc: Vec<LinkSpec>,
    /// `service-doc`: the documentation a person reads.
    pub service_doc: Vec<LinkSpec>,
    /// `status`: the health endpoint. Required.
    pub status: Vec<LinkSpec>,
    /// `service-meta`: other machine-readable metadata.
    pub service_meta: Vec<LinkSpec>,
}

/// One link target.
#[derive(Clone, Debug)]
pub struct LinkSpec {
    /// An absolute URL or a `/path` on `baseUrl`.
    pub href: String,
    /// The media type of the target, if known.
    pub media_type: Option<String>,
    /// A short label.
    pub title: Option<String>,
}

#[derive(Serialize)]
struct Linkset {
    linkset: Vec<Context>,
}

/// A link context object. An empty relation is left out (RFC 9264 allows no empty array).
#[derive(Serialize, Default)]
struct Context {
    anchor: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    item: Vec<Target>,
    #[serde(rename = "api-catalog", skip_serializing_if = "Vec::is_empty")]
    api_catalog: Vec<Target>,
    #[serde(rename = "service-desc", skip_serializing_if = "Vec::is_empty")]
    service_desc: Vec<Target>,
    #[serde(rename = "service-doc", skip_serializing_if = "Vec::is_empty")]
    service_doc: Vec<Target>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    status: Vec<Target>,
    #[serde(rename = "service-meta", skip_serializing_if = "Vec::is_empty")]
    service_meta: Vec<Target>,
}

#[derive(Serialize)]
struct Target {
    href: String,
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    media_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<String>,
}

struct Resolver<'a> {
    origin: &'a Url,
    errors: &'a mut Vec<CatalogError>,
}

impl Resolver<'_> {
    fn refuse(&mut self, key: &str, reason: &str) -> Option<String> {
        self.errors.push(CatalogError::new(key, reason));
        None
    }

    /// Resolve `raw` against the origin; `query` says whether a query string is allowed (a link may, an anchor may not).
    fn resolve(&mut self, key: &str, raw: &str, query: bool) -> Option<String> {
        let raw = raw.trim();
        if raw.is_empty() {
            return self.refuse(key, "must not be empty");
        }
        let text = if raw.starts_with('/') && !raw.starts_with("//") {
            format!("{}{raw}", self.origin.as_str().trim_end_matches('/'))
        } else {
            raw.to_owned()
        };
        let Ok(url) = Url::parse(&text) else {
            return self.refuse(key, "expected an absolute http(s) URL or a /path");
        };
        if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
            return self.refuse(key, "expected an absolute http(s) URL or a /path");
        }
        if !url.username().is_empty() || url.password().is_some() {
            return self.refuse(key, "must not carry credentials");
        }
        if url.fragment().is_some() {
            return self.refuse(key, "must not carry a fragment");
        }
        if !query && url.query().is_some() {
            return self.refuse(key, "must not carry a query");
        }
        let internal = url.path_segments().is_some_and(|mut segments| {
            segments.any(|segment| {
                INTERNAL_SEGMENTS
                    .iter()
                    .any(|name| segment.eq_ignore_ascii_case(name))
            })
        });
        if internal {
            return self.refuse(
                key,
                "names an internal path, which a public catalogue never lists",
            );
        }
        Some(url.to_string())
    }
}

fn media_type_ok(media_type: &str) -> bool {
    media_type.contains('/')
        && media_type.len() <= 120
        && media_type.chars().all(|c| c.is_ascii_graphic() || c == ' ')
}

struct Document {
    own: String,
    linkset: Linkset,
    max_age: u64,
}

impl CatalogSpec {
    /// `under` is the base path the catalogue is served under (`server.basePath`; empty at the root).
    fn build(&self, prefix: &str, under: &str) -> Result<Document, Vec<CatalogError>> {
        let mut errors = Vec::new();
        let Some(origin) = self.origin(prefix, &mut errors) else {
            return Err(errors);
        };
        if self.apis.is_empty() {
            errors.push(CatalogError::new(
                format!("{prefix}.apis"),
                "name at least one API",
            ));
        }
        if let Some(age) = self.max_age_secs
            && !(1..=MAX_AGE_LIMIT_SECS).contains(&age)
        {
            errors.push(CatalogError::new(
                format!("{prefix}.maxAgeSecs"),
                "expected a whole number of seconds between 1 and 86400",
            ));
        }
        let own = format!(
            "{}{under}{WELL_KNOWN_PATH}",
            origin.as_str().trim_end_matches('/')
        );
        let mut resolver = Resolver {
            origin: &origin,
            errors: &mut errors,
        };
        let mut catalogs = Vec::new();
        for (index, catalog) in self.catalogs.iter().enumerate() {
            let key = format!("{prefix}.catalogs[{index}]");
            if let Some(href) = resolver.resolve(&key, catalog, false) {
                catalogs.push(Target {
                    href,
                    media_type: None,
                    title: None,
                });
            }
        }
        let mut items = Vec::new();
        let mut contexts = Vec::new();
        let mut seen = BTreeSet::new();
        for (index, api) in self.apis.iter().enumerate() {
            let key = format!("{prefix}.apis[{index}]");
            if let Some((item, context)) = api.build(&key, &mut resolver) {
                if !seen.insert(item.href.clone()) {
                    resolver.errors.push(CatalogError::new(
                        format!("{key}.anchor"),
                        "is listed twice",
                    ));
                }
                items.push(item);
                contexts.push(context);
            }
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        let mut linkset = vec![Context {
            anchor: own.clone(),
            item: items,
            api_catalog: catalogs,
            ..Context::default()
        }];
        linkset.extend(contexts);
        Ok(Document {
            own,
            linkset: Linkset { linkset },
            max_age: self.max_age_secs.unwrap_or(DEFAULT_MAX_AGE_SECS),
        })
    }

    /// Every rule the section breaks, each naming its key under `prefix` (`catalog`). Empty when the section is sound.
    #[must_use]
    pub fn rules(&self, prefix: &str) -> Vec<CatalogError> {
        self.build(prefix, "").err().unwrap_or_default()
    }

    fn origin(&self, prefix: &str, errors: &mut Vec<CatalogError>) -> Option<Url> {
        let key = format!("{prefix}.baseUrl");
        let Ok(url) = Url::parse(self.base_url.trim()) else {
            errors.push(CatalogError::new(
                key,
                "expected an origin such as https://host",
            ));
            return None;
        };
        let origin_only = matches!(url.scheme(), "http" | "https")
            && url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
            && matches!(url.path(), "" | "/");
        if !origin_only {
            errors.push(CatalogError::new(
                key,
                "expected an http(s) origin with no path, query, fragment or credentials: the well-known path is at the root",
            ));
            return None;
        }
        Some(url)
    }
}

impl ApiSpec {
    fn build(&self, key: &str, resolver: &mut Resolver<'_>) -> Option<(Target, Context)> {
        let title = self.title.trim();
        if title.is_empty() || title.chars().count() > 120 {
            resolver.errors.push(CatalogError::new(
                format!("{key}.title"),
                "expected 1 to 120 characters",
            ));
        }
        if self.service_desc.is_empty() && self.service_doc.is_empty() {
            resolver.errors.push(CatalogError::new(
                key,
                "needs a serviceDesc or a serviceDoc link",
            ));
        }
        if self.status.is_empty() {
            resolver.errors.push(CatalogError::new(
                format!("{key}.status"),
                "needs a status link",
            ));
        }
        let anchor = resolver.resolve(&format!("{key}.anchor"), &self.anchor, false);
        let service_desc = links(resolver, key, "serviceDesc", &self.service_desc);
        let service_doc = links(resolver, key, "serviceDoc", &self.service_doc);
        let status = links(resolver, key, "status", &self.status);
        let service_meta = links(resolver, key, "serviceMeta", &self.service_meta);
        let anchor = anchor?;
        Some((
            Target {
                href: anchor.clone(),
                media_type: None,
                title: Some(title.to_owned()),
            },
            Context {
                anchor,
                service_desc,
                service_doc,
                status,
                service_meta,
                ..Context::default()
            },
        ))
    }
}

fn links(
    resolver: &mut Resolver<'_>,
    key: &str,
    relation: &str,
    section: &[LinkSpec],
) -> Vec<Target> {
    let mut targets = Vec::new();
    for (index, link) in section.iter().enumerate() {
        let key = format!("{key}.{relation}[{index}]");
        if let Some(media_type) = &link.media_type
            && !media_type_ok(media_type)
        {
            resolver.errors.push(CatalogError::new(
                format!("{key}.type"),
                "expected a media type such as application/json",
            ));
        }
        if let Some(title) = &link.title
            && (title.trim().is_empty() || title.chars().count() > 120)
        {
            resolver.errors.push(CatalogError::new(
                format!("{key}.title"),
                "expected 1 to 120 characters",
            ));
        }
        if let Some(href) = resolver.resolve(&format!("{key}.href"), &link.href, true) {
            targets.push(Target {
                href,
                media_type: link.media_type.clone(),
                title: link.title.clone(),
            });
        }
    }
    targets
}

/// The answer of `/.well-known/api-catalog`, built once. Cloning shares it.
#[derive(Clone)]
pub struct Catalog {
    inner: Arc<Inner>,
}

struct Inner {
    body: Bytes,
    content_type: HeaderValue,
    link: HeaderValue,
    cache_control: HeaderValue,
    etag: HeaderValue,
    url: String,
}

impl fmt::Debug for Catalog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Catalog")
            .field("url", &self.inner.url)
            .finish_non_exhaustive()
    }
}

impl Catalog {
    /// Check `section` and build the answer. The keys of the refusals are the configuration file's, under `catalog`.
    ///
    /// # Errors
    /// Every rule the section breaks, each naming its key under `catalog`. The class of each is `invalid`.
    pub fn new(section: &CatalogSpec) -> Result<Self, Vec<CatalogError>> {
        Self::under(section, "")
    }

    /// [`Catalog::new`] for a router whose routes are under `prefix` (`server.basePath`, such as `/chat`; empty for
    /// the root): the catalogue is served at `{prefix}/.well-known/api-catalog` among them, and its own URL (the
    /// first context's anchor and the `Link` header) says so. The anchors and links of the section are as written:
    /// the composer puts the prefix in the ones it writes.
    ///
    /// # Errors
    /// As [`Catalog::new`].
    pub fn under(section: &CatalogSpec, prefix: &str) -> Result<Self, Vec<CatalogError>> {
        let document = section.build("catalog", prefix)?;
        let fail = |reason: &str| vec![CatalogError::new("catalog", reason)];
        let body = serde_json::to_vec(&document.linkset)
            .map_err(|_| fail("the document could not be written"))?;
        let digest = Sha256::digest(&body);
        let hex: String = digest
            .iter()
            .take(16)
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let etag = format!("\"{hex}\"");
        let header = |value: String| {
            HeaderValue::from_str(&value).map_err(|_| fail("a header could not be written"))
        };
        Ok(Self {
            inner: Arc::new(Inner {
                content_type: header(format!("{MEDIA_TYPE}; profile=\"{PROFILE}\""))?,
                link: header(format!("<{}>; rel=\"api-catalog\"", document.own))?,
                cache_control: header(format!("public, max-age={}", document.max_age))?,
                etag: header(etag)?,
                url: document.own,
                body: Bytes::from(body),
            }),
        })
    }

    /// The catalogue's own URL, `{origin}{basePath}/.well-known/api-catalog`.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.inner.url
    }

    /// The document, as served.
    #[must_use]
    pub fn body(&self) -> &Bytes {
        &self.inner.body
    }

    /// The answer to a request for the well-known path: `200` with the document, `304` when `If-None-Match` names the
    /// current `ETag`, `405` with `Allow: GET, HEAD` for any other method. `HEAD` has the headers of `GET` and no body.
    #[must_use]
    pub fn response(&self, method: &Method, request_headers: &HeaderMap) -> Response<Bytes> {
        let inner = &*self.inner;
        let mut response = Response::new(Bytes::new());
        if method != Method::GET && method != Method::HEAD {
            *response.status_mut() = StatusCode::METHOD_NOT_ALLOWED;
            response
                .headers_mut()
                .insert(header::ALLOW, HeaderValue::from_static("GET, HEAD"));
            return response;
        }
        let headers = response.headers_mut();
        headers.insert(header::LINK, inner.link.clone());
        headers.insert(header::CACHE_CONTROL, inner.cache_control.clone());
        headers.insert(header::ETAG, inner.etag.clone());
        headers.insert(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        );
        if etag_matches(request_headers, &inner.etag) {
            *response.status_mut() = StatusCode::NOT_MODIFIED;
            return response;
        }
        let headers = response.headers_mut();
        headers.insert(header::CONTENT_TYPE, inner.content_type.clone());
        headers.insert(header::CONTENT_LENGTH, HeaderValue::from(inner.body.len()));
        if method == Method::GET {
            *response.body_mut() = inner.body.clone();
        }
        response
    }
}

/// The route of the catalogue: any method, answered by [`Catalog::response`]. `limiter` is the rate limit of the
/// public routes, under a key of its own: one client that floods the catalogue must not spend the bucket of a
/// shared thread's link, and a flood of links not the catalogue's.
pub(crate) fn router(catalog: Catalog, limiter: Option<Arc<PublicLimiter>>) -> Router {
    Router::new()
        .route(WELL_KNOWN_PATH, any(serve))
        .with_state(catalog)
        .layer(from_fn_with_state(limiter, guard))
}

async fn serve(
    State(catalog): State<Catalog>,
    method: Method,
    headers: HeaderMap,
) -> Response<Body> {
    catalog.response(&method, &headers).map(Body::from)
}

/// The rate limit of the catalogue, under its own key. A refused request is a problem with `Retry-After`.
async fn guard(
    State(limiter): State<Option<Arc<PublicLimiter>>>,
    request: Request,
    next: Next,
) -> Response<Body> {
    let refused = match limiter.as_deref() {
        Some(limiter) => limiter.admit(LinkKey::of(LIMIT_KEY)).await.err(),
        None => None,
    };
    if refused == Some(Refusal::Unavailable) {
        return crate::limiter::unavailable();
    }
    if let Some(Refusal::Limited(limited)) = refused {
        let wait = limited.retry_after_secs;
        let mut response = Problem::new(
            StatusCode::TOO_MANY_REQUESTS,
            "too many requests: try again shortly",
        )
        .into_response();
        let headers = response.headers_mut();
        headers.insert(header::RETRY_AFTER, HeaderValue::from(wait));
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        return response;
    }
    next.run(request).await
}

/// Whether `If-None-Match` names `etag` (weak comparison, RFC 9110 section 13.1.2), or `*`.
fn etag_matches(headers: &HeaderMap, etag: &HeaderValue) -> bool {
    let Ok(current) = etag.to_str() else {
        return false;
    };
    headers
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .map(str::trim)
        .any(|candidate| candidate == "*" || candidate.trim_start_matches("W/") == current)
}
