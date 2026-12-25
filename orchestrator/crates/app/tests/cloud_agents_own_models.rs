//! A Kombi's form may name an `own.` model only for the person whose key unlocks it, and the offer of that
//! person lists their own models after the platform's (a person's own model key).
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::collections::BTreeSet;

use orch_app::{
    AppError, CloudAgentDraw, CloudAgentRefusal, CloudAgentService, CloudAgentSettings,
    ModelKeyService, ModelKeySettings,
};
use orch_core::{
    CloudAgentForm, CloudAgentKind, CloudAgentOffer, FormRule, ProviderId, SkillLimits, Timestamp,
    UserId,
};
use orch_ports::memory::{
    FixedTier, MemoryCloudAgentStore, MemoryCloudAgents, MemoryModelKeyStore, MemoryModelKeys,
};
use orch_ports::{Principal, SecretMaterial};

const KEY: &str = "sk-ann-key-0123456789";

fn who(name: &str) -> Principal {
    Principal::of(UserId::new(name))
}

fn draw(n: u8) -> CloudAgentDraw {
    CloudAgentDraw {
        now: Timestamp::from_second(1_790_000_000 + i64::from(n)).unwrap(),
        entropy: [n; 16],
    }
}

fn form(model: &str) -> CloudAgentForm {
    CloudAgentForm {
        kind: CloudAgentKind::Folder,
        title: "T".to_owned(),
        description: "One line".to_owned(),
        instructions: "You help.\n".to_owned(),
        model: model.to_owned(),
        tool_servers: BTreeSet::new(),
        skills: Vec::new(),
        role: None,
        tool_bindings: None,
        removed_github_call: orch_core::IgnoredKey,
    }
}

struct Rig {
    agents: CloudAgentService,
    keys: ModelKeyService,
}

fn rig(with_keys: bool) -> Rig {
    let bao = MemoryModelKeys::new();
    bao.accept(KEY);
    bao.list_models("openai", &["gpt-5"]);
    let keys = ModelKeyService::new(
        MemoryModelKeyStore::new(),
        bao.clone(),
        bao,
        ModelKeySettings::new(BTreeSet::from([ProviderId::parse("openai").unwrap()])),
    );
    let offer = CloudAgentOffer {
        kinds: BTreeSet::from([CloudAgentKind::Folder]),
        models: BTreeSet::from(["m1".to_owned()]),
        tool_servers: BTreeSet::new(),
        per_agent_tool_servers: Default::default(),
        skills: SkillLimits::default(),
    };
    let mut settings = CloudAgentSettings::new(offer, None);
    if with_keys {
        settings.own_models = Some(keys.clone());
    }
    let agents = CloudAgentService::new(
        MemoryCloudAgentStore::new(),
        MemoryCloudAgents::new(),
        FixedTier(None),
        settings,
    );
    Rig { agents, keys }
}

fn issues(err: AppError) -> Vec<(String, FormRule)> {
    match err {
        AppError::CloudAgent(CloudAgentRefusal::Invalid(issues)) => {
            issues.into_iter().map(|i| (i.field, i.rule)).collect()
        }
        other => panic!("not invalid: {other:?}"),
    }
}

async fn ann_sets_her_key(r: &Rig) {
    let key = SecretMaterial::new(KEY.as_bytes()).unwrap();
    let at = Timestamp::from_second(1_790_000_000).unwrap();
    r.keys
        .set(&who("ann"), "openai", &key, at, [7; 16])
        .await
        .unwrap();
}

#[tokio::test]
async fn a_form_may_name_an_own_model_of_its_owners_key() {
    let r = rig(true);
    ann_sets_her_key(&r).await;
    let made = r
        .agents
        .create(&who("ann"), None, &form("own.openai.gpt-5"), draw(1))
        .await
        .unwrap();
    assert_eq!(made.model, "own.openai.gpt-5");
    // an edit to the same model, and back to a platform model, are as any other
    r.agents
        .update(&who("ann"), made.id.as_str(), &form("own.openai.gpt-5"))
        .await
        .unwrap();
    r.agents
        .update(&who("ann"), made.id.as_str(), &form("m1"))
        .await
        .unwrap();
}

#[tokio::test]
async fn another_persons_own_model_is_own_key_missing() {
    let r = rig(true);
    ann_sets_her_key(&r).await;
    let err = r
        .agents
        .create(&who("bob"), None, &form("own.openai.gpt-5"), draw(1))
        .await
        .unwrap_err();
    assert_eq!(issues(err), [("model".to_owned(), FormRule::OwnKeyMissing)]);
    assert_eq!(FormRule::OwnKeyMissing.as_str(), "own_key_missing");
}

#[tokio::test]
async fn a_model_the_key_does_not_list_or_a_key_that_is_gone_is_own_key_missing() {
    let r = rig(true);
    ann_sets_her_key(&r).await;
    let err = r
        .agents
        .create(&who("ann"), None, &form("own.openai.other"), draw(1))
        .await
        .unwrap_err();
    assert_eq!(issues(err), [("model".to_owned(), FormRule::OwnKeyMissing)]);
    let made = r
        .agents
        .create(&who("ann"), None, &form("own.openai.gpt-5"), draw(2))
        .await
        .unwrap();
    let at = Timestamp::from_second(1_790_000_100).unwrap();
    r.keys
        .delete(&who("ann"), "openai", at, [7; 16])
        .await
        .unwrap();
    let err = r
        .agents
        .update(&who("ann"), made.id.as_str(), &form("own.openai.gpt-5"))
        .await
        .unwrap_err();
    assert_eq!(issues(err), [("model".to_owned(), FormRule::OwnKeyMissing)]);
}

#[tokio::test]
async fn a_deployment_with_no_own_keys_offers_none_and_other_models_stay_not_offered() {
    let r = rig(false);
    let err = r
        .agents
        .create(&who("ann"), None, &form("own.openai.gpt-5"), draw(1))
        .await
        .unwrap_err();
    assert_eq!(issues(err), [("model".to_owned(), FormRule::OwnKeyMissing)]);
    let err = r
        .agents
        .create(&who("ann"), None, &form("nope"), draw(2))
        .await
        .unwrap_err();
    assert_eq!(issues(err), [("model".to_owned(), FormRule::NotOffered)]);
    let offer = r.agents.offer_for(&UserId::new("ann")).await.unwrap();
    let ids: Vec<&str> = offer.models.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids, ["m1"]);
}

#[tokio::test]
async fn the_offer_of_a_person_lists_their_own_models_after_the_platforms_and_no_one_elses() {
    let r = rig(true);
    ann_sets_her_key(&r).await;
    let ann = r.agents.offer_for(&UserId::new("ann")).await.unwrap();
    let ids: Vec<&str> = ann.models.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids, ["m1", "own.openai.gpt-5"]);
    // the person reads the gateway's label, not the name
    let own = ann
        .models
        .iter()
        .find(|m| m.id == "own.openai.gpt-5")
        .unwrap();
    assert_eq!(own.label, "Model gpt-5");
    let bob = r.agents.offer_for(&UserId::new("bob")).await.unwrap();
    let ids: Vec<&str> = bob.models.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids, ["m1"]);
}

#[tokio::test]
async fn a_run_that_is_not_the_owners_on_a_kombi_with_an_own_model_is_refused_and_nothing_falls_back()
 {
    let r = rig(true);
    ann_sets_her_key(&r).await;
    let made = r
        .agents
        .create(&who("ann"), None, &form("own.openai.gpt-5"), draw(1))
        .await
        .unwrap();
    // the owner and the model of the Kombi, as the run path reads them from the row
    let (owner, model) = r.agents.kombi_of(made.id.as_str()).await.unwrap().unwrap();
    assert_eq!(
        (owner, model.as_str()),
        (UserId::new("ann"), "own.openai.gpt-5")
    );
    // the owner's own run is fine; anyone else's is refused clearly, with no other key and no platform model
    r.keys
        .check_run(&model, &UserId::new("ann"), &UserId::new("ann"))
        .unwrap();
    let err = r
        .keys
        .check_run(&model, &UserId::new("bob"), &UserId::new("ann"))
        .unwrap_err();
    assert_eq!(err, orch_app::ModelKeyRefusal::OwnerOnly);
    assert_eq!(err.code(), "model_key_owner_only");
    // a Kombi on a platform model is anybody's
    r.keys
        .check_run("m1", &UserId::new("bob"), &UserId::new("ann"))
        .unwrap();
    // an id that is no Kombi has none
    assert_eq!(r.agents.kombi_of("coder").await.unwrap(), None);
}
