//! A Problem (RFC 9457) of the REST edge, as the error of a procedure.
//!
//! CrateStack's error carries a status class and a public message. A Problem's `code` leads the
//! message as `<code>: <detail>`, so a client still switches on `thread_active` or
//! `prompt_signature_invalid` (the text before the first `: `, when it is made of lower-case
//! letters, digits and `_`). The other members of a Problem (`offered`, `at`, `offset`, `question`,
//! `rule`, `limit`, ...) are the `details` of the error, on every transport (CrateStack 0.23.1:
//! `CratestackError::with_details`). A refusal of 401 or 403 also keeps the code in `details`.

use cratestack::CratestackError;
use http::StatusCode;

/// A 400 for something wrong in the call itself.
pub(crate) fn bad_request(detail: impl Into<String>) -> CratestackError {
    CratestackError::BadRequest(detail.into())
}

/// A 500 for something wrong in the forwarder or in an answer it cannot read.
pub(crate) fn internal(detail: impl Into<String>) -> CratestackError {
    CratestackError::Internal(detail.into())
}

/// What a Problem body says: its `code`, `detail` and `title`, and its extension members (every
/// other member), which name positions, ids, counts and codes, never a word of a prompt or a
/// credential (`orch-api`'s `ProblemExt`).
struct Parts {
    code: Option<String>,
    detail: Option<String>,
    title: Option<String>,
    extras: serde_json::Map<String, serde_json::Value>,
}

fn problem_parts(body: &[u8]) -> Parts {
    let Ok(serde_json::Value::Object(mut object)) =
        serde_json::from_slice::<serde_json::Value>(body)
    else {
        return Parts {
            code: None,
            detail: None,
            title: None,
            extras: serde_json::Map::new(),
        };
    };
    let mut text = |key: &str| {
        object
            .remove(key)
            .and_then(|v| v.as_str().map(str::to_owned))
    };
    let (code, detail, title) = (text("code"), text("detail"), text("title"));
    for standard in ["type", "status", "instance"] {
        object.remove(standard);
    }
    Parts {
        code,
        detail,
        title,
        extras: object,
    }
}

/// The message of an error: `<code>: <detail>` for a Problem that has a code, else its detail.
fn message(code: Option<&str>, detail: &str) -> String {
    match code {
        Some(code) => format!("{code}: {detail}"),
        None => detail.to_owned(),
    }
}

/// The error a non-2xx answer of the handlers becomes.
///
/// 400 is a bad request; 422 a validation error; 401 and 403 refusals (with the code in `details`);
/// 404, 409 and 412 their own, and 410 a 404 that keeps its code; 406 and 415 theirs; 413 a bad request (the body was too large); 429
/// too many requests; 503 and 504 unavailable; anything else a 4xx a client sent is a bad request
/// and a 5xx is internal.
pub(crate) fn from_answer(status: StatusCode, body: &[u8]) -> CratestackError {
    let Parts {
        code,
        detail,
        title,
        mut extras,
    } = problem_parts(body);
    let detail = detail
        .or(title)
        .unwrap_or_else(|| status.canonical_reason().unwrap_or("error").to_owned());
    let text = message(code.as_deref(), &detail);
    let error = match status.as_u16() {
        401 | 403 => {
            if let Some(code) = &code {
                extras.insert("code".to_owned(), code.clone().into());
            }
            if status == StatusCode::UNAUTHORIZED {
                CratestackError::Unauthorized(text)
            } else {
                CratestackError::Forbidden(text)
            }
        }
        // CrateStack has no `Gone`: a file the retention sweep erased (`file_erased`, ADR 0094) is
        // the not-found class, and its code tells it from a file that never was
        404 | 410 => CratestackError::NotFound(text),
        406 => CratestackError::NotAcceptable(text),
        409 => CratestackError::Conflict(text),
        412 | 426 => CratestackError::PreconditionFailed(text),
        415 => CratestackError::UnsupportedMediaType(text),
        422 => CratestackError::Validation(text),
        429 => CratestackError::TooManyRequests(text),
        503 | 504 => CratestackError::Unavailable(text),
        400..=499 => CratestackError::BadRequest(text),
        _ => {
            tracing::warn!(
                status = status.as_u16(),
                "a handler answered a procedure with a server error"
            );
            internal(text)
        }
    };
    if extras.is_empty() {
        error
    } else {
        error.with_details(serde_json::Value::Object(extras))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use cratestack::Value;

    fn problem(status: u16, code: Option<&str>) -> Vec<u8> {
        let mut body = serde_json::json!({
            "type": "about:blank", "title": "x", "status": status, "detail": "it did not work"
        });
        if let Some(code) = code {
            body["code"] = code.into();
        }
        serde_json::to_vec(&body).unwrap()
    }

    #[test]
    fn every_status_has_its_error() {
        let cases: [(u16, &str); 14] = [
            (400, "BAD_REQUEST"),
            (401, "UNAUTHORIZED"),
            (403, "FORBIDDEN"),
            (404, "NOT_FOUND"),
            (406, "NOT_ACCEPTABLE"),
            (409, "CONFLICT"),
            (412, "PRECONDITION_FAILED"),
            (413, "BAD_REQUEST"),
            (415, "UNSUPPORTED_MEDIA_TYPE"),
            (422, "VALIDATION_ERROR"),
            (429, "TOO_MANY_REQUESTS"),
            (503, "UNAVAILABLE"),
            (504, "UNAVAILABLE"),
            (500, "INTERNAL_ERROR"),
        ];
        for (status, code) in cases {
            let error = from_answer(
                StatusCode::from_u16(status).unwrap(),
                &problem(status, None),
            );
            assert_eq!(error.code(), code, "{status}");
        }
    }

    #[test]
    fn the_status_of_the_answer_is_the_status_of_the_error() {
        for status in [400u16, 401, 403, 404, 409, 412, 415, 422, 429, 503] {
            let error = from_answer(
                StatusCode::from_u16(status).unwrap(),
                &problem(status, None),
            );
            assert_eq!(error.status_code().as_u16(), status);
        }
        // 413 has no variant of its own: it is a 400 here
        let error = from_answer(StatusCode::PAYLOAD_TOO_LARGE, &problem(413, None));
        assert_eq!(error.status_code(), StatusCode::BAD_REQUEST);
    }

    #[test]
    fn the_code_of_the_problem_leads_the_message() {
        let error = from_answer(StatusCode::CONFLICT, &problem(409, Some("thread_active")));
        assert_eq!(error.public_message(), "thread_active: it did not work");
        let error = from_answer(StatusCode::CONFLICT, &problem(409, None));
        assert_eq!(error.public_message(), "it did not work");
    }

    #[test]
    fn a_gone_file_is_a_not_found_that_keeps_its_code() {
        let error = from_answer(StatusCode::GONE, &problem(410, Some("file_erased")));
        assert_eq!(error.status_code(), StatusCode::NOT_FOUND);
        assert_eq!(error.public_message(), "file_erased: it did not work");
    }

    #[test]
    fn a_refusal_keeps_the_code_in_its_details() {
        let error = from_answer(
            StatusCode::FORBIDDEN,
            &problem(403, Some("prompt_signature_invalid")),
        );
        let CratestackError::AuthRefused(refusal) = &error else {
            panic!("{error:?}");
        };
        let Some(Value::Map(details)) = refusal.details() else {
            panic!("no details");
        };
        assert_eq!(
            details.get("code"),
            Some(&Value::String("prompt_signature_invalid".to_owned()))
        );
    }

    #[test]
    fn the_other_members_of_a_problem_are_the_details_of_every_error() {
        let body = serde_json::to_vec(&serde_json::json!({
            "type": "about:blank", "title": "x", "status": 422, "detail": "refused",
            "code": "invalid_answer", "question": "depth", "rule": "above_max", "offset": 3
        }))
        .unwrap();
        let error = from_answer(StatusCode::UNPROCESSABLE_ENTITY, &body);
        assert_eq!(error.status_code(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(error.public_message(), "invalid_answer: refused");
        assert_eq!(
            error.public_details(),
            Some(&serde_json::json!({"question": "depth", "rule": "above_max", "offset": 3}))
        );
        // a problem with no extension member has no details
        let error = from_answer(StatusCode::CONFLICT, &problem(409, Some("thread_active")));
        assert_eq!(error.public_details(), None);
    }

    #[test]
    fn an_answer_that_is_not_a_problem_still_says_something() {
        let error = from_answer(StatusCode::NOT_FOUND, b"");
        assert_eq!(error.public_message(), "Not Found");
    }
}
