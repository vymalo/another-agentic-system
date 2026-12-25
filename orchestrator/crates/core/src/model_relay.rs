//! The model relay of a thread (ADR 0063, `model-relay/v1`,
//! [`docs/api/model-relay-v1.md`](../../../../docs/api/model-relay-v1.md)): the pure half.
//!
//! An agent whose live card lists the extension takes its model from an endpoint of the
//! orchestrator, opened by a token of one message. What is here is the list of models a deployment
//! offers there ([`RelayOffer`]), what of it a person's roles leave ([`RelayOffer::within`]), what a
//! message is sent with ([`RelayGrant`]), which model serves a call ([`RelayGrant`]'s rules, as
//! [`resolve_model`]) and how a call is recorded ([`RelayCall`]). No name here is an upstream's: the
//! agent learns our ids and nothing of the endpoint, its address or its credential.

use crate::pick::{Listing, ModelChoice, ModelId, ModelPickOffer};
use crate::{AgentId, Caller, ThreadId, TokenCounts};

/// The URI of `model-relay/v1` (ADR 0063).
pub const MODEL_RELAY_EXTENSION: &str = "https://agents.vymalo.com/a2a/extensions/model-relay/v1";

/// The most models a deployment offers, and so the most a token names.
pub const MAX_RELAY_MODELS: usize = 16;

/// What the ledger's task of a relayed call begins with. An agent's own report that names such a
/// task is dropped, so an agent cannot replace the orchestrator's count of its calls by a total of
/// its own.
pub const RELAY_TASK_PREFIX: &str = "relay:";

/// The provider of a call whose tokens the endpoint did not say: the counts are the relay's
/// estimate, and the record says so.
pub const RELAY_ESTIMATE_PROVIDER: &str = "relay-estimate";

/// One model of the relay, as an agent and a person see it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelayModel {
    /// Our id: what a call names.
    pub id: ModelId,
    /// The name a person reads; the id when the configuration gives none.
    pub label: String,
    /// The model's context window in tokens, when the configuration says.
    pub context_window: Option<u64>,
}

/// The models a deployment offers through the relay: at least one, no id twice, and the default is
/// one of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelayOffer {
    models: Vec<RelayModel>,
    default: ModelId,
}

/// Why a list of models is not an offer.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RelayOfferError {
    /// No model.
    #[error("list at least one model")]
    Empty,
    /// More than [`MAX_RELAY_MODELS`].
    #[error("list at most {MAX_RELAY_MODELS} models")]
    TooMany,
    /// An id twice.
    #[error("the model id {0} is listed twice")]
    Repeated(ModelId),
    /// The default is not one of the models.
    #[error("the default {0} is not one of the models")]
    UnknownDefault(ModelId),
}

impl RelayOffer {
    /// The offer of `models`, with `default` (the first model when `None`).
    ///
    /// # Errors
    /// [`RelayOfferError`] naming what is wrong.
    pub fn new(
        models: Vec<RelayModel>,
        default: Option<ModelId>,
    ) -> Result<RelayOffer, RelayOfferError> {
        let first = models.first().ok_or(RelayOfferError::Empty)?.id.clone();
        if models.len() > MAX_RELAY_MODELS {
            return Err(RelayOfferError::TooMany);
        }
        for (i, model) in models.iter().enumerate() {
            if models[..i].iter().any(|m| m.id == model.id) {
                return Err(RelayOfferError::Repeated(model.id.clone()));
            }
        }
        let default = default.unwrap_or(first);
        if !models.iter().any(|m| m.id == default) {
            return Err(RelayOfferError::UnknownDefault(default));
        }
        Ok(RelayOffer { models, default })
    }

    /// The models, in the configuration's order.
    pub fn models(&self) -> &[RelayModel] {
        &self.models
    }

    /// The model a call that names none takes.
    pub fn default(&self) -> &ModelId {
        &self.default
    }

    /// Whether `id` is offered.
    pub fn offers(&self, id: &ModelId) -> bool {
        self.models.iter().any(|m| &m.id == id)
    }

    /// The offer cut to `allowed` (`None`: no role limits it). `None` when nothing is left: the
    /// person may use no model of the relay, so no message opens it. The default stays when it is
    /// left, else it is the first model that is.
    pub fn within(&self, allowed: Option<&[ModelId]>) -> Option<RelayOffer> {
        let Some(allowed) = allowed else {
            return Some(self.clone());
        };
        let models: Vec<RelayModel> = self
            .models
            .iter()
            .filter(|m| allowed.contains(&m.id))
            .cloned()
            .collect();
        let default = allowed
            .contains(&self.default)
            .then(|| self.default.clone());
        RelayOffer::new(models, default).ok()
    }

    /// The offer as a card's model choices are read (`model-pick/v1`), so a pick of a relay model is
    /// checked, shown and refused by the rules of every pick (ADR 0086).
    pub fn listing(&self) -> Listing<ModelPickOffer> {
        Listing::Offered(ModelPickOffer {
            choices: self
                .models
                .iter()
                .map(|m| ModelChoice {
                    id: m.id.clone(),
                    label: m.label.clone(),
                    endpoint: None,
                    efforts: Vec::new(),
                    no_efforts: false,
                })
                .collect(),
            default: Some(self.default.clone()),
            default_model: None,
            default_efforts: Vec::new(),
        })
    }
}

/// What a message to an agent is given of the relay: who may call, for which job, with which
/// models. Never a secret: the adapter mints the token from it when it sends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelayGrant {
    /// The one thread the token opens.
    pub thread: ThreadId,
    /// The job the message belongs to, from 1.
    pub job: u32,
    /// The agent the message is sent to.
    pub agent: AgentId,
    /// The addressed agent, or one it asked.
    pub caller: Caller,
    /// 0 for the addressed agent; an asked agent's depth.
    pub depth: u8,
    /// The models the person's roles allow.
    pub offer: RelayOffer,
    /// The person's pick for this message, on the addressed agent's grant only.
    pub pick: Option<ModelId>,
}

impl RelayGrant {
    /// Whether the fields agree: a job from 1, a depth of 0 exactly for the addressed agent, a pick
    /// that is one of the models and never an asked agent's.
    pub fn is_consistent(&self) -> bool {
        let caller_ok = match self.caller {
            Caller::Main => self.depth == 0,
            Caller::Ask(n) => n >= 1 && self.depth >= 1 && self.pick.is_none(),
        };
        self.job >= 1 && caller_ok && self.pick.as_ref().is_none_or(|p| self.offer.offers(p))
    }
}

/// Which model serves a call (contract, page 5): the pick of the message whatever the call names;
/// without one the model the call names, when the token allows it, or `default` when it names none.
/// `None`: the model is not one of `allowed`.
pub fn resolve_model<'a>(
    pick: Option<&'a ModelId>,
    allowed: &'a [ModelId],
    default: &'a ModelId,
    named: Option<&str>,
) -> Option<&'a ModelId> {
    let wanted = match (pick, named) {
        (Some(pick), _) => pick.as_str(),
        (None, Some(named)) => named,
        // the deployment's default, or the first the person may use when their roles leave it out
        (None, None) if allowed.contains(default) => default.as_str(),
        (None, None) => return allowed.first(),
    };
    allowed.iter().find(|id| id.as_str() == wanted)
}

/// One call the relay forwarded, as it is recorded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelayCall {
    /// The job the token was minted for.
    pub job: u32,
    /// The agent that called.
    pub agent: AgentId,
    /// The addressed agent, or the ask it is.
    pub caller: Caller,
    /// The call's id, unique: made by the relay.
    pub call: String,
    /// The model that served it, by our id.
    pub model: ModelId,
    /// The tokens it spent.
    pub tokens: TokenCounts,
    /// The tokens are the relay's estimate: the endpoint said none, or the call was cut.
    pub estimated: bool,
    /// The model's context window, when the configuration says.
    pub context_window: Option<u64>,
}

/// The task a relayed call is counted under in the ledger: one per job and caller, so an ask's
/// calls are told from the addressed agent's.
pub fn relay_task(job: u32, caller: Caller) -> String {
    match caller {
        Caller::Main => format!("{RELAY_TASK_PREFIX}{job}"),
        Caller::Ask(n) => format!("{RELAY_TASK_PREFIX}{job}:ask-{n}"),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn id(s: &str) -> ModelId {
        ModelId::parse(s).unwrap()
    }

    fn model(s: &str) -> RelayModel {
        RelayModel {
            id: id(s),
            label: s.to_uppercase(),
            context_window: None,
        }
    }

    fn offer() -> RelayOffer {
        RelayOffer::new(vec![model("fast"), model("deep")], Some(id("deep"))).unwrap()
    }

    #[test]
    fn an_offer_has_a_model_no_id_twice_and_a_default_it_offers() {
        assert_eq!(RelayOffer::new(vec![], None), Err(RelayOfferError::Empty));
        assert_eq!(
            RelayOffer::new(vec![model("a"), model("a")], None),
            Err(RelayOfferError::Repeated(id("a")))
        );
        assert_eq!(
            RelayOffer::new(vec![model("a")], Some(id("b"))),
            Err(RelayOfferError::UnknownDefault(id("b")))
        );
        let many = (0..=MAX_RELAY_MODELS)
            .map(|n| model(&format!("m{n}")))
            .collect();
        assert_eq!(RelayOffer::new(many, None), Err(RelayOfferError::TooMany));
        let first = RelayOffer::new(vec![model("a"), model("b")], None).unwrap();
        assert_eq!(first.default(), &id("a"));
    }

    #[test]
    fn a_role_cuts_the_offer_and_one_that_leaves_nothing_closes_it() {
        assert_eq!(offer().within(None), Some(offer()));
        let cut = offer().within(Some(&[id("fast"), id("other")])).unwrap();
        assert_eq!(cut.models(), [model("fast")]);
        assert_eq!(cut.default(), &id("fast"), "the default was cut");
        assert_eq!(
            offer().within(Some(&[id("deep")])).unwrap().default(),
            &id("deep")
        );
        assert_eq!(offer().within(Some(&[])), None);
        assert_eq!(offer().within(Some(&[id("other")])), None);
    }

    #[test]
    fn the_pick_binds_whatever_the_call_names() {
        let allowed = [id("fast"), id("deep")];
        let default = id("deep");
        let served = |pick: Option<&ModelId>, named| {
            resolve_model(pick, &allowed, &default, named).map(|m| m.as_str().to_owned())
        };
        let fast = id("fast");
        assert_eq!(served(Some(&fast), Some("deep")).unwrap(), "fast");
        assert_eq!(served(Some(&fast), Some("gpt-x")).unwrap(), "fast");
        assert_eq!(served(Some(&fast), None).unwrap(), "fast");
        // no pick: what the call names, when the token allows it
        assert_eq!(served(None, Some("fast")).unwrap(), "fast");
        assert_eq!(served(None, Some("gpt-x")), None);
        assert_eq!(served(None, Some("")), None);
        assert_eq!(served(None, None).unwrap(), "deep");
        // a pick outside the token serves nothing, never another model
        assert_eq!(served(Some(&id("other")), Some("fast")), None);
        // a default the roles leave out is not served
        assert_eq!(
            resolve_model(None, &[id("fast")], &default, None),
            Some(&id("fast"))
        );
        assert_eq!(resolve_model(None, &[], &default, None), None);
    }

    #[test]
    fn a_grant_agrees_or_is_never_minted() {
        let main = RelayGrant {
            thread: ThreadId(uuid::Uuid::nil()),
            job: 1,
            agent: AgentId::new("coder"),
            caller: Caller::Main,
            depth: 0,
            offer: offer(),
            pick: Some(id("fast")),
        };
        assert!(main.is_consistent());
        let ask = RelayGrant {
            caller: Caller::Ask(1),
            depth: 1,
            pick: None,
            ..main.clone()
        };
        assert!(ask.is_consistent());
        for bad in [
            RelayGrant {
                job: 0,
                ..main.clone()
            },
            RelayGrant {
                depth: 1,
                ..main.clone()
            },
            RelayGrant {
                pick: Some(id("other")),
                ..main.clone()
            },
            RelayGrant {
                pick: Some(id("fast")),
                ..ask.clone()
            },
            RelayGrant {
                depth: 0,
                ..ask.clone()
            },
        ] {
            assert!(!bad.is_consistent(), "{bad:?}");
        }
    }
}
