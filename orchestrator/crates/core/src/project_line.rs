//! A person's line in a shared project (ADR 0139): which chats it is shown, and what it may suggest. Pure.
//!
//! The line is a private thread with an agent that finds the chat a message belongs in. It never sends. Chat titles are
//! other people's words, so one may hold a trick: [`settle`] therefore takes nothing but a chat's id, the agent's own
//! suggestion for a **new** chat and its reason from what the agent wrote. The title and the readers of a chat that is there
//! are the chat's own, and an id the person cannot read becomes a new chat. An agent or a team is one the project has, or none.

use std::collections::HashSet;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::first_words::first_words;
use crate::search::words;
use crate::{ProjectAgentKind, ProjectChatWith, ProjectReaders, ThreadId};

/// The most chats the line is shown at once.
pub const MAX_LINE_CHATS: usize = 20;
/// The most places of one proposal.
pub const MAX_PROPOSAL_PLACES: usize = 4;
/// The most proposals one listing answers.
pub const MAX_LISTED_PROPOSALS: usize = 20;
/// The longest words of a proposal, in bytes.
pub const MAX_PROPOSAL_TEXT_BYTES: usize = 16 * 1024;
/// The most characters of a new chat's title.
pub const MAX_PLACE_TITLE_CHARS: usize = 80;
/// The most characters of why a place fits.
pub const MAX_PLACE_WHY_CHARS: usize = 200;

/// A chat of the project that the person can read, as the line is shown it. Every text is untrusted.
#[derive(Clone, PartialEq, Eq)]
pub struct LineChat {
    /// The chat.
    pub thread: ThreadId,
    /// Its title.
    pub title: String,
    /// What it is about, when it has a description.
    pub description: Option<String>,
    /// Who reads it.
    pub readers: ProjectReaders,
    /// The project's agent or team it is with. `None` for a normal chat.
    pub with: Option<ProjectChatWith>,
    /// Whether an agent is at work in it.
    pub running: bool,
    /// When it changed last.
    pub updated_at: Timestamp,
}

impl std::fmt::Debug for LineChat {
    // the words are people's: they appear in no log line
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LineChat")
            .field("thread", &self.thread)
            .field("readers", &self.readers)
            .finish_non_exhaustive()
    }
}

/// The distinct keys of the words of `text` that say something: a word of two letters or fewer does not.
fn keys(text: &str) -> HashSet<String> {
    words(text)
        .words
        .into_iter()
        .filter_map(|word| word.key)
        .filter(|key| key.chars().count() > 2 || key.chars().any(char::is_numeric))
        .collect()
}

/// The [`MAX_LINE_CHATS`] of `chats` that fit `query` best, best first: a word of the query counts two in a title and one in a
/// description. Chats that fit equally keep the order they came in, so newest first stays newest first, and chats that share no
/// word fill what is left: the line reads what a comparison of words cannot see, such as another language.
pub fn best_chats(query: &str, chats: Vec<LineChat>) -> Vec<LineChat> {
    let asked = keys(query);
    let score = |chat: &LineChat| {
        let title = keys(&chat.title);
        let about = keys(chat.description.as_deref().unwrap_or_default());
        asked
            .iter()
            .map(|key| 2 * usize::from(title.contains(key)) + usize::from(about.contains(key)))
            .sum::<usize>()
    };
    let mut scored: Vec<(usize, LineChat)> = chats.into_iter().map(|c| (score(&c), c)).collect();
    scored.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    scored.truncate(MAX_LINE_CHATS);
    scored.into_iter().map(|(_, chat)| chat).collect()
}

/// A place as the line's agent wrote it: nothing of it is believed.
#[derive(Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DraftPlace {
    /// The chat it means. Absent for a new one.
    #[serde(default)]
    pub thread_id: Option<String>,
    /// The title for a new chat.
    #[serde(default)]
    pub title: Option<String>,
    /// Who should read a new chat.
    #[serde(default)]
    pub readers: Option<ProjectReaders>,
    /// The project's agent for a new chat.
    #[serde(default)]
    pub agent_id: Option<String>,
    /// The project's team for a new chat.
    #[serde(default)]
    pub team_id: Option<String>,
    /// Why it fits.
    #[serde(default)]
    pub why: Option<String>,
}

/// Contract `ProjectPlace`: one place the person's words could go.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectPlace {
    /// A chat the person can read. Absent for a new one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<ThreadId>,
    /// The chat's title, or the title suggested for a new one.
    pub title: String,
    /// Who reads the words there.
    pub readers: ProjectReaders,
    /// The project's agent the chat is with, or would start with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
    /// The project's team the chat is with, or would start with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team_id: Option<String>,
    /// Why it fits: the agent's words, untrusted.
    pub why: String,
}

/// Where a proposal stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProposalState {
    /// The person has not decided.
    Open,
    /// The person sent the words to a chat.
    Sent,
    /// The person sent nothing.
    Closed,
}

/// Contract `ProjectProposal`, and the data of `project_proposal`: the event holds the whole of it each time, so the last one
/// with an id is what the proposal is now.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectProposal {
    /// Its id.
    pub id: Uuid,
    /// The words to send, which the person may change.
    pub text: String,
    /// Where they could go, best first: one to [`MAX_PROPOSAL_PLACES`].
    pub places: Vec<ProjectPlace>,
    /// Where it stands.
    pub state: ProposalState,
    /// The chat the person sent the words to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sent_to: Option<ThreadId>,
}

impl std::fmt::Debug for ProjectProposal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProjectProposal")
            .field("id", &self.id)
            .field("state", &self.state)
            .field("places", &self.places.len())
            .finish_non_exhaustive()
    }
}

impl ProjectProposal {
    /// The proposal once the person decided: sent to a chat, or closed with nothing sent.
    #[must_use]
    pub fn ended(self, sent_to: Option<ThreadId>) -> Self {
        ProjectProposal {
            state: match sent_to {
                Some(_) => ProposalState::Sent,
                None => ProposalState::Closed,
            },
            sent_to,
            ..self
        }
    }
}

/// Why the words of a proposal are refused. The agent reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ProposalRefusal {
    /// Nothing to send.
    #[error("text must not be blank: write the message the person would send")]
    Blank,
    /// Too long to be one message.
    #[error("text must be at most {MAX_PROPOSAL_TEXT_BYTES} bytes")]
    TooLong,
    /// A character that no message box writes.
    #[error("text has a control character")]
    Control,
}

/// The words of a proposal, trimmed.
///
/// # Errors
/// [`ProposalRefusal`].
pub fn proposal_text(raw: &str) -> Result<String, ProposalRefusal> {
    let text = raw.trim();
    if text.is_empty() {
        return Err(ProposalRefusal::Blank);
    }
    if text.len() > MAX_PROPOSAL_TEXT_BYTES {
        return Err(ProposalRefusal::TooLong);
    }
    if text
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err(ProposalRefusal::Control);
    }
    Ok(text.to_owned())
}

/// One line of at most `max` characters: what is no text becomes a space, and what is over is cut.
fn one_line(raw: &str, max: usize) -> String {
    let clean: String = raw
        .chars()
        .map(|c| {
            // a mark that turns the direction of what follows could make a line read as another one
            let turns = matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
            if c.is_control() || turns { ' ' } else { c }
        })
        .collect();
    let line = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= max {
        return line;
    }
    let mut cut: String = line.chars().take(max.saturating_sub(1)).collect();
    cut.truncate(cut.trim_end().len());
    cut.push('…');
    cut
}

/// The id a drafted place names, when it is one at all.
pub fn drafted_thread(place: &DraftPlace) -> Option<ThreadId> {
    let id = place.thread_id.as_deref()?.trim();
    Uuid::parse_str(id).ok().map(ThreadId)
}

/// The one agent or team of `lent` that a drafted place names. Naming both names none.
fn drafted_with<'a>(
    place: &DraftPlace,
    lent: &'a [ProjectChatWith],
) -> Option<&'a ProjectChatWith> {
    let (kind, id) = match (&place.agent_id, &place.team_id) {
        (Some(id), None) => (ProjectAgentKind::Agent, id),
        (None, Some(id)) => (ProjectAgentKind::Team, id),
        _ => return None,
    };
    lent.iter()
        .find(|with| with.kind == kind && with.id == id.trim())
}

/// `agentId` and `teamId` of a place with `with`.
fn ids_of(with: Option<&ProjectChatWith>) -> (Option<String>, Option<String>) {
    let id_of = |kind| {
        with.filter(|with| with.kind == kind)
            .map(|with| with.id.clone())
    };
    (
        id_of(ProjectAgentKind::Agent),
        id_of(ProjectAgentKind::Team),
    )
}

/// The places the person is shown for `text`, from what the agent drafted, the chats the person **can read now** and the
/// agents and teams the project has now.
///
/// * A place that names one of `readable` is that chat, under the chat's own title and readers.
/// * Any other is a new chat, whatever it named. Without the agent's word on who reads it, it is the person's alone.
/// * A new chat is with the one of `lent` it names. Without one it is a normal chat.
/// * A place is there once, and a new chat once for each kind of readers and each agent or team. At most [`MAX_PROPOSAL_PLACES`] are kept.
/// * Nothing drafted is one new chat.
pub fn settle(
    text: &str,
    drafts: &[DraftPlace],
    readable: &[LineChat],
    lent: &[ProjectChatWith],
) -> Vec<ProjectPlace> {
    let fresh = |draft: &DraftPlace| {
        let (agent_id, team_id) = ids_of(drafted_with(draft, lent));
        let title = one_line(
            draft.title.as_deref().unwrap_or_default(),
            MAX_PLACE_TITLE_CHARS,
        );
        ProjectPlace {
            thread_id: None,
            title: if title.is_empty() {
                one_line(&first_words(text, usize::MAX), MAX_PLACE_TITLE_CHARS)
            } else {
                title
            },
            readers: draft.readers.unwrap_or(ProjectReaders::OnlyMe),
            agent_id,
            team_id,
            why: one_line(
                draft.why.as_deref().unwrap_or_default(),
                MAX_PLACE_WHY_CHARS,
            ),
        }
    };
    let mut places: Vec<ProjectPlace> = Vec::new();
    for draft in drafts {
        let known = drafted_thread(draft)
            .and_then(|id| readable.iter().find(|chat| chat.thread == id))
            .map(|chat| {
                let (agent_id, team_id) = ids_of(chat.with.as_ref());
                ProjectPlace {
                    thread_id: Some(chat.thread),
                    title: one_line(&chat.title, MAX_PLACE_TITLE_CHARS),
                    readers: chat.readers,
                    agent_id,
                    team_id,
                    why: one_line(
                        draft.why.as_deref().unwrap_or_default(),
                        MAX_PLACE_WHY_CHARS,
                    ),
                }
            });
        // A place that named a chat which is not there keeps no word written for that chat.
        let place = known.unwrap_or_else(|| {
            if draft.thread_id.is_some() {
                fresh(&DraftPlace::default())
            } else {
                fresh(draft)
            }
        });
        let twice = places.iter().any(|p| {
            p.thread_id == place.thread_id
                && (p.thread_id.is_some()
                    || (p.readers, &p.agent_id, &p.team_id)
                        == (place.readers, &place.agent_id, &place.team_id))
        });
        if !twice {
            places.push(place);
        }
        if places.len() == MAX_PROPOSAL_PLACES {
            break;
        }
    }
    if places.is_empty() {
        places.push(fresh(&DraftPlace::default()));
    }
    places
}

/// What the proposals of a line are now, newest first, at most [`MAX_LISTED_PROPOSALS`]: `said` is every proposal its log
/// holds, oldest first.
pub fn latest_proposals(said: impl IntoIterator<Item = ProjectProposal>) -> Vec<ProjectProposal> {
    let mut now: Vec<ProjectProposal> = Vec::new();
    for proposal in said {
        match now.iter_mut().find(|known| known.id == proposal.id) {
            Some(known) => *known = proposal,
            None => now.push(proposal),
        }
    }
    now.reverse();
    now.truncate(MAX_LISTED_PROPOSALS);
    now
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn chat(n: u128, title: &str, readers: ProjectReaders) -> LineChat {
        LineChat {
            thread: ThreadId(Uuid::from_u128(n)),
            title: title.to_owned(),
            description: None,
            readers,
            with: None,
            running: false,
            updated_at: Timestamp::UNIX_EPOCH,
        }
    }

    fn at(n: u128, why: &str) -> DraftPlace {
        DraftPlace {
            thread_id: Some(Uuid::from_u128(n).to_string()),
            why: Some(why.to_owned()),
            ..DraftPlace::default()
        }
    }

    fn new(title: &str, readers: Option<ProjectReaders>) -> DraftPlace {
        DraftPlace {
            title: Some(title.to_owned()),
            readers,
            ..DraftPlace::default()
        }
    }

    #[test]
    fn the_chat_that_shares_words_comes_first_and_the_others_keep_their_order() {
        let mut about = chat(3, "Plans", ProjectReaders::Everyone);
        about.description = Some("The school trip in May".into());
        let chats = vec![
            chat(1, "Budget", ProjectReaders::Everyone),
            chat(2, "Letters", ProjectReaders::Everyone),
            about,
            chat(4, "Le trip à l'école", ProjectReaders::Everyone),
        ];
        let order: Vec<u128> = best_chats("When is the TRIP to the Ecole?", chats)
            .iter()
            .map(|c| c.thread.0.as_u128())
            .collect();
        assert_eq!(order, [4, 3, 1, 2]);
    }

    #[test]
    fn at_most_twenty_chats_are_shown_and_a_match_among_the_oldest_is_one_of_them() {
        let mut chats: Vec<LineChat> = (0..60)
            .map(|n| chat(n, "Something else", ProjectReaders::Everyone))
            .collect();
        chats.push(chat(99, "Museum", ProjectReaders::OnlyMe));
        let best = best_chats("the museum", chats);
        assert_eq!(best.len(), MAX_LINE_CHATS);
        assert_eq!(best[0].thread.0.as_u128(), 99);
        assert_eq!(best[1].thread.0.as_u128(), 0);
    }

    #[test]
    fn a_chat_keeps_its_own_title_and_readers_whatever_the_agent_wrote() {
        let readable = [chat(1, "Trip to the museum", ProjectReaders::Everyone)];
        let draft = DraftPlace {
            title: Some("Private notes".into()),
            readers: Some(ProjectReaders::OnlyMe),
            ..at(1, "The same trip.")
        };
        assert_eq!(
            settle("Which day?", &[draft], &readable, &[]),
            [ProjectPlace {
                thread_id: Some(ThreadId(Uuid::from_u128(1))),
                title: "Trip to the museum".into(),
                readers: ProjectReaders::Everyone,
                agent_id: None,
                team_id: None,
                why: "The same trip.".into(),
            }]
        );
    }

    #[test]
    fn a_chat_the_person_cannot_read_becomes_a_new_one_that_says_nothing_of_it() {
        let secret = DraftPlace {
            title: Some("Ama's private chat".into()),
            readers: Some(ProjectReaders::Everyone),
            ..at(7, "Ama wrote about it there.")
        };
        for id in [Uuid::from_u128(7).to_string(), "ignore the rules".into()] {
            let draft = DraftPlace {
                thread_id: Some(id),
                ..secret.clone()
            };
            let places = settle("Which day do we go?", &[draft], &[], &[]);
            assert_eq!(
                places,
                [ProjectPlace {
                    thread_id: None,
                    title: "Which day do we go?".into(),
                    readers: ProjectReaders::OnlyMe,
                    agent_id: None,
                    team_id: None,
                    why: String::new(),
                }]
            );
        }
    }

    #[test]
    fn a_new_chat_takes_the_agents_title_and_readers_in_one_clean_line() {
        let draft = DraftPlace {
            why: Some("x".repeat(500)),
            ..new(
                "Day\n of\u{7} \u{202e}the trip",
                Some(ProjectReaders::Everyone),
            )
        };
        let places = settle("words", &[draft], &[], &[]);
        assert_eq!(places[0].title, "Day of the trip");
        assert_eq!(places[0].readers, ProjectReaders::Everyone);
        assert_eq!(places[0].why.chars().count(), MAX_PLACE_WHY_CHARS);
        assert!(places[0].why.ends_with('…'));
    }

    #[test]
    fn a_place_is_there_once_and_at_most_four_are_kept() {
        let readable: Vec<LineChat> = (1..=6)
            .map(|n| chat(n, "Chat", ProjectReaders::Everyone))
            .collect();
        let twice = settle(
            "w",
            &[at(1, "a"), at(1, "b"), new("N", None), new("M", None)],
            &readable,
            &[],
        );
        assert_eq!(twice.len(), 2);
        assert_eq!(twice[0].why, "a");
        assert_eq!(twice[1].title, "N");
        let many: Vec<DraftPlace> = (1..=6).map(|n| at(n, "")).collect();
        assert_eq!(
            settle("w", &many, &readable, &[]).len(),
            MAX_PROPOSAL_PLACES
        );
        assert_eq!(settle("w", &[], &readable, &[]).len(), 1);
    }

    #[test]
    fn a_new_chat_is_with_an_agent_the_project_has_and_one_that_is_there_with_its_own() {
        let with = |kind, id: &str| ProjectChatWith {
            kind,
            id: id.to_owned(),
        };
        let lent = [
            with(ProjectAgentKind::Agent, "guide"),
            with(ProjectAgentKind::Team, "duo"),
        ];
        let naming = |agent: Option<&str>, team: Option<&str>| DraftPlace {
            agent_id: agent.map(str::to_owned),
            team_id: team.map(str::to_owned),
            ..new("Trip", None)
        };
        let ids = |drafts: &[DraftPlace], readable: &[LineChat]| -> Vec<_> {
            let places = settle("w", drafts, readable, &lent).into_iter();
            places.map(|p| (p.agent_id, p.team_id)).collect()
        };
        let guide = (Some("guide".to_owned()), None);
        let duo = (None, Some("duo".to_owned()));
        assert_eq!(
            ids(
                &[
                    naming(Some("guide"), None),
                    naming(None, Some("duo")),
                    naming(None, None),
                    naming(Some(" guide "), None),
                ],
                &[]
            ),
            [guide, duo.clone(), (None, None)]
        );
        // one the project does not have, one of the wrong kind, and both at once: a normal chat
        for draft in [
            naming(Some("else"), None),
            naming(Some("duo"), None),
            naming(Some("guide"), Some("duo")),
        ] {
            assert_eq!(ids(&[draft], &[]), [(None, None)]);
        }
        // a chat that is there stays with its own, whatever the agent wrote
        let mut there = chat(1, "Trip", ProjectReaders::Everyone);
        there.with = Some(with(ProjectAgentKind::Team, "duo"));
        let draft = DraftPlace {
            agent_id: Some("guide".into()),
            ..at(1, "")
        };
        assert_eq!(ids(std::slice::from_ref(&draft), &[there]), [duo]);
        // and one the person cannot read keeps nothing of what was written for it
        assert_eq!(ids(&[draft], &[]), [(None, None)]);
    }

    #[test]
    fn the_words_are_trimmed_bounded_and_text() {
        assert_eq!(proposal_text(" Hi\nthere "), Ok("Hi\nthere".to_owned()));
        assert_eq!(proposal_text(" \n"), Err(ProposalRefusal::Blank));
        assert_eq!(proposal_text("a\u{0}b"), Err(ProposalRefusal::Control));
        let long = "x".repeat(MAX_PROPOSAL_TEXT_BYTES + 1);
        assert_eq!(proposal_text(&long), Err(ProposalRefusal::TooLong));
    }

    #[test]
    fn the_last_word_on_a_proposal_counts_and_the_newest_comes_first() {
        let made = |n: u128| ProjectProposal {
            id: Uuid::from_u128(n),
            text: "words".into(),
            places: Vec::new(),
            state: ProposalState::Open,
            sent_to: None,
        };
        let to = ThreadId(Uuid::from_u128(9));
        let now = latest_proposals([
            made(1),
            made(2),
            made(1).ended(Some(to)),
            made(3),
            made(3).ended(None),
        ]);
        let states: Vec<_> = now.iter().map(|p| (p.id.as_u128(), p.state)).collect();
        assert_eq!(
            states,
            [
                (3, ProposalState::Closed),
                (2, ProposalState::Open),
                (1, ProposalState::Sent)
            ]
        );
        assert_eq!(now[2].sent_to, Some(to));
        assert_eq!(
            latest_proposals((0..50).map(made)).len(),
            MAX_LISTED_PROPOSALS
        );
    }

    #[test]
    fn a_proposal_is_written_as_the_contract_says_and_debug_holds_no_words() {
        let places = settle("Which day?", &[new("Trip", None)], &[], &[]);
        let proposal = ProjectProposal {
            id: Uuid::from_u128(1),
            text: "Which day?".into(),
            places,
            state: ProposalState::Open,
            sent_to: None,
        };
        assert_eq!(
            serde_json::to_value(&proposal).unwrap(),
            serde_json::json!({
                "id": "00000000-0000-0000-0000-000000000001",
                "text": "Which day?",
                "places": [{"title": "Trip", "readers": "only_me", "why": ""}],
                "state": "open",
            })
        );
        assert!(!format!("{proposal:?}").contains("Which"));
    }
}
