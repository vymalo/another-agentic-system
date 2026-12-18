//! What an App delivery means: which thread it is about, and what to do about it (ADR 0135, `events.md` and
//! `safety.md`). Pure: no I/O, so each row of the table is a unit test.
//!
//! Nothing here believes the text. The typed part (`key`, repository, number, login, association, link) is read
//! from the payload's structure; what a person wrote goes to [`UntrustedText`], apart.

use orch_ports::{Decision, MAX_UNTRUSTED_BYTES, UntrustedText};
use serde_json::Value;

use super::GithubAppsConfig;

/// What a delivery is about, read off its payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Classified {
    pub(crate) wanted: Decision,
    pub(crate) key: String,
    pub(crate) repository: String,
    pub(crate) number: Option<u64>,
    pub(crate) sender: Option<String>,
    pub(crate) association: Option<String>,
    pub(crate) url: Option<String>,
    pub(crate) action: Option<String>,
    pub(crate) untrusted: Option<UntrustedText>,
    /// The payload's own date, for the age limit.
    pub(crate) dated: Option<String>,
    /// The pull request's head commit, where the payload has one.
    pub(crate) head_sha: Option<String>,
    /// The label that was added, where the event is a labelling.
    pub(crate) label: Option<String>,
}

/// The result of reading a delivery.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Class {
    /// Acknowledged, not stored, for this reason.
    Ignored(&'static str),
    Event(Box<Classified>),
}

/// What the route knows about the App.
pub(crate) struct Ctx<'a> {
    pub(crate) hook: &'a str,
    pub(crate) bot_login: &'a str,
    pub(crate) cfg: &'a GithubAppsConfig,
}

fn s<'a>(v: &'a Value, pointer: &str) -> Option<&'a str> {
    v.pointer(pointer).and_then(Value::as_str)
}

/// The bot's slug: its login without `[bot]`.
fn slug(bot_login: &str) -> &str {
    bot_login.strip_suffix("[bot]").unwrap_or(bot_login)
}

/// Whether `text` names `@slug` as a whole word: not part of a longer login or an address.
pub(crate) fn mentions(text: &str, bot_login: &str) -> bool {
    let want = format!("@{}", slug(bot_login).to_lowercase());
    let lower = text.to_lowercase();
    let mut from = 0;
    while let Some(at) = lower[from..].find(&want) {
        let start = from + at;
        let end = start + want.len();
        let before_ok = lower[..start]
            .chars()
            .next_back()
            .is_none_or(|c| !(c.is_alphanumeric() || c == '_' || c == '-'));
        let after_ok = lower[end..]
            .chars()
            .next()
            .is_none_or(|c| !(c.is_alphanumeric() || c == '_' || c == '-'));
        if before_ok && after_ok {
            return true;
        }
        from = end;
    }
    false
}

/// Whether `login` is the App's own bot.
pub(crate) fn is_own(sender: Option<&str>, bot_login: &str) -> bool {
    sender.is_some_and(|l| l.eq_ignore_ascii_case(bot_login))
}

fn untrusted(kind: &str, text: Option<&str>) -> Option<UntrustedText> {
    let text = text?.trim();
    if text.is_empty() {
        return None;
    }
    let truncated = text.len() > MAX_UNTRUSTED_BYTES;
    let mut end = text.len().min(MAX_UNTRUSTED_BYTES);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    Some(UntrustedText {
        kind: kind.to_owned(),
        text: text[..end].to_owned(),
        truncated,
    })
}

/// The key of a thread about a number in a repository.
fn thread_key(kind: &str, v: &Value, number: u64) -> Option<String> {
    let repo = v.pointer("/repository/id").and_then(Value::as_u64)?;
    Some(format!("{kind}:{repo}#{number}"))
}

/// Reads one delivery. `event` is `X-GitHub-Event`, which is not signed and only selects the reading.
pub(crate) fn classify(event: &str, v: &Value, ctx: &Ctx<'_>) -> Class {
    let action = s(v, "/action");
    let sender = s(v, "/sender/login").map(str::to_owned);
    let sender_is_bot = s(v, "/sender/type") == Some("Bot");
    if is_own(sender.as_deref(), ctx.bot_login) {
        return Class::Ignored("the App's own event");
    }
    let repository = s(v, "/repository/full_name").unwrap_or_default().to_owned();
    let trusted = |association: Option<&str>| {
        association.is_some_and(|a| ctx.cfg.triggers.iter().any(|t| t.eq_ignore_ascii_case(a)))
    };
    let cfg = ctx.cfg;
    let named =
        |text: Option<&str>| cfg.mention && text.is_some_and(|t| mentions(t, ctx.bot_login));
    let label_signal = |name: &str| {
        let label = cfg.label.to_lowercase();
        let name = name.to_lowercase();
        name == label
            || name
                .strip_prefix(&format!("{label}:"))
                .is_some_and(|n| !n.is_empty())
    };
    let base = |wanted,
                key: String,
                number,
                association: Option<&str>,
                url: Option<&str>,
                dated: Option<&str>,
                untrusted| {
        Class::Event(Box::new(Classified {
            wanted,
            key,
            repository: repository.clone(),
            number,
            sender: sender.clone(),
            association: association.map(str::to_owned),
            url: url.map(str::to_owned),
            action: action.map(str::to_owned),
            untrusted,
            dated: dated.map(str::to_owned),
            head_sha: s(v, "/pull_request/head/sha").map(str::to_owned),
            label: (event == "issues" && action == Some("labeled"))
                .then(|| s(v, "/label/name").map(str::to_owned))
                .flatten(),
        }))
    };

    match event {
        "installation" | "installation_repositories" => base(
            Decision::Notify,
            format!("gh-app:{}", ctx.hook),
            None,
            None,
            None,
            None,
            None,
        ),
        "issues" => {
            let n = v.pointer("/issue/number").and_then(Value::as_u64);
            let Some(n) = n else {
                return Class::Ignored("no issue number");
            };
            let Some(key) = thread_key("gh-issue", v, n) else {
                return Class::Ignored("no repository id");
            };
            let assoc = s(v, "/issue/author_association");
            let url = s(v, "/issue/html_url");
            let dated = s(v, "/issue/updated_at");
            let body = s(v, "/issue/body");
            let text = || {
                let title = s(v, "/issue/title").unwrap_or_default();
                untrusted(
                    "issue",
                    Some(&format!("{title}\n\n{}", body.unwrap_or_default())),
                )
            };
            match action {
                // Labelling needs triage rights on the repository, so a person who did it is a collaborator.
                // A bot that labelled is not: it only notifies.
                Some("labeled") => {
                    let signal = s(v, "/label/name").is_some_and(label_signal);
                    if !signal {
                        return Class::Ignored("a label that is not the start signal");
                    }
                    let wanted = if sender_is_bot {
                        Decision::Notify
                    } else {
                        Decision::Start
                    };
                    base(
                        wanted,
                        key,
                        Some(n),
                        Some("COLLABORATOR"),
                        url,
                        dated,
                        text(),
                    )
                }
                Some("opened") => {
                    let wanted = if named(body) && trusted(assoc) {
                        Decision::Start
                    } else {
                        Decision::Notify
                    };
                    base(wanted, key, Some(n), assoc, url, dated, text())
                }
                Some("edited" | "closed" | "reopened") => {
                    base(Decision::Notify, key, Some(n), assoc, url, dated, text())
                }
                _ => Class::Ignored("an issue action nobody acts on"),
            }
        }
        "issue_comment" => {
            if action != Some("created") {
                return Class::Ignored("a comment action nobody acts on");
            }
            let Some(n) = v.pointer("/issue/number").and_then(Value::as_u64) else {
                return Class::Ignored("no issue number");
            };
            let on_pr = v.pointer("/issue/pull_request").is_some();
            let Some(key) = thread_key(if on_pr { "gh-pr" } else { "gh-issue" }, v, n) else {
                return Class::Ignored("no repository id");
            };
            let assoc = s(v, "/comment/author_association");
            let body = s(v, "/comment/body");
            let wanted = if named(body) && trusted(assoc) {
                Decision::Start
            } else {
                Decision::Notify
            };
            base(
                wanted,
                key,
                Some(n),
                assoc,
                s(v, "/comment/html_url"),
                s(v, "/comment/updated_at"),
                untrusted("comment", body),
            )
        }
        "pull_request" => {
            if !matches!(action, Some("closed" | "reopened" | "synchronize")) {
                return Class::Ignored("a pull request action nobody acts on");
            }
            let Some(n) = v.pointer("/pull_request/number").and_then(Value::as_u64) else {
                return Class::Ignored("no pull request number");
            };
            let Some(key) = thread_key("gh-pr", v, n) else {
                return Class::Ignored("no repository id");
            };
            base(
                Decision::Notify,
                key,
                Some(n),
                s(v, "/pull_request/author_association"),
                s(v, "/pull_request/html_url"),
                s(v, "/pull_request/updated_at"),
                None,
            )
        }
        "pull_request_review" | "pull_request_review_comment" => {
            let (what, node, ok_action, kind, dated) = if event == "pull_request_review" {
                (
                    "review",
                    "/review",
                    "submitted",
                    "review",
                    "/review/submitted_at",
                )
            } else {
                (
                    "review comment",
                    "/comment",
                    "created",
                    "review_comment",
                    "/comment/updated_at",
                )
            };
            let _ = what;
            if action != Some(ok_action) {
                return Class::Ignored("a review action nobody acts on");
            }
            let Some(n) = v.pointer("/pull_request/number").and_then(Value::as_u64) else {
                return Class::Ignored("no pull request number");
            };
            let Some(key) = thread_key("gh-pr", v, n) else {
                return Class::Ignored("no repository id");
            };
            let assoc = s(v, &format!("{node}/author_association"));
            let wanted = if trusted(assoc) {
                Decision::Continue
            } else {
                Decision::Notify
            };
            base(
                wanted,
                key,
                Some(n),
                assoc,
                s(v, &format!("{node}/html_url")),
                s(v, dated),
                untrusted(kind, s(v, &format!("{node}/body"))),
            )
        }
        "push" => {
            if v.get("deleted").and_then(Value::as_bool) == Some(true) {
                return Class::Ignored("a deleted branch");
            }
            let (Some(r#ref), Some(repo)) = (
                s(v, "/ref"),
                v.pointer("/repository/id").and_then(Value::as_u64),
            ) else {
                return Class::Ignored("no ref or repository id");
            };
            base(
                Decision::Notify,
                format!("gh-branch:{repo}:{ref}"),
                None,
                None,
                None,
                s(v, "/head_commit/timestamp"),
                None,
            )
        }
        _ => Class::Ignored("an event nobody acts on"),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_mention_is_a_whole_word_not_a_prefix_or_an_address() {
        let bot = "another-alice-1a2b3c[bot]";
        assert!(mentions("@another-alice-1a2b3c fix it", bot));
        assert!(mentions("hey @Another-Alice-1A2B3C, fix it", bot));
        assert!(mentions("@another-alice-1a2b3c", bot));
        assert!(mentions("(@another-alice-1a2b3c)", bot));
        assert!(!mentions("@another-alice-1a2b3cd", bot));
        assert!(!mentions("a@another-alice-1a2b3c", bot));
        assert!(!mentions("@another-alice-1a2b3c-two", bot));
        assert!(!mentions("another-alice-1a2b3c", bot));
        // The first hit is a longer name, the second is the bot.
        assert!(mentions(
            "@another-alice-1a2b3cd and @another-alice-1a2b3c",
            bot
        ));
    }

    #[test]
    fn text_is_cut_on_a_character() {
        let t = untrusted("comment", Some(&"é".repeat(9000))).unwrap();
        assert!(t.truncated && t.text.len() <= MAX_UNTRUSTED_BYTES);
        assert!(untrusted("comment", Some("   ")).is_none());
        assert!(!untrusted("comment", Some("short")).unwrap().truncated);
    }
}
