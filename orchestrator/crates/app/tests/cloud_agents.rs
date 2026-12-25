//! The service behind `createCloudAgent`, `listMyCloudAgents` and `deleteCloudAgent` (ADR 0131), over
//! the in-memory platform, store and tier source.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use orch_app::{
    AppError, CloudAgentDraw, CloudAgentMemberView, CloudAgentRefusal, CloudAgentService,
    CloudAgentSettings,
};
use orch_core::{
    CloudAgentForm, CloudAgentId, CloudAgentKind, CloudAgentOffer, CloudAgentSkill,
    CloudAgentState, FormRule, SkillLimits, Tier, TierLimits, Timestamp, UserId,
};
use orch_ports::memory::{FixedTier, MemoryCloudAgentStore, MemoryCloudAgents};
use orch_ports::{CloudAgentStore, CloudAgents, Principal};

fn who(name: &str) -> Principal {
    Principal::of(UserId::new(name))
}

fn offer() -> CloudAgentOffer {
    CloudAgentOffer {
        kinds: BTreeSet::from([CloudAgentKind::Folder]),
        models: BTreeSet::from(["m1".to_owned()]),
        tool_servers: BTreeSet::from(["websearch".to_owned()]),
        per_agent_tool_servers: Default::default(),
        skills: SkillLimits::default(),
    }
}

fn form(title: &str) -> CloudAgentForm {
    CloudAgentForm {
        kind: CloudAgentKind::Folder,
        title: title.to_owned(),
        description: "One line".to_owned(),
        instructions: "You help.\n".to_owned(),
        model: "m1".to_owned(),
        tool_servers: BTreeSet::from(["websearch".to_owned()]),
        skills: Vec::new(),
        role: None,
        tool_bindings: None,
        removed_github_call: orch_core::IgnoredKey,
    }
}

fn skill(name: &str, text: &str) -> CloudAgentSkill {
    CloudAgentSkill {
        name: name.to_owned(),
        description: format!("Use for {name}."),
        text: text.to_owned(),
        files: BTreeMap::new(),
    }
}

fn draw(n: u8) -> CloudAgentDraw {
    CloudAgentDraw {
        now: Timestamp::from_second(1_790_000_000 + i64::from(n)).unwrap(),
        entropy: [n; 16],
    }
}

fn limits() -> TierLimits {
    TierLimits::new(
        BTreeMap::from([
            (Tier::parse("none").unwrap(), 2),
            (Tier::parse("higher").unwrap(), 10),
        ]),
        1,
    )
    .unwrap()
}

struct Rig {
    service: CloudAgentService,
    store: MemoryCloudAgentStore,
    platform: MemoryCloudAgents,
}

fn rig_with(limits: Option<TierLimits>, tier: Option<&str>) -> Rig {
    let store = MemoryCloudAgentStore::new();
    let platform = MemoryCloudAgents::new();
    let mut settings = CloudAgentSettings::new(offer(), limits);
    settings.lock_wait = Duration::from_millis(300);
    let service = CloudAgentService::new(
        store.clone(),
        platform.clone(),
        FixedTier(tier.map(|t| Tier::parse(t).unwrap())),
        settings,
    );
    Rig {
        service,
        store,
        platform,
    }
}

fn rig() -> Rig {
    rig_with(None, None)
}

fn refusal(err: AppError) -> CloudAgentRefusal {
    match err {
        AppError::CloudAgent(r) => r,
        other => panic!("not a cloud agent refusal: {other:?}"),
    }
}

#[tokio::test]
async fn an_application_without_the_section_is_off() {
    // The application holds no service: that is `App::create_cloud_agent`'s answer, tested in the
    // API. Here, the refusal's own code.
    assert_eq!(
        CloudAgentRefusal::Off.code().unwrap().as_str(),
        "cloud_agents_off"
    );
}

#[tokio::test]
async fn a_form_that_breaks_a_rule_is_invalid_with_its_field_and_rule() {
    let r = rig();
    let mut bad = form("");
    bad.model = "nope".to_owned();
    let err = refusal(
        r.service
            .create(&who("ann"), None, &bad, draw(1))
            .await
            .unwrap_err(),
    );
    let CloudAgentRefusal::Invalid(issues) = err else {
        panic!("not invalid: {err:?}");
    };
    let got: Vec<(&str, FormRule)> = issues.iter().map(|i| (i.field.as_str(), i.rule)).collect();
    assert_eq!(
        got,
        [("title", FormRule::Empty), ("model", FormRule::NotOffered)]
    );
    // Nothing was made, and the platform was not asked.
    assert_eq!(r.store.rows(), 0);
    assert!(r.platform.limits_sent().is_empty());
}

#[tokio::test]
async fn a_create_answers_the_agent_starting_and_keeps_a_row() {
    let r = rig();
    let made = r
        .service
        .create(&who("ann"), None, &form("One"), draw(1))
        .await
        .unwrap();
    assert_eq!(made.state, CloudAgentState::Starting);
    assert_eq!(made.title, "One");
    assert_eq!(made.kind, CloudAgentKind::Folder);
    // The id is `k-<owner hex 24>-<6 of a-z and 0-9>`, 33 characters, and it is the platform's name.
    assert_eq!(made.id.as_str().len(), 33);
    assert!(CloudAgentId::parse(made.id.as_str()).is_ok());
    assert_eq!(r.store.rows(), 1);
    let listed = r.service.list(&who("ann")).await.unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, made.id);
}

#[tokio::test]
async fn the_id_carries_the_owner_key_of_the_caller_and_a_random_suffix() {
    let r = rig();
    let a = r
        .service
        .create(&who("ann"), None, &form("A"), draw(1))
        .await
        .unwrap();
    let b = r
        .service
        .create(&who("ann"), None, &form("B"), draw(2))
        .await
        .unwrap();
    assert_eq!(a.id.owner(), b.id.owner());
    assert_ne!(a.id, b.id);
    let bob = r
        .service
        .create(&who("bob"), None, &form("C"), draw(1))
        .await
        .unwrap();
    assert_ne!(a.id.owner(), bob.id.owner());
}

#[tokio::test]
async fn a_list_shows_only_the_callers_agents() {
    let r = rig();
    r.service
        .create(&who("ann"), None, &form("Ann's"), draw(1))
        .await
        .unwrap();
    r.service
        .create(&who("bob"), None, &form("Bob's"), draw(2))
        .await
        .unwrap();
    let ann = r.service.list(&who("ann")).await.unwrap();
    assert_eq!(ann.len(), 1);
    assert_eq!(ann[0].title, "Ann's");
    assert!(r.service.list(&who("carol")).await.unwrap().is_empty());
}

#[tokio::test]
async fn another_owners_id_is_not_found_and_nothing_is_deleted() {
    let r = rig();
    let made = r
        .service
        .create(&who("ann"), None, &form("Ann's"), draw(1))
        .await
        .unwrap();
    let err = refusal(
        r.service
            .delete(&who("bob"), made.id.as_str())
            .await
            .unwrap_err(),
    );
    assert_eq!(err, CloudAgentRefusal::NotFound);
    // A text that is no id at all is the same answer.
    let err = refusal(r.service.delete(&who("bob"), "x").await.unwrap_err());
    assert_eq!(err, CloudAgentRefusal::NotFound);
    assert_eq!(r.service.list(&who("ann")).await.unwrap().len(), 1);
    r.service
        .delete(&who("ann"), made.id.as_str())
        .await
        .unwrap();
    assert!(r.service.list(&who("ann")).await.unwrap().is_empty());
    assert_eq!(r.store.rows(), 0);
    // A second delete of the same id is not found.
    let err = refusal(
        r.service
            .delete(&who("ann"), made.id.as_str())
            .await
            .unwrap_err(),
    );
    assert_eq!(err, CloudAgentRefusal::NotFound);
}

#[tokio::test]
async fn no_limit_is_sent_when_none_is_configured() {
    let r = rig_with(None, Some("higher"));
    r.service
        .create(&who("ann"), Some("higher"), &form("One"), draw(1))
        .await
        .unwrap();
    assert_eq!(r.platform.limits_sent(), vec![None]);
}

#[tokio::test]
async fn the_limit_sent_is_the_one_of_the_callers_tier() {
    for (tier, expected) in [
        (Some("none"), 2),
        (Some("higher"), 10),
        // a tier the table lacks, and no tier, get `unknown`
        (Some("gold"), 1),
        (None, 1),
    ] {
        let r = rig_with(Some(limits()), tier);
        r.service
            .create(&who("ann"), tier, &form("One"), draw(1))
            .await
            .unwrap();
        assert_eq!(r.platform.limits_sent(), vec![Some(expected)], "{tier:?}");
    }
}

#[tokio::test]
async fn the_platforms_refusal_at_the_limit_is_cloud_agent_limit_and_leaves_no_row() {
    let r = rig_with(Some(limits()), Some("none"));
    for n in 1..=2 {
        r.service
            .create(&who("ann"), Some("none"), &form("x"), draw(n))
            .await
            .unwrap();
    }
    let err = refusal(
        r.service
            .create(&who("ann"), Some("none"), &form("x"), draw(3))
            .await
            .unwrap_err(),
    );
    assert_eq!(
        err,
        CloudAgentRefusal::Limit {
            limit: 2,
            in_use: 2
        }
    );
    assert_eq!(r.store.rows(), 2);
    // A delete frees a place.
    let first = r.service.list(&who("ann")).await.unwrap()[0].id.clone();
    r.service.delete(&who("ann"), first.as_str()).await.unwrap();
    r.service
        .create(&who("ann"), Some("none"), &form("x"), draw(4))
        .await
        .unwrap();
}

#[tokio::test]
async fn a_platform_that_is_down_fails_the_create_and_keeps_the_row() {
    let r = rig();
    r.platform.set_unavailable(true);
    let err = refusal(
        r.service
            .create(&who("ann"), None, &form("One"), draw(1))
            .await
            .unwrap_err(),
    );
    assert_eq!(err, CloudAgentRefusal::Unavailable);
    // Nobody can say the platform holds nothing of the id, so the row stays for the person to delete.
    assert_eq!(r.store.rows(), 1);
    // A list says so too, and a delete keeps the row.
    r.platform.set_unavailable(false);
    let made = r
        .service
        .create(&who("ann"), None, &form("One"), draw(2))
        .await
        .unwrap();
    r.platform.set_unavailable(true);
    assert_eq!(
        refusal(r.service.list(&who("ann")).await.unwrap_err()),
        CloudAgentRefusal::Unavailable
    );
    assert_eq!(
        refusal(
            r.service
                .delete(&who("ann"), made.id.as_str())
                .await
                .unwrap_err()
        ),
        CloudAgentRefusal::Unavailable
    );
    assert_eq!(r.store.rows(), 2);
}

#[tokio::test]
async fn a_row_with_no_platform_agent_lists_as_failed_and_can_be_deleted() {
    let r = rig();
    let made = r
        .service
        .create(&who("ann"), None, &form("One"), draw(1))
        .await
        .unwrap();
    // The platform lost the agent (a create that stopped half way leaves the same).
    let owner = orch_app::Provisioning::owner_of(&UserId::new("ann"));
    r.platform.delete(&owner, &made.id).await.unwrap();
    let listed = r.service.list(&who("ann")).await.unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, made.id);
    assert_eq!(listed[0].title, "One");
    assert_eq!(listed[0].state, CloudAgentState::Failed);
    r.service
        .delete(&who("ann"), made.id.as_str())
        .await
        .unwrap();
    assert_eq!(r.store.rows(), 0);
}

#[tokio::test]
async fn a_second_call_of_one_person_waits_and_is_busy_past_the_bound() {
    let r = rig();
    // Somebody holds the person's lock (the other create, mid-write).
    let held = r
        .store
        .lock(&UserId::new("ann"), Duration::from_secs(1))
        .await
        .unwrap();
    let started = std::time::Instant::now();
    let err = refusal(
        r.service
            .create(&who("ann"), None, &form("One"), draw(1))
            .await
            .unwrap_err(),
    );
    assert_eq!(err, CloudAgentRefusal::Busy);
    assert!(started.elapsed() >= Duration::from_millis(250));
    let own = CloudAgentId::new(
        orch_app::Provisioning::owner_of(&UserId::new("ann")).as_str(),
        "aaaaaa",
    )
    .unwrap();
    let err = refusal(
        r.service
            .delete(&who("ann"), own.as_str())
            .await
            .unwrap_err(),
    );
    assert_eq!(err, CloudAgentRefusal::Busy);
    // Another person is not held up, and a list takes no lock.
    r.service
        .create(&who("bob"), None, &form("Bob's"), draw(2))
        .await
        .unwrap();
    assert!(r.service.list(&who("ann")).await.unwrap().is_empty());
    drop(held);
    r.service
        .create(&who("ann"), None, &form("One"), draw(3))
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn two_creates_of_one_person_at_once_are_one_after_the_other() {
    let r = rig_with(Some(limits()), Some("none"));
    // The limit is 2. Five creates at once: exactly two win, and the platform saw them one by one.
    let results = futures::future::join_all((1..=5u8).map(|n| {
        let service = r.service.clone();
        async move {
            service
                .create(&who("ann"), Some("none"), &form("x"), draw(n))
                .await
        }
    }))
    .await;
    let made = results.iter().filter(|r| r.is_ok()).count();
    assert_eq!(made, 2);
    for failed in results.into_iter().filter_map(Result::err) {
        assert!(matches!(
            refusal(failed),
            CloudAgentRefusal::Limit { limit: 2, .. }
        ));
    }
    assert_eq!(r.store.rows(), 2);
}

#[tokio::test]
async fn an_update_changes_the_agent_and_its_row_and_keeps_the_id() {
    let r = rig();
    let made = r
        .service
        .create(&who("ann"), None, &form("One"), draw(1))
        .await
        .unwrap();
    let mut new = form("Renamed");
    new.tool_servers = BTreeSet::new();
    let updated = r
        .service
        .update(&who("ann"), made.id.as_str(), &new)
        .await
        .unwrap();
    assert_eq!(updated.id, made.id);
    assert_eq!(updated.title, "Renamed");
    let listed = r.service.list(&who("ann")).await.unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, made.id);
    assert_eq!(listed[0].title, "Renamed");
    let row = r.store.list(&UserId::new("ann")).await.unwrap().remove(0);
    assert_eq!(row.id, made.id);
    assert_eq!(row.form, new);
    assert_eq!(r.store.rows(), 1);
}

#[tokio::test]
async fn an_update_is_checked_as_a_create_is_and_never_changes_the_kind() {
    let r = rig();
    let made = r
        .service
        .create(&who("ann"), None, &form("One"), draw(1))
        .await
        .unwrap();
    let mut bad = form("");
    bad.model = "nope".to_owned();
    let CloudAgentRefusal::Invalid(issues) = refusal(
        r.service
            .update(&who("ann"), made.id.as_str(), &bad)
            .await
            .unwrap_err(),
    ) else {
        panic!("not invalid");
    };
    assert_eq!(issues.len(), 2);
    // Another kind: `kind` is invalid (here the deployment offers only folders, so it is not offered;
    // with coder offered it is the agent's kind that decides).
    let mut coder = form("One");
    coder.kind = CloudAgentKind::Coder;
    let CloudAgentRefusal::Invalid(issues) = refusal(
        r.service
            .update(&who("ann"), made.id.as_str(), &coder)
            .await
            .unwrap_err(),
    ) else {
        panic!("not invalid");
    };
    assert_eq!(issues[0].field, "kind");
    assert_eq!(r.service.list(&who("ann")).await.unwrap()[0].title, "One");
}

#[tokio::test]
async fn the_kind_of_an_agent_is_kept_when_the_deployment_offers_both() {
    let store = MemoryCloudAgentStore::new();
    let mut both = offer();
    both.kinds.insert(CloudAgentKind::Coder);
    let service = CloudAgentService::new(
        store,
        MemoryCloudAgents::new(),
        FixedTier(None),
        CloudAgentSettings::new(both, None),
    );
    let made = service
        .create(&who("ann"), None, &form("One"), draw(1))
        .await
        .unwrap();
    let mut coder = form("One");
    coder.kind = CloudAgentKind::Coder;
    let CloudAgentRefusal::Invalid(issues) = refusal(
        service
            .update(&who("ann"), made.id.as_str(), &coder)
            .await
            .unwrap_err(),
    ) else {
        panic!("not invalid");
    };
    assert_eq!(
        (issues[0].field.as_str(), issues[0].rule),
        ("kind", FormRule::NotOffered)
    );
}

#[tokio::test]
async fn another_owners_or_an_absent_agent_is_not_found_on_update() {
    let r = rig();
    let made = r
        .service
        .create(&who("ann"), None, &form("One"), draw(1))
        .await
        .unwrap();
    for (person, id) in [("bob", made.id.as_str()), ("ann", "x")] {
        let err = refusal(
            r.service
                .update(&who(person), id, &form("Taken"))
                .await
                .unwrap_err(),
        );
        assert_eq!(err, CloudAgentRefusal::NotFound);
    }
    assert_eq!(r.service.list(&who("ann")).await.unwrap()[0].title, "One");
}

#[tokio::test]
async fn an_update_runs_under_the_lock_and_a_down_platform_changes_nothing() {
    let r = rig();
    let made = r
        .service
        .create(&who("ann"), None, &form("One"), draw(1))
        .await
        .unwrap();
    {
        let _held = r
            .store
            .lock(&UserId::new("ann"), Duration::from_secs(1))
            .await
            .unwrap();
        let err = refusal(
            r.service
                .update(&who("ann"), made.id.as_str(), &form("Two"))
                .await
                .unwrap_err(),
        );
        assert_eq!(err, CloudAgentRefusal::Busy);
    }
    r.platform.set_unavailable(true);
    let err = refusal(
        r.service
            .update(&who("ann"), made.id.as_str(), &form("Two"))
            .await
            .unwrap_err(),
    );
    assert_eq!(err, CloudAgentRefusal::Unavailable);
    r.platform.set_unavailable(false);
    let row = r.store.list(&UserId::new("ann")).await.unwrap().remove(0);
    assert_eq!(row.form.title, "One");
}

#[tokio::test]
async fn the_offer_lists_kinds_models_and_tool_servers_with_their_labels() {
    let mut settings = CloudAgentSettings::new(offer(), None);
    settings
        .model_labels
        .insert("m1".to_owned(), "Model one".to_owned());
    settings
        .tool_server_names
        .insert("websearch".to_owned(), "Web search".to_owned());
    let service = CloudAgentService::new(
        MemoryCloudAgentStore::new(),
        MemoryCloudAgents::new(),
        FixedTier(None),
        settings,
    );
    let view = service.offer();
    assert_eq!(view.kinds, [CloudAgentKind::Folder]);
    assert_eq!(view.models.len(), 1);
    assert_eq!(
        (view.models[0].id.as_str(), view.models[0].label.as_str()),
        ("m1", "Model one")
    );
    assert_eq!(view.tool_servers.len(), 1);
    assert_eq!(
        (
            view.tool_servers[0].id.as_str(),
            view.tool_servers[0].name.as_str()
        ),
        ("websearch", "Web search")
    );
    // A model with no label is shown by its id.
    let bare = CloudAgentService::new(
        MemoryCloudAgentStore::new(),
        MemoryCloudAgents::new(),
        FixedTier(None),
        CloudAgentSettings::new(offer(), None),
    );
    assert_eq!(bare.offer().models[0].label, "m1");
}

#[tokio::test]
async fn a_listed_entry_carries_the_instructions_and_the_model_of_the_create_and_of_an_update() {
    let r = rig();
    let made = r
        .service
        .create(&who("ann"), None, &form("One"), draw(1))
        .await
        .unwrap();
    assert_eq!(made.instructions, "You help.\n");
    assert_eq!(made.model, "m1");
    let listed = r.service.list(&who("ann")).await.unwrap();
    assert_eq!(listed[0].instructions, "You help.\n");
    assert_eq!(listed[0].model, "m1");

    let mut new = form("One");
    new.instructions = "You help differently.\n\nWith lines.".to_owned();
    let updated = r
        .service
        .update(&who("ann"), made.id.as_str(), &new)
        .await
        .unwrap();
    assert_eq!(updated.instructions, new.instructions);
    let listed = r.service.list(&who("ann")).await.unwrap();
    assert_eq!(listed[0].instructions, new.instructions);

    // a failed row (no agent on the platform) still carries them, so it can be edited or read
    let owner = orch_app::Provisioning::owner_of(&UserId::new("ann"));
    r.platform.delete(&owner, &made.id).await.unwrap();
    let listed = r.service.list(&who("ann")).await.unwrap();
    assert_eq!(listed[0].state, CloudAgentState::Failed);
    assert_eq!(listed[0].instructions, new.instructions);
}

#[tokio::test]
async fn a_create_and_an_update_keep_the_skills_and_the_owners_list_carries_their_text() {
    let r = rig();
    let mut f = form("One");
    f.skills = vec![
        skill("trip-planner", "# Steps\n"),
        skill("budget", "Add up.\n"),
    ];
    let made = r
        .service
        .create(&who("ann"), None, &f, draw(1))
        .await
        .unwrap();
    assert_eq!(made.skills, f.skills);
    let row = r.store.list(&UserId::new("ann")).await.unwrap().remove(0);
    assert_eq!(row.form.skills, f.skills);
    let listed = r.service.list(&who("ann")).await.unwrap();
    assert_eq!(listed[0].skills[0].text, "# Steps\n");
    // an update replaces the list
    f.skills = vec![skill("budget", "Add up again.\n")];
    let updated = r
        .service
        .update(&who("ann"), made.id.as_str(), &f)
        .await
        .unwrap();
    assert_eq!(updated.skills, f.skills);
    let listed = r.service.list(&who("ann")).await.unwrap();
    assert_eq!(listed[0].skills.len(), 1);
    assert_eq!(listed[0].skills[0].text, "Add up again.\n");
    // and none removes them
    f.skills.clear();
    r.service
        .update(&who("ann"), made.id.as_str(), &f)
        .await
        .unwrap();
    assert!(
        r.service.list(&who("ann")).await.unwrap()[0]
            .skills
            .is_empty()
    );
}

#[tokio::test]
async fn a_form_with_a_bad_skill_is_refused_by_create_and_update_and_nothing_is_kept() {
    let r = rig();
    let made = r
        .service
        .create(&who("ann"), None, &form("One"), draw(1))
        .await
        .unwrap();
    let too_big = {
        let mut s = skill("big", "x");
        s.text = "x".repeat(orch_core::DEFAULT_MAX_SKILL_BYTES + 1);
        s
    };
    let many: Vec<_> = (0..1001).map(|i| skill(&format!("s{i}"), "t")).collect();
    let cases: Vec<(Vec<CloudAgentSkill>, &str, FormRule)> = vec![
        (
            vec![skill("a", "---\nallowed-tools: Bash\n---\nhi")],
            "skills[0].text",
            FormRule::Frontmatter,
        ),
        (
            vec![skill("a", "---\nmodel: other\n---\nhi")],
            "skills[0].text",
            FormRule::Frontmatter,
        ),
        (
            vec![skill("a", "x"), skill("a", "y")],
            "skills[1].name",
            FormRule::Duplicate,
        ),
        (
            vec![skill("Bad Name", "x")],
            "skills[0].name",
            FormRule::Format,
        ),
        (vec![too_big], "skills[0]", FormRule::TooLong),
        (many, "skills", FormRule::TooMany),
    ];
    for (skills, field, rule) in cases {
        let mut f = form("Two");
        f.skills = skills;
        for err in [
            r.service.create(&who("ann"), None, &f, draw(2)).await,
            r.service.update(&who("ann"), made.id.as_str(), &f).await,
        ] {
            let CloudAgentRefusal::Invalid(issues) = refusal(err.unwrap_err()) else {
                panic!("not invalid");
            };
            assert!(
                issues.iter().any(|i| i.field == field && i.rule == rule),
                "{field} {rule:?} in {issues:?}"
            );
        }
    }
    assert_eq!(r.store.rows(), 1);
    assert_eq!(r.service.list(&who("ann")).await.unwrap()[0].title, "One");
}

#[tokio::test]
async fn a_member_of_a_shared_kombi_reads_names_and_descriptions_never_the_text() {
    let r = rig();
    let mut f = form("One");
    let mut s = skill("trip-planner", "SECRET-SKILL-TEXT");
    s.files
        .insert("references/a.md".into(), "SECRET-SKILL-FILE".into());
    f.instructions = "SECRET-INSTRUCTIONS\n".into();
    f.skills = vec![s, skill("budget", "SECRET-OTHER")];
    let made = r
        .service
        .create(&who("ann"), None, &f, draw(1))
        .await
        .unwrap();
    let member = CloudAgentMemberView::of(made.id.clone(), &f);
    assert_eq!(member.id, made.id);
    assert_eq!(member.title, "One");
    assert_eq!(
        member
            .skills
            .iter()
            .map(|s| (s.name.as_str(), s.description.as_str()))
            .collect::<Vec<_>>(),
        [
            ("trip-planner", "Use for trip-planner."),
            ("budget", "Use for budget.")
        ]
    );
    let shown = format!("{member:?} {}", serde_json::to_string(&member).unwrap());
    for secret in [
        "SECRET-SKILL-TEXT",
        "SECRET-SKILL-FILE",
        "SECRET-OTHER",
        "SECRET-INSTRUCTIONS",
    ] {
        assert!(!shown.contains(secret), "{secret} in {shown}");
    }
    // and the owner's view never prints text in its Debug
    assert!(!format!("{made:?}").contains("SECRET"));
}

#[tokio::test]
async fn the_offer_says_the_skill_limits_and_a_deployment_may_change_the_size() {
    let r = rig();
    let view = r.service.offer();
    assert_eq!(view.skills.max_skills, 1000);
    assert_eq!(view.skills.max_skill_bytes, 256 * 1024);
    let mut roomy = offer();
    roomy.skills.max_skill_bytes = 1024 * 1024;
    let service = CloudAgentService::new(
        MemoryCloudAgentStore::new(),
        MemoryCloudAgents::new(),
        FixedTier(None),
        CloudAgentSettings::new(roomy, None),
    );
    assert_eq!(service.offer().skills.max_skill_bytes, 1024 * 1024);
}
