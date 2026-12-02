//! Requests refused before the stream: the problems of `docs/api/agui.md`.

use axum::http::{HeaderMap, StatusCode, header};
use orch_agui_projection::InputError;
use orch_api::{ApiError, Problem};

/// The problem a request that [`orch_agui_projection`] refuses becomes: 400, 409, 413 or 422, with
/// the refusal's stable `code` where it has one (`message_id_reused`).
pub(crate) fn input_error(e: &InputError) -> ApiError {
    let status = StatusCode::from_u16(e.http_status()).unwrap_or(StatusCode::BAD_REQUEST);
    let problem = Problem::new(status, e.to_string());
    match e.code() {
        Some(code) => problem.with_code(code).into(),
        None => problem.into(),
    }
}

/// How a stream is written: the binding's own SSE, or the compact CBOR sequence of ADR 0118.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    /// `text/event-stream`: the default, for every client that says nothing or asks for it.
    Sse,
    /// `application/cbor-seq`: the same events, one item each, for a client that asks for it.
    CborSeq,
}

/// What a range of `Accept` is worth for one media type: its `q`, or `None` when it is not listed.
fn quality(accept: &str, matches: impl Fn(&str) -> bool) -> Option<f32> {
    accept
        .split(',')
        .filter_map(|range| {
            let mut parts = range.split(';');
            let media = parts.next().unwrap_or("").trim().to_ascii_lowercase();
            matches(&media).then(|| {
                parts
                    .find_map(|p| p.trim().strip_prefix("q="))
                    .and_then(|q| q.trim().parse::<f32>().ok())
                    .unwrap_or(1.0)
            })
        })
        .reduce(f32::max)
}

/// The binding answers `text/event-stream`, and a client may ask for `application/cbor-seq` instead
/// (ADR 0118). A client that asks for neither (for example the optional protobuf framing) gets 406
/// instead of a stream it cannot parse. No `Accept`, `*/*` and `text/*` accept SSE. CBOR is chosen
/// only when it is named and ranks **above** SSE (a higher `q`, or SSE not named and not
/// wild-carded away): a tie, a wildcard and an absent header all give SSE, so no existing client
/// changes.
pub(crate) fn stream_format(headers: &HeaderMap) -> Result<Format, ApiError> {
    let Some(accept) = headers.get(header::ACCEPT) else {
        return Ok(Format::Sse);
    };
    let accept = accept.to_str().unwrap_or("");
    let cbor = quality(accept, |m| m == "application/cbor-seq").filter(|q| *q > 0.0);
    let sse = quality(accept, |m| {
        matches!(m, "text/event-stream" | "text/*" | "*/*")
    })
    .filter(|q| *q > 0.0);
    match (cbor, sse) {
        (Some(c), Some(s)) if c > s => Ok(Format::CborSeq),
        (Some(_), None) => Ok(Format::CborSeq),
        (_, Some(_)) => Ok(Format::Sse),
        (None, None) => Err(Problem::new(
            StatusCode::NOT_ACCEPTABLE,
            "this endpoint answers text/event-stream or application/cbor-seq",
        )
        .into()),
    }
}

/// The body is JSON, declared as such. Besides being the binding, this keeps a cross-site form
/// from posting to a cookie-authenticated endpoint: a `text/plain` body needs no CORS preflight,
/// `application/json` does.
pub(crate) fn check_json(headers: &HeaderMap) -> Result<(), ApiError> {
    let json = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|v| {
            v.split(';')
                .next()
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase()
        })
        .is_some_and(|media| media == "application/json" || media.ends_with("+json"));
    if json {
        Ok(())
    } else {
        Err(Problem::new(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "the request body must be application/json",
        )
        .into())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    fn with(name: header::HeaderName, value: &str) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert(name, HeaderValue::from_str(value).unwrap());
        h
    }

    #[test]
    fn accept_admits_the_stream_and_the_wildcards() {
        assert_eq!(stream_format(&HeaderMap::new()).unwrap(), Format::Sse);
        for ok in [
            "text/event-stream",
            "*/*",
            "text/*",
            "application/json, text/event-stream;q=0.9",
            " text/event-stream ; charset=utf-8",
            // a tie, a wildcard and a lower q for CBOR all stay SSE
            "text/event-stream, application/cbor-seq",
            "application/cbor-seq;q=0.5, text/event-stream",
            "application/cbor-seq, */*",
            "application/cbor-seq;q=0, text/event-stream",
        ] {
            assert_eq!(
                stream_format(&with(header::ACCEPT, ok)).unwrap(),
                Format::Sse,
                "{ok}"
            );
        }
        for bad in [
            "application/json",
            "application/vnd.ag-ui.event+proto",
            "",
            "application/cbor-seq;q=0",
            "application/cbor",
        ] {
            assert!(
                stream_format(&with(header::ACCEPT, bad)).is_err(),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn cbor_seq_is_chosen_only_when_it_is_asked_for_and_ranks_above_sse() {
        for ok in [
            "application/cbor-seq",
            "Application/CBOR-Seq",
            "application/cbor-seq, text/event-stream;q=0.5",
            "application/cbor-seq;q=0.9, text/event-stream;q=0.1",
            "application/json, application/cbor-seq",
        ] {
            assert_eq!(
                stream_format(&with(header::ACCEPT, ok)).unwrap(),
                Format::CborSeq,
                "{ok}"
            );
        }
    }

    #[test]
    fn the_body_must_declare_json() {
        for ok in [
            "application/json",
            "application/json; charset=utf-8",
            "Application/JSON",
        ] {
            assert!(check_json(&with(header::CONTENT_TYPE, ok)).is_ok(), "{ok}");
        }
        assert!(check_json(&HeaderMap::new()).is_err());
        for bad in [
            "text/plain",
            "application/x-www-form-urlencoded",
            "text/json",
        ] {
            assert!(
                check_json(&with(header::CONTENT_TYPE, bad)).is_err(),
                "{bad}"
            );
        }
    }
}
