//! What several scenarios read of a run, of a thread's log and of a model mock's journal.

use anyhow::Result;

use super::{Sheet, fetch, jq, jq_or, of};

/// `text`, or `none` when it is empty (`${x:-none}`).
pub(super) fn or_none<'a>(text: &'a str, none: &'a str) -> &'a str {
    if text.is_empty() { none } else { text }
}

/// What `jq -r <program>` printed over `input`, with each of `args` as an `--arg`.
pub(super) fn with(input: &str, args: &[(&str, &str)], program: &str) -> Result<String> {
    let mut all = vec!["-r"];
    for (name, value) in args {
        all.extend(["--arg", *name, *value]);
    }
    all.push(program);
    of(input, &all)
}

/// Whether `jq -e <program>` over `input` said yes, with each of `args` as an `--arg`.
pub(super) fn holds(input: &str, args: &[(&str, &str)], program: &str) -> Result<bool> {
    let mut all = vec!["-e"];
    for (name, value) in args {
        all.extend(["--arg", *name, *value]);
    }
    all.push(program);
    Ok(jq(&all, input)?.0)
}

/// How the run whose events are given (one JSON a line) ended: `success`, `interrupt`,
/// `error: <code>`, or empty when it did not.
pub(super) fn outcome(events: &str) -> Result<String> {
    of(
        events,
        &[
            "-rs",
            r#"[.[] | select(.type == "RUN_FINISHED" or .type == "RUN_ERROR")] | last
    | if . == null then "" elif .type == "RUN_ERROR" then "error: \(.code // "")" else (.outcome.type // "success") end"#,
        ],
    )
}

/// The words of each assistant message of a run's events (one JSON a line) as a client keeps them,
/// the messages joined with a space: a live delta continues from its `vymalo.live` offset
/// (docs/api/agui/words/live-text.md).
pub(super) fn said_live(events: &str) -> Result<String> {
    of(
        events,
        &[
            "-rs",
            r#"reduce .[] as $f ({order: [], text: {}};
      if $f.type == "TEXT_MESSAGE_START" and $f.role == "assistant" then
        (if (.text | has($f.messageId)) then . else (.order += [$f.messageId] | .text[$f.messageId] = "") end)
      elif $f.type == "TEXT_MESSAGE_CONTENT" and (.text | has($f.messageId)) then
        .text[$f.messageId] |= ((if $f.metadata["vymalo.live"].offset != null then .[0:$f.metadata["vymalo.live"].offset] else . end) + $f.delta)
      else . end)
    | [.order[] as $id | .text[$id]] | join(" ")"#,
        ],
    )
}

/// The words of every assistant message of a thread's log (`Rpc::log_of`), in order.
pub(super) fn said_logged(log: &str) -> Result<String> {
    with(
        log,
        &[],
        r#"[.[] | select(.type == "TEXT_MESSAGE_START" and .role == "assistant") | .messageId] as $ids
    | [.[] | select(.type == "TEXT_MESSAGE_CONTENT" and (.messageId | IN($ids[]))) | .delta] | join(" ")"#,
    )
}

/// What the thread said about a failure, to help whoever reads the log.
pub(super) fn why(sheet: &mut Sheet, log: &str) -> Result<()> {
    let lines = with(
        log,
        &[],
        r#".[] | select(.type == "RUN_ERROR" or (.type == "ACTIVITY_SNAPSHOT" and (.activityType == "vymalo.status" or .activityType == "vymalo.error")))
         | "     \(.type) \(.activityType // "") \(.content.status // "") \(.content.message // .content.detail // .message // "")""#,
    )?;
    for line in lines.lines().take(20) {
        sheet.say(line);
    }
    Ok(())
}

fn journal(mock: &str, model: &str, program: &str) -> Result<String> {
    let journal = fetch(&format!("{mock}/__admin/requests"))?;
    let (ok, requests) = jq(&["-c", "--arg", "m", model, program], &journal)?;
    Ok(if ok { requests } else { "[]".into() })
}

/// The bodies of the requests a model mock got for `model`, a JSON array, oldest first (WireMock's
/// journal lists the newest first).
pub(super) fn asked(mock: &str, model: &str) -> Result<String> {
    journal(
        mock,
        model,
        "[.requests | reverse | .[].request.body | fromjson? | select(.model == $m)]",
    )
}

/// [`asked`], each as `{status, body}` with the status the mock answered.
pub(super) fn answered(mock: &str, model: &str) -> Result<String> {
    journal(
        mock,
        model,
        "[.requests | reverse | .[] | {status: .response.status, body: (.request.body | fromjson? // {})} | select(.body.model == $m)]",
    )
}

/// How many requests a WireMock did not match; `?` when that cannot be read.
pub(super) fn unmatched(mock: &str) -> Result<String> {
    let journal = fetch(&format!("{mock}/__admin/requests/unmatched"))?;
    jq_or(".requests | length", &journal, "?")
}

/// The check that the WireMock called `name` matched every request.
pub(super) fn all_matched(sheet: &mut Sheet, name: &str, mock: &str) -> Result<()> {
    let count = unmatched(mock)?;
    sheet.check(
        count == "0",
        &format!("{name} matched every request"),
        &format!("{name} saw {count} unmatched requests (see {mock}/__admin/requests/unmatched)"),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_live_delta_continues_from_its_offset() -> Result<()> {
        let events = r#"{"type":"TEXT_MESSAGE_START","role":"assistant","messageId":"m"}
{"type":"TEXT_MESSAGE_CONTENT","messageId":"m","delta":"Hello"}
{"type":"TEXT_MESSAGE_CONTENT","messageId":"m","delta":"p, you","metadata":{"vymalo.live":{"offset":3}}}"#;
        assert_eq!(said_live(events)?, "Help, you");
        Ok(())
    }

    #[test]
    fn a_run_with_no_end_has_no_outcome() -> Result<()> {
        assert_eq!(outcome(r#"{"type":"RUN_STARTED"}"#)?, "");
        assert_eq!(outcome(r#"{"type":"RUN_FINISHED"}"#)?, "success");
        assert_eq!(outcome(r#"{"type":"RUN_ERROR","code":"x"}"#)?, "error: x");
        Ok(())
    }
}
