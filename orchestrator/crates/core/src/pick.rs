//! The model and the reasoning effort a person picks for a message or a thread (ADR 0086,
//! `model-pick/v1`, [`docs/api/model-pick-v1.md`](../../../../docs/api/model-pick-v1.md)).
//!
//! Two A2A extensions, one per axis: the model is `model-pick/v1` (the card's
//! `params {choices: [{id, label, endpoint?}], default?}`, a message's `metadata[URI] = {"model": id}`) and the
//! effort is adam's own `reasoning/v1` (`params {efforts, default?}`, `metadata[URI] = {"effort": level}`).
//! A pick is **never** a hint: a choice the live card does not list is refused before anything is
//! written ([`PickListings::check`]), because a person who chose "deep" must not silently get the
//! default. Everything here is pure: the card is read by an adapter and handed in.

use crate::model_key::own_model_provider;
use std::fmt;

use crate::model_relay::RelayOffer;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

/// The URI of `model-pick/v1` (ADR 0086).
pub const MODEL_PICK_EXTENSION: &str = "https://agents.vymalo.com/a2a/extensions/model-pick/v1";

/// The URI of adam's `reasoning/v1`, used as it stands (ADR 0086).
pub const REASONING_EXTENSION: &str = "https://agents.vymalo.com/a2a/extensions/reasoning/v1";

/// The longest alias of a model choice, in bytes.
pub const MAX_MODEL_ID_LEN: usize = 64;

/// Why a string is not a model alias or an effort level. The message is the one a **400** carries.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{0}")]
pub struct PickError(&'static str);

/// A neutral alias the agent defines for a model (`fast`, `deep`): 1 to [`MAX_MODEL_ID_LEN`]
/// characters of `a-z0-9._-`. Never a provider model id, and it carries no price.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ModelId(String);

impl ModelId {
    /// The alias `id`, when it is well formed.
    ///
    /// # Errors
    /// [`PickError`] for an empty, long or otherwise spelled alias.
    pub fn parse(id: &str) -> Result<ModelId, PickError> {
        let ok = !id.is_empty()
            && id.len() <= MAX_MODEL_ID_LEN
            && id.bytes().all(|b| {
                b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-')
            });
        ok.then(|| ModelId(id.to_owned())).ok_or(PickError(
            "a model must be 1 to 64 characters of a-z, 0-9, '.', '_' and '-'",
        ))
    }

    /// The alias.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ModelId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for ModelId {
    type Error = PickError;

    fn try_from(id: String) -> Result<Self, Self::Error> {
        ModelId::parse(&id)
    }
}

impl From<ModelId> for String {
    fn from(id: ModelId) -> Self {
        id.0
    }
}

/// A reasoning level: the closed vocabulary of adam's `reasoning/v1` (adam-rs ADR 0063).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReasoningEffort {
    /// `none`: no reasoning.
    #[serde(rename = "none")]
    Disabled,
    /// `minimal`.
    Minimal,
    /// `low`.
    Low,
    /// `medium`.
    Medium,
    /// `high`.
    High,
    /// `xhigh`.
    Xhigh,
    /// `max`.
    Max,
}

impl ReasoningEffort {
    /// Every level, lowest first.
    pub const ALL: [ReasoningEffort; 7] = [
        ReasoningEffort::Disabled,
        ReasoningEffort::Minimal,
        ReasoningEffort::Low,
        ReasoningEffort::Medium,
        ReasoningEffort::High,
        ReasoningEffort::Xhigh,
        ReasoningEffort::Max,
    ];

    /// The level spelled as the wire has it.
    pub fn as_str(self) -> &'static str {
        match self {
            ReasoningEffort::Disabled => "none",
            ReasoningEffort::Minimal => "minimal",
            ReasoningEffort::Low => "low",
            ReasoningEffort::Medium => "medium",
            ReasoningEffort::High => "high",
            ReasoningEffort::Xhigh => "xhigh",
            ReasoningEffort::Max => "max",
        }
    }

    /// The level `word` names, spelled exactly.
    pub fn parse(word: &str) -> Option<ReasoningEffort> {
        Self::ALL.into_iter().find(|level| level.as_str() == word)
    }
}

impl fmt::Display for ReasoningEffort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What a person picked for one message, or as a thread's default: either axis, or both.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelPick {
    /// The model alias, when one was picked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<ModelId>,
    /// The reasoning level, when one was picked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_effort: Option<ReasoningEffort>,
    /// What the person's roles leave them of the relay's models (`model-relay/v1`), when one limits
    /// them (`auth.roles.<role>.models`): a ceiling the message is kept to, never a choice. Written by
    /// the application alone; a client cannot name it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<Box<ModelLimit>>,
}

/// The models of the relay a person's roles leave a message (`None`: no role limits them).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelLimit {
    /// Through the agent the message is for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allowed: Option<Vec<ModelId>>,
    /// Through an agent that is asked while the message is worked on, whichever it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked: Option<Vec<ModelId>>,
}

impl ModelPick {
    /// A pick of a model alias alone.
    pub fn model(id: &str) -> Result<ModelPick, PickError> {
        Ok(ModelPick {
            model: Some(ModelId::parse(id)?),
            reasoning_effort: None,
            limit: None,
        })
    }

    /// A pick of an effort alone.
    pub fn effort(level: ReasoningEffort) -> ModelPick {
        ModelPick {
            model: None,
            reasoning_effort: Some(level),
            limit: None,
        }
    }

    /// The models the person's roles leave it through the agent it is for; `None`: all of them.
    pub fn allowed(&self) -> Option<&[ModelId]> {
        self.limit.as_ref()?.allowed.as_deref()
    }

    /// The same through an agent that is asked.
    pub fn allowed_asked(&self) -> Option<&[ModelId]> {
        self.limit.as_ref()?.asked.as_deref()
    }

    /// Whether it names nothing.
    pub fn is_empty(&self) -> bool {
        self.model.is_none() && self.reasoning_effort.is_none() && self.limit.is_none()
    }

    /// What a person named of the pick, without the ceiling their roles put on it: what an agent is
    /// sent. `None` when they named nothing.
    pub fn named(self) -> Option<ModelPick> {
        ModelPick {
            limit: None,
            ..self
        }
        .into_option()
    }

    /// `Some(self)` unless it names nothing: how a pick is carried, so an empty one is never kept.
    pub fn into_option(self) -> Option<ModelPick> {
        (!self.is_empty()).then_some(self)
    }

    /// The pick a message is sent with: what it names, axis by axis, and for an axis it names
    /// nothing about, the thread's default. The message wins, then the thread, then nothing
    /// (the agent's own default).
    #[must_use]
    pub fn over(self, thread_default: &ModelPick) -> ModelPick {
        ModelPick {
            model: self.model.or_else(|| thread_default.model.clone()),
            reasoning_effort: self.reasoning_effort.or(thread_default.reasoning_effort),
            limit: self.limit,
        }
    }

    /// The pick of a job after a message named `said`. A message that names a model names the whole pair: the effort
    /// of the model before it does not carry over. One that names only an effort keeps the model, unless that model is
    /// the person's own, which takes none. One that names nothing changes nothing.
    #[must_use]
    pub fn then(earlier: Option<ModelPick>, said: Option<&ModelPick>) -> Option<ModelPick> {
        let Some(said) = said else { return earlier };
        if said.model.is_some() {
            return Some(said.clone());
        }
        let model = earlier.as_ref().and_then(|p| p.model.clone());
        let own = model
            .as_ref()
            .is_some_and(|m| own_model_provider(m.as_str()).is_some());
        Some(ModelPick {
            model,
            reasoning_effort: said
                .reasoning_effort
                .or_else(|| earlier.and_then(|p| p.reasoning_effort))
                .filter(|_| !own),
            // what the roles allow is decided anew for each message that is written
            limit: said.limit.clone(),
        })
    }
}

/// One model an agent offers: its alias, the name a person reads, and — when the card names one —
/// the deployment's endpoint label the alias maps to (ADR 0084, the status note of 2026-11-24).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelChoice {
    /// The alias.
    pub id: ModelId,
    /// The label shown to a person; the alias when the card gave none.
    pub label: String,
    /// The deployment's own label for the model endpoint this alias maps to: the key of
    /// `models.endpoints.<name>`, never a provider, a host, a URL or a key. `None` when the card
    /// names none, which binds no endpoint for a run (fail closed).
    pub endpoint: Option<String>,
    /// The reasoning levels this model takes (`efforts` beside the choice's `id`), in the card's
    /// order. Empty when the card lists none, or lists them badly: the card is then read as before
    /// and the agent's own levels (`reasoning/v1`) stand for this model too.
    pub efforts: Vec<ReasoningEffort>,
    /// The card said `"efforts": []` beside this choice: the model takes **no** level, so a message
    /// that picks it and names one is refused (`reasoning_not_offered`), where an absent `efforts`
    /// leaves the agent's own levels standing. An older orchestrator reads `[]` as absent.
    pub no_efforts: bool,
}

/// What `model-pick/v1` offers: the choices and, when the card says so, the agent's default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelPickOffer {
    /// The choices, in the card's order, without a repeated alias.
    pub choices: Vec<ModelChoice>,
    /// The agent's own default, one of the choices.
    pub default: Option<ModelId>,
    /// The agent's **own** model (`defaultModel`), which the card leaves out of `choices`, so a
    /// screen can name it. Not a choice and never a pick: a message that means it names nothing.
    /// `None` when the card names none or names it badly (the card is never spoiled by it).
    pub default_model: Option<ModelId>,
    /// The levels the agent's own model takes (`defaultEfforts`), in the card's order; empty when
    /// the card lists none or lists them badly.
    pub default_efforts: Vec<ReasoningEffort>,
}

/// The levels of `value`, a list of words of the closed vocabulary: empty when it is anything else,
/// so a badly listed member never spoils the card.
fn lenient_efforts(value: Option<&Value>) -> Vec<ReasoningEffort> {
    let mut levels: Vec<ReasoningEffort> = Vec::new();
    let Some(items) = value.and_then(Value::as_array) else {
        return levels;
    };
    for item in items {
        let Some(level) = item.as_str().and_then(ReasoningEffort::parse) else {
            return Vec::new();
        };
        if !levels.contains(&level) {
            levels.push(level);
        }
    }
    levels
}

impl ModelPickOffer {
    /// Reads the card's `params`: `choices` is required, a list of objects with an `id` (a valid
    /// alias) and optional `label` and `endpoint`; `default`, when present, names a choice. `None`
    /// when it is anything else, so a card that lists the extension badly offers nothing. An
    /// `endpoint` that is not a non-empty string is read as none, and never spoils the card.
    pub fn from_params(params: &Value) -> Option<ModelPickOffer> {
        let mut choices: Vec<ModelChoice> = Vec::new();
        for item in params.get("choices")?.as_array()? {
            let id = ModelId::parse(item.get("id")?.as_str()?).ok()?;
            let label = match item.get("label") {
                None | Some(Value::Null) => id.as_str().to_owned(),
                Some(label) => label.as_str()?.to_owned(),
            };
            if choices.iter().any(|c| c.id == id) {
                return None;
            }
            let endpoint = match item.get("endpoint") {
                Some(Value::String(endpoint)) if !endpoint.is_empty() => Some(endpoint.clone()),
                _ => None,
            };
            choices.push(ModelChoice {
                id,
                label,
                endpoint,
                efforts: lenient_efforts(item.get("efforts")),
                no_efforts: item
                    .get("efforts")
                    .and_then(Value::as_array)
                    .is_some_and(Vec::is_empty),
            });
        }
        let default = match params.get("default") {
            None | Some(Value::Null) => None,
            Some(value) => {
                let id = ModelId::parse(value.as_str()?).ok()?;
                choices.iter().any(|c| c.id == id).then_some(Some(id))?
            }
        };
        let default_model = params
            .get("defaultModel")
            .and_then(Value::as_str)
            .and_then(|alias| ModelId::parse(alias).ok());
        Some(ModelPickOffer {
            choices,
            default,
            default_model,
            default_efforts: lenient_efforts(params.get("defaultEfforts")),
        })
    }

    /// Whether the agent offers `id`.
    pub fn offers(&self, id: &ModelId) -> bool {
        self.choices.iter().any(|c| &c.id == id)
    }

    /// The endpoint label `picked` maps to (ADR 0084, the status note of 2026-11-24): the choice's
    /// own `endpoint`, or the card's `default` choice when nothing was picked.
    ///
    /// `None` for an alias the card does not list, for a choice that names no endpoint, and for a
    /// card with no default. **Another choice's endpoint is never substituted**: a run bound to an
    /// endpoint it did not ask for would spend for a model the person never picked (fail closed).
    pub fn endpoint_for(&self, picked: Option<&ModelId>) -> Option<&str> {
        let id = picked.or(self.default.as_ref())?;
        let choice = self.choices.iter().find(|choice| &choice.id == id)?;
        choice.endpoint.as_deref()
    }

    /// The levels a message that picks `model` may name: that choice's own when the card lists
    /// some, an empty list when the card says the model takes none (`"efforts": []`), else `None`
    /// (the agent's own, `reasoning/v1`, stand).
    pub fn efforts_of(&self, model: &ModelId) -> Option<&[ReasoningEffort]> {
        let choice = self.choices.iter().find(|choice| &choice.id == model)?;
        (!choice.efforts.is_empty() || choice.no_efforts).then_some(choice.efforts.as_slice())
    }

    /// The aliases, in order.
    pub fn ids(&self) -> Vec<String> {
        self.choices.iter().map(|c| c.id.to_string()).collect()
    }
}

/// What `reasoning/v1` offers: the levels the agent's model takes and its default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffortOffer {
    /// The levels, in the card's order.
    pub efforts: Vec<ReasoningEffort>,
    /// The agent's own default, one of the levels.
    pub default: Option<ReasoningEffort>,
}

impl EffortOffer {
    /// Reads the card's `params`: `efforts` is a list of levels of the closed vocabulary (a word
    /// outside it makes the listing malformed); `default`, when present, is one of them.
    pub fn from_params(params: &Value) -> Option<EffortOffer> {
        let mut efforts: Vec<ReasoningEffort> = Vec::new();
        for item in params.get("efforts")?.as_array()? {
            let level = ReasoningEffort::parse(item.as_str()?)?;
            if !efforts.contains(&level) {
                efforts.push(level);
            }
        }
        let default = match params.get("default") {
            None | Some(Value::Null) => None,
            Some(value) => {
                let level = ReasoningEffort::parse(value.as_str()?)?;
                efforts.contains(&level).then_some(Some(level))?
            }
        };
        Some(EffortOffer { efforts, default })
    }

    /// Whether the agent takes `level`.
    pub fn takes(&self, level: ReasoningEffort) -> bool {
        self.efforts.contains(&level)
    }

    /// The levels as the wire spells them.
    pub fn words(&self) -> Vec<String> {
        self.efforts.iter().map(ToString::to_string).collect()
    }
}

/// What a live card says about one extension, read for the call it is read for and never kept
/// (ADR 0008).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Listing<T> {
    /// The card does not list the extension.
    #[default]
    Absent,
    /// The card lists it with `params` that cannot be read: nothing can be said to such an agent.
    Malformed,
    /// The card lists it, well formed.
    Offered(T),
}

impl<T> Listing<T> {
    /// The offer, when the card has a well-formed one.
    pub fn offer(&self) -> Option<&T> {
        match self {
            Listing::Offered(offer) => Some(offer),
            Listing::Absent | Listing::Malformed => None,
        }
    }
}

/// What a card says about both axes of a pick.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PickListings {
    /// `model-pick/v1`.
    pub model: Listing<ModelPickOffer>,
    /// `reasoning/v1`.
    pub effort: Listing<EffortOffer>,
}

/// Why a pick cannot be sent to an agent: the axis, and what the card offers (empty when it lists
/// the extension not at all, or badly).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PickRefusal {
    /// The model is not one the card offers (`model_not_offered`).
    #[error("this agent does not offer the model '{picked}'")]
    ModelNotOffered {
        /// The alias that was picked.
        picked: String,
        /// The aliases the card lists.
        offered: Vec<String>,
    },
    /// An own name that no ready key of the person lists (`model_not_offered`).
    #[error(
        "no working key of yours lists the model '{picked}'; add the key or choose another model"
    )]
    OwnModelNotListed {
        /// The name that was picked.
        picked: String,
    },
    /// The effort is not one the card offers (`reasoning_not_offered`).
    #[error("this agent does not take the reasoning effort '{picked}'")]
    ReasoningNotOffered {
        /// The level that was picked.
        picked: String,
        /// The levels the card lists.
        offered: Vec<String>,
    },
    /// The picked model takes levels, but the card does not list `reasoning/v1` (or lists it
    /// badly), so the orchestrator would not activate the extension and the level could not reach
    /// the agent. Refused rather than accepted and dropped. Same code as the refusal above.
    #[error(
        "this agent cannot take the reasoning effort '{picked}': its card does not list reasoning/v1, so a level cannot be delivered"
    )]
    ReasoningNotDeliverable {
        /// The level that was picked.
        picked: String,
    },
}

impl PickRefusal {
    /// The stable code a client acts on.
    pub fn code(&self) -> &'static str {
        match self {
            PickRefusal::ModelNotOffered { .. } | PickRefusal::OwnModelNotListed { .. } => {
                "model_not_offered"
            }
            PickRefusal::ReasoningNotOffered { .. }
            | PickRefusal::ReasoningNotDeliverable { .. } => "reasoning_not_offered",
        }
    }

    /// What the card offers.
    pub fn offered(&self) -> &[String] {
        match self {
            PickRefusal::ModelNotOffered { offered, .. }
            | PickRefusal::ReasoningNotOffered { offered, .. } => offered,
            PickRefusal::OwnModelNotListed { .. } | PickRefusal::ReasoningNotDeliverable { .. } => {
                &[]
            }
        }
    }
}

impl PickListings {
    /// Checks `pick` for an agent that takes its models from the relay (`model-relay/v1`, ADR 0063):
    /// the model must be one of `offer`, whatever model choices the card has of its own, and the
    /// effort is checked as [`check`](Self::check) does. A person's own model (`own.*`) is not one
    /// of the relay's, so it is refused and never replaced by another.
    ///
    /// # Errors
    /// [`PickRefusal`] naming the first axis that is not offered.
    pub fn check_relayed(&self, offer: &RelayOffer, pick: &ModelPick) -> Result<(), PickRefusal> {
        if let Some(model) = pick.model.as_ref().filter(|m| !offer.offers(m)) {
            return Err(PickRefusal::ModelNotOffered {
                picked: model.to_string(),
                offered: offer.models().iter().map(|m| m.id.to_string()).collect(),
            });
        }
        self.through_relay(offer).check(pick)
    }

    /// These listings with the relay's models in place of the card's own.
    #[must_use]
    pub fn through_relay(&self, offer: &RelayOffer) -> PickListings {
        PickListings {
            model: offer.listing(),
            effort: self.effort.clone(),
        }
    }

    /// Checks `pick` against the card: every axis it names must be listed and offered. Fails
    /// **closed**: a card that lists neither well formed refuses any pick on that axis.
    ///
    /// A level is carried or refused, never dropped. The picked model's own levels stand whatever
    /// the agent's own `reasoning/v1` levels are (even `efforts: []`), but only when `reasoning/v1`
    /// is listed, because that is the extension the level travels under.
    ///
    /// A person's own model (`own.<provider>.<slug>`) is the one model a card need not list: it passes on the model axis
    /// when the card lists `model-pick/v1`, and takes no level unless the card lists the name, because the card says which
    /// levels its own models take and nothing says which a person's model takes. **This says nothing about whose name it
    /// is**: the caller checks the owner.
    ///
    /// # Errors
    /// [`PickRefusal`] naming the first axis (model, then effort) that the card does not offer.
    pub fn check(&self, pick: &ModelPick) -> Result<(), PickRefusal> {
        if let Some(model) = &pick.model {
            let offer = self.model.offer();
            let unlisted_own = offer.is_some_and(|o| !o.offers(model))
                && own_model_provider(model.as_str()).is_some();
            if unlisted_own {
                if let Some(level) = pick.reasoning_effort {
                    return Err(PickRefusal::ReasoningNotOffered {
                        picked: level.to_string(),
                        offered: Vec::new(),
                    });
                }
                return Ok(());
            }
            if !offer.is_some_and(|o| o.offers(model)) {
                return Err(PickRefusal::ModelNotOffered {
                    picked: model.to_string(),
                    offered: offer.map(ModelPickOffer::ids).unwrap_or_default(),
                });
            }
        }
        if let Some(level) = pick.reasoning_effort {
            let offer = self.effort.offer();
            // The picked model's own levels, when the card lists them, stand for the agent's: the
            // picked model is the one that answers.
            let own = pick
                .model
                .as_ref()
                .zip(self.model.offer())
                .and_then(|(model, models)| models.efforts_of(model));
            match (offer, own) {
                (Some(_), Some(levels)) if levels.contains(&level) => {}
                (Some(_), Some(levels)) => {
                    return Err(PickRefusal::ReasoningNotOffered {
                        picked: level.to_string(),
                        offered: levels.iter().map(ToString::to_string).collect(),
                    });
                }
                (Some(offer), None) if offer.takes(level) => {}
                // The picked model lists levels but the card lists no `reasoning/v1`: the extension
                // is not activated then, so the level could not be delivered. Never dropped.
                (None, Some(_)) => {
                    return Err(PickRefusal::ReasoningNotDeliverable {
                        picked: level.to_string(),
                    });
                }
                _ => {
                    return Err(PickRefusal::ReasoningNotOffered {
                        picked: level.to_string(),
                        offered: offer.map(EffortOffer::words).unwrap_or_default(),
                    });
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use serde_json::json;

    use super::*;

    fn listings() -> PickListings {
        PickListings {
            model: Listing::Offered(
                ModelPickOffer::from_params(&json!({
                    "choices": [{"id": "fast", "label": "Fast"}, {"id": "deep"}],
                    "default": "fast"
                }))
                .unwrap(),
            ),
            effort: Listing::Offered(
                EffortOffer::from_params(&json!({"efforts": ["low", "high"], "default": "low"}))
                    .unwrap(),
            ),
        }
    }

    /// An agent that takes no picks is not a matter of the person's key: "add the key" would send them the wrong way.
    #[test]
    fn an_agent_that_takes_no_picks_does_not_tell_the_person_to_add_a_key() {
        let refusal = PickListings {
            model: Listing::Absent,
            effort: Listing::Absent,
        }
        .check(&ModelPick::model("own.openai.gpt-5").unwrap())
        .unwrap_err();
        assert!(!refusal.to_string().contains("add the key"), "{refusal}");
    }

    #[test]
    fn a_persons_own_model_need_not_be_listed_and_takes_no_level() {
        let own = ModelPick::model("own.openai.gpt-5").unwrap();
        listings().check(&own).unwrap();
        // only where the card lists model-pick at all, well formed
        for model in [Listing::Absent, Listing::Malformed] {
            let none = PickListings {
                model,
                ..listings()
            };
            assert!(none.check(&own).is_err());
        }
        let with_level = ModelPick {
            reasoning_effort: Some(ReasoningEffort::Low),
            ..own
        };
        assert_eq!(
            listings().check(&with_level),
            Err(PickRefusal::ReasoningNotOffered {
                picked: "low".into(),
                offered: Vec::new()
            })
        );
        for lookalike in [
            "own.",
            "own.openai",
            "own.openai.",
            "own.-x.m",
            "own..m",
            "mine.openai.m",
        ] {
            let pick = ModelPick::model(lookalike).unwrap();
            assert!(listings().check(&pick).is_err(), "{lookalike}");
        }
    }

    #[test]
    fn an_alias_is_small_and_neutral() {
        assert!(ModelId::parse("fast").is_ok());
        assert!(ModelId::parse("deep-2.1_x").is_ok());
        for bad in ["", "Fast", "a b", "gpt/4", &"a".repeat(65)] {
            assert!(ModelId::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_message_wins_then_the_thread_axis_by_axis() {
        let thread = ModelPick {
            model: Some(ModelId::parse("fast").unwrap()),
            reasoning_effort: Some(ReasoningEffort::Low),
            limit: None,
        };
        let message = ModelPick::model("deep").unwrap();
        let resolved = message.over(&thread);
        assert_eq!(resolved.model.unwrap().as_str(), "deep");
        assert_eq!(resolved.reasoning_effort, Some(ReasoningEffort::Low));
        assert!(ModelPick::default().over(&ModelPick::default()).is_empty());
    }

    #[test]
    fn a_pick_the_card_lists_is_accepted_and_one_it_does_not_is_refused_with_the_offer() {
        let ok = ModelPick {
            model: Some(ModelId::parse("deep").unwrap()),
            reasoning_effort: Some(ReasoningEffort::High),
            limit: None,
        };
        assert_eq!(listings().check(&ok), Ok(()));
        let refusal = listings()
            .check(&ModelPick::model("huge").unwrap())
            .unwrap_err();
        assert_eq!(refusal.code(), "model_not_offered");
        assert_eq!(refusal.offered(), ["fast", "deep"]);
        let refusal = listings()
            .check(&ModelPick::effort(ReasoningEffort::Max))
            .unwrap_err();
        assert_eq!(refusal.code(), "reasoning_not_offered");
        assert_eq!(refusal.offered(), ["low", "high"]);
    }

    #[test]
    fn a_level_for_a_model_the_card_says_takes_none_is_refused_where_an_absent_list_is_not() {
        let card = adam_card();
        let level = |model: &str| ModelPick {
            model: Some(ModelId::parse(model).unwrap()),
            reasoning_effort: Some(ReasoningEffort::Medium),
            limit: None,
        };
        // `efforts: []`: the model takes none, the agent's own levels do not stand for it
        let refusal = card.check(&level("none")).unwrap_err();
        assert_eq!(refusal.code(), "reasoning_not_offered");
        assert!(refusal.offered().is_empty());
        // no `efforts`: the agent's own levels stand, as before
        assert_eq!(card.check(&level("plain")), Ok(()));
        // and a pick of the model with no level is fine
        assert_eq!(card.check(&ModelPick::model("none").unwrap()), Ok(()));
    }

    #[test]
    fn a_card_that_lists_nothing_refuses_a_pick_with_an_empty_offer() {
        let none = PickListings::default();
        let refusal = none.check(&ModelPick::model("fast").unwrap()).unwrap_err();
        assert!(refusal.offered().is_empty());
        assert!(none.check(&ModelPick::default()).is_ok());
    }

    #[test]
    fn params_that_cannot_be_read_offer_nothing() {
        for bad in [
            json!({}),
            json!({"choices": "fast"}),
            json!({"choices": [{"id": "Fast"}]}),
            json!({"choices": [{"id": "a"}, {"id": "a"}]}),
            json!({"choices": [{"id": "a"}], "default": "b"}),
        ] {
            assert!(ModelPickOffer::from_params(&bad).is_none(), "{bad}");
        }
        for bad in [
            json!({}),
            json!({"efforts": ["extreme"]}),
            json!({"efforts": ["low"], "default": "high"}),
        ] {
            assert!(EffortOffer::from_params(&bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn a_choice_maps_its_alias_to_the_endpoint_the_card_names() {
        let offer = ModelPickOffer::from_params(&json!({
            "choices": [
                {"id": "fast", "label": "Fast", "endpoint": "frontier"},
                {"id": "deep", "label": "Deep", "endpoint": "deep-endpoint"}
            ],
            "default": "fast"
        }))
        .unwrap();
        let fast = ModelId::parse("fast").unwrap();
        let deep = ModelId::parse("deep").unwrap();
        assert_eq!(offer.endpoint_for(Some(&fast)), Some("frontier"));
        assert_eq!(offer.endpoint_for(Some(&deep)), Some("deep-endpoint"));
        // nothing picked: the card's own default choice
        assert_eq!(offer.endpoint_for(None), Some("frontier"));
    }

    #[test]
    fn a_choice_without_an_endpoint_maps_to_none_and_never_to_another_choices() {
        let offer = ModelPickOffer::from_params(&json!({
            "choices": [{"id": "fast", "endpoint": "frontier"}, {"id": "deep"}],
            "default": "fast"
        }))
        .unwrap();
        let deep = ModelId::parse("deep").unwrap();
        assert_eq!(offer.endpoint_for(Some(&deep)), None);
        // an alias the card does not list names nothing either
        let huge = ModelId::parse("huge").unwrap();
        assert_eq!(offer.endpoint_for(Some(&huge)), None);
    }

    #[test]
    fn a_card_that_names_no_endpoint_offers_none() {
        let offer = ModelPickOffer::from_params(&json!({
            "choices": [{"id": "fast"}],
            "default": "fast"
        }))
        .unwrap();
        assert_eq!(offer.endpoint_for(None), None);
        assert_eq!(
            offer.endpoint_for(Some(&ModelId::parse("fast").unwrap())),
            None
        );
        // an endpoint that is not a label is no endpoint, and does not spoil the card
        let offer = ModelPickOffer::from_params(&json!({
            "choices": [{"id": "fast", "endpoint": ""}, {"id": "deep", "endpoint": 3}]
        }))
        .unwrap();
        assert_eq!(
            offer.endpoint_for(Some(&ModelId::parse("fast").unwrap())),
            None
        );
        assert_eq!(
            offer.endpoint_for(Some(&ModelId::parse("deep").unwrap())),
            None
        );
        assert_eq!(offer.endpoint_for(None), None, "the card names no default");
    }

    fn adam_card() -> PickListings {
        PickListings {
            model: Listing::Offered(
                ModelPickOffer::from_params(&json!({
                    "choices": [
                        {"id": "deep", "efforts": ["low", "max"]},
                        {"id": "plain"},
                        {"id": "none", "efforts": []},
                        {"id": "odd", "efforts": ["low", "extreme"]}
                    ],
                    "defaultModel": "own-model",
                    "defaultEfforts": ["none", "medium"]
                }))
                .unwrap(),
            ),
            effort: Listing::Offered(
                EffortOffer::from_params(&json!({"efforts": ["medium"]})).unwrap(),
            ),
        }
    }

    #[test]
    fn the_agents_own_model_and_each_models_levels_are_read_without_spoiling_the_card() {
        let listings = adam_card();
        let offer = listings.model.offer().unwrap();
        // `default` still means a choice: the agent's own model is another member.
        assert_eq!(offer.default, None);
        assert_eq!(offer.default_model.as_ref().unwrap().as_str(), "own-model");
        assert_eq!(
            offer.default_efforts,
            [ReasoningEffort::Disabled, ReasoningEffort::Medium]
        );
        let deep = ModelId::parse("deep").unwrap();
        assert_eq!(
            offer.efforts_of(&deep),
            Some(&[ReasoningEffort::Low, ReasoningEffort::Max][..])
        );
        // A choice with none, and one listing a word outside the vocabulary, list no level.
        assert_eq!(offer.efforts_of(&ModelId::parse("plain").unwrap()), None);
        assert_eq!(offer.efforts_of(&ModelId::parse("odd").unwrap()), None);
        // `efforts: []` is not absent: the model takes none, so no level is allowed for it
        assert_eq!(
            offer.efforts_of(&ModelId::parse("none").unwrap()),
            Some(&[][..])
        );
        // A badly listed default model or levels never make the card malformed.
        let lenient = ModelPickOffer::from_params(&json!({
            "choices": [{"id": "fast"}],
            "defaultModel": 3,
            "defaultEfforts": "high"
        }))
        .unwrap();
        assert_eq!(lenient.default_model, None);
        assert!(lenient.default_efforts.is_empty());
        // The own model is not a choice, so it is not a pick.
        assert!(!offer.offers(&ModelId::parse("own-model").unwrap()));
        assert_eq!(
            listings
                .check(&ModelPick::model("own-model").unwrap())
                .unwrap_err()
                .code(),
            "model_not_offered"
        );
    }

    #[test]
    fn an_effort_with_a_picked_model_is_checked_against_that_models_levels() {
        let listings = adam_card();
        let pick = |model: &str, level| ModelPick {
            model: Some(ModelId::parse(model).unwrap()),
            reasoning_effort: Some(level),
            limit: None,
        };
        // `max` is the picked model's level, though not the agent's own (`medium`).
        assert_eq!(listings.check(&pick("deep", ReasoningEffort::Max)), Ok(()));
        // `medium` is the agent's own, which the picked model does not take.
        let refusal = listings
            .check(&pick("deep", ReasoningEffort::Medium))
            .unwrap_err();
        assert_eq!(refusal.code(), "reasoning_not_offered");
        assert_eq!(refusal.offered(), ["low", "max"]);
        // A model that lists no level keeps the agent's own.
        assert_eq!(
            listings.check(&pick("plain", ReasoningEffort::Medium)),
            Ok(())
        );
        assert!(
            listings
                .check(&pick("plain", ReasoningEffort::Max))
                .is_err()
        );
        // The reasoning extension must still be listed for a level to be sent.
        let unlisted = PickListings {
            effort: Listing::Absent,
            ..adam_card()
        };
        assert!(unlisted.check(&pick("deep", ReasoningEffort::Max)).is_err());
    }

    fn deepseek_card(with_reasoning: bool) -> PickListings {
        PickListings {
            model: Listing::Offered(
                ModelPickOffer::from_params(&json!({
                    "choices": [
                        {"id": "deepseek", "efforts": ["none", "low", "high", "max"]},
                        {"id": "qwen"}
                    ]
                }))
                .unwrap(),
            ),
            effort: if with_reasoning {
                Listing::Offered(EffortOffer::from_params(&json!({"efforts": []})).unwrap())
            } else {
                Listing::Absent
            },
        }
    }

    fn picked(model: Option<&str>, level: ReasoningEffort) -> ModelPick {
        ModelPick {
            model: model.map(|m| ModelId::parse(m).unwrap()),
            reasoning_effort: Some(level),
            limit: None,
        }
    }

    #[test]
    fn an_empty_efforts_list_is_a_listing_not_a_malformed_one() {
        let offer = EffortOffer::from_params(&json!({"efforts": []})).unwrap();
        assert!(offer.efforts.is_empty());
        assert_eq!(offer.default, None);
        assert!(EffortOffer::from_params(&json!({"efforts": "low"})).is_none());
    }

    #[test]
    fn a_picked_models_levels_stand_when_the_agents_own_list_is_empty() {
        let card = deepseek_card(true);
        assert_eq!(
            card.check(&picked(Some("deepseek"), ReasoningEffort::Disabled)),
            Ok(())
        );
        let refusal = card
            .check(&picked(Some("deepseek"), ReasoningEffort::Medium))
            .unwrap_err();
        assert_eq!(refusal.code(), "reasoning_not_offered");
        assert_eq!(refusal.offered(), ["none", "low", "high", "max"]);
        // a model that lists none, on an agent that lists none
        let refusal = card
            .check(&picked(Some("qwen"), ReasoningEffort::Low))
            .unwrap_err();
        assert_eq!(refusal.code(), "reasoning_not_offered");
        assert!(refusal.offered().is_empty());
        // no model picked: the agent's own list (empty) stands
        let refusal = card.check(&picked(None, ReasoningEffort::Low)).unwrap_err();
        assert_eq!(refusal.code(), "reasoning_not_offered");
        assert!(refusal.offered().is_empty());
    }

    #[test]
    fn a_level_that_cannot_be_delivered_is_refused_with_that_reason() {
        let card = deepseek_card(false);
        let refusal = card
            .check(&picked(Some("deepseek"), ReasoningEffort::Disabled))
            .unwrap_err();
        assert_eq!(refusal.code(), "reasoning_not_offered");
        assert!(refusal.offered().is_empty());
        assert!(
            refusal.to_string().contains("cannot take")
                && refusal.to_string().contains("reasoning/v1"),
            "{refusal}"
        );
        // the model alone is still fine
        assert_eq!(card.check(&ModelPick::model("deepseek").unwrap()), Ok(()));
    }

    #[test]
    fn a_pick_serialises_as_its_members_and_omits_an_axis_it_does_not_name() {
        let pick = ModelPick {
            model: Some(ModelId::parse("deep").unwrap()),
            reasoning_effort: Some(ReasoningEffort::Disabled),
            limit: None,
        };
        assert_eq!(
            serde_json::to_value(&pick).unwrap(),
            json!({"model": "deep", "reasoningEffort": "none"})
        );
        assert_eq!(
            serde_json::to_value(ModelPick::effort(ReasoningEffort::Xhigh)).unwrap(),
            json!({"reasoningEffort": "xhigh"})
        );
        assert!(serde_json::from_value::<ModelPick>(json!({"model": "Bad Id"})).is_err());
    }
}

/// What an agent's card lists for a pick, as a screen reads it (`GET /api/agents`): the model
/// aliases and the reasoning levels the card offers, with the agent's own defaults. An axis the
/// card does not list well is empty, and a client that finds neither draws no picker. It is a
/// listing, never a check: a request that names something else is still refused by
/// [`PickListings::check`].
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentPick {
    /// The model aliases the card offers, in its order. Omitted when it offers none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub models: Vec<AgentModelChoice>,
    /// The agent's own default alias, when the card names one. Omitted otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_default: Option<String>,
    /// The alias of the agent's **own** model, which the card leaves out of the choices, so a
    /// screen can name the default. Not a choice and never sent as a pick. Omitted when the card
    /// names none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_model: Option<String>,
    /// The levels the agent's own model takes. Omitted when the card lists none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub default_efforts: Vec<String>,
    /// The reasoning levels the card offers, in its order. Omitted when it offers none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub efforts: Vec<String>,
    /// The agent's own default level, when the card names one. Omitted otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort_default: Option<String>,
}

/// One model alias a card offers, with the label to show.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentModelChoice {
    /// The alias, which a run sends.
    pub id: String,
    /// The label a screen shows; the alias when the card gave none.
    pub label: String,
    /// The levels this model takes, lowest first as the card lists them. Omitted when the card
    /// lists none for it: the agent's own levels then stand.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub efforts: Vec<String>,
}

impl AgentPick {
    /// The listing a screen reads, or `None` when the card offers neither axis: an extension it
    /// does not list, or lists badly, says nothing to a client (ADR 0008, fail closed).
    #[must_use]
    pub fn of(listings: &PickListings) -> Option<AgentPick> {
        let model = listings.model.offer();
        let effort = listings.effort.offer();
        if model.is_none() && effort.is_none() {
            return None;
        }
        Some(AgentPick {
            models: model
                .map(|offer| {
                    offer
                        .choices
                        .iter()
                        .map(|choice| AgentModelChoice {
                            id: choice.id.as_str().to_owned(),
                            label: choice.label.clone(),
                            efforts: choice.efforts.iter().map(ToString::to_string).collect(),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            model_default: model
                .and_then(|offer| offer.default.as_ref())
                .map(|id| id.as_str().to_owned()),
            default_model: model
                .and_then(|offer| offer.default_model.as_ref())
                .map(|id| id.as_str().to_owned()),
            default_efforts: model
                .map(|offer| {
                    offer
                        .default_efforts
                        .iter()
                        .map(ToString::to_string)
                        .collect()
                })
                .unwrap_or_default(),
            efforts: effort
                .map(|offer| {
                    offer
                        .efforts
                        .iter()
                        .map(|level| level.as_str().to_owned())
                        .collect()
                })
                .unwrap_or_default(),
            effort_default: effort
                .and_then(|offer| offer.default)
                .map(|level| level.as_str().to_owned()),
        })
    }
}
