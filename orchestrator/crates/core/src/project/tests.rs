#![allow(clippy::unwrap_used)]

use super::*;

const DAY: i64 = 86_400;

fn at(second: i64) -> Timestamp {
    Timestamp::from_second(1_800_000_000 + second).unwrap()
}

fn user(name: &str) -> UserId {
    UserId::new(name)
}

fn person_id(n: u128) -> ProjectPersonId {
    ProjectPersonId(Uuid::from_u128(n))
}

fn pledge(revision: u64, monthly_limit: u64) -> KeptPledge {
    KeptPledge {
        statement: "abc".to_owned(),
        revision,
        monthly_limit,
        person_limit: None,
        currency: "EUR".to_owned(),
        signed_at: at(0),
    }
}

fn digest(n: u8) -> String {
    format!("{n:064x}")
}

fn invitation(n: u8, role: ProjectRole, second: i64) -> ProjectInvitation {
    ProjectInvitation {
        id: ProjectInvitationId(Uuid::from_u128(u128::from(n))),
        label: "for a friend".to_owned(),
        role,
        digest: digest(n),
        created_at: at(second),
        expires_at: at(second + 7 * DAY),
        accepted: false,
    }
}

/// Ana owns it (person 1), and signed a pledge.
fn project() -> Project {
    let ana = user("ana");
    let mut project = Project::new(
        NewProject {
            id: ProjectId(Uuid::from_u128(7)),
            person: person_id(1),
            owner: &ana,
            name: " Class 4b ",
            about: "Our work\nthis year",
            my_name: "Ana",
        },
        at(0),
    )
    .unwrap();
    project.put_pledge(&ana, pledge(1, 5)).unwrap();
    project
}

fn joined(project: &mut Project, name: &str, n: u8, role: ProjectRole) {
    project
        .invite(&user("ana"), invitation(n, role, 1))
        .unwrap();
    project
        .join(
            &user(name),
            &digest(n),
            person_id(u128::from(n)),
            name,
            at(2),
        )
        .unwrap();
}

/// Ana owns it, Max manages it, Mia and Moe are members.
fn full() -> Project {
    let mut project = project();
    joined(&mut project, "max", 2, ProjectRole::Manager);
    joined(&mut project, "mia", 3, ProjectRole::Member);
    joined(&mut project, "moe", 4, ProjectRole::Member);
    project
}

#[test]
fn a_new_project_has_its_owner_alone_and_is_paused() {
    let ana = user("ana");
    let new = |name, my_name, about| {
        Project::new(
            NewProject {
                id: ProjectId(Uuid::nil()),
                person: person_id(1),
                owner: &ana,
                name,
                about,
                my_name,
            },
            at(0),
        )
    };
    let made = new(" Class 4b ", "Ana", "").unwrap();
    assert_eq!(made.name, "Class 4b");
    assert_eq!(made.paused(), Some(ProjectPause::NoPledge));
    assert_eq!(made.owner().unwrap().id, person_id(1));
    let long = "x".repeat(81);
    for (name, my_name, about, field) in [
        (" ", "Ana", "", "name"),
        ("two\nlines", "Ana", "", "name"),
        (long.as_str(), "Ana", "", "name"),
        ("ok", "", "", "myName"),
        ("ok", "Ana", "a\0b", "about"),
    ] {
        assert_eq!(
            new(name, my_name, about),
            Err(ProjectRefusal::Invalid(field))
        );
    }
}

#[test]
fn a_stranger_is_told_of_no_project_by_any_change() {
    let eve = user("eve");
    let mut p = full();
    let before = p.clone();
    let not_found = Err(ProjectRefusal::NotFound);
    assert_eq!(p.person_of(&eve).map(|_| ()), not_found);
    assert_eq!(
        p.update(&eve, Some("x"), None, None, None, at(3)),
        not_found
    );
    assert_eq!(p.check_delete(&eve, "Class 4b"), not_found);
    assert_eq!(
        p.set_role(&eve, person_id(3), ProjectRole::Manager),
        not_found
    );
    assert_eq!(p.remove(&eve, person_id(3), at(3)), not_found);
    assert_eq!(
        p.invite(&eve, invitation(9, ProjectRole::Member, 3)),
        not_found
    );
    assert_eq!(
        p.revoke(&eve, ProjectInvitationId(Uuid::from_u128(2))),
        not_found
    );
    assert_eq!(p.put_pledge(&eve, pledge(9, 9)), not_found);
    assert_eq!(p.offer(&eve, person_id(3)), not_found);
    assert_eq!(p.withdraw_offer(&eve), not_found);
    assert_eq!(p.answer_offer(&eve, Some(pledge(9, 9)), at(3)), not_found);
    assert_eq!(p, before);
}

#[test]
fn each_role_does_what_the_table_says() {
    let (ana, max, mia) = (user("ana"), user("max"), user("mia"));
    let forbidden = Err(ProjectRefusal::Forbidden);
    let mut p = full();
    assert_eq!(
        p.update(&mia, Some("x"), None, None, None, at(3)),
        forbidden
    );
    assert_eq!(
        p.update(&mia, None, None, None, Some(false), at(3)),
        forbidden
    );
    assert!(p.learning);
    p.update(&max, Some("Class 5b"), None, Some(true), None, at(3))
        .unwrap();
    assert_eq!(
        (p.name.as_str(), p.about.as_str()),
        ("Class 5b", "Our work\nthis year")
    );
    assert!(p.chat_memory && p.learning && p.updated_at == at(3));
    p.update(&max, None, None, None, Some(false), at(4))
        .unwrap();
    assert!(p.chat_memory && !p.learning && p.updated_at == at(4));

    for who in [&max, &mia] {
        assert_eq!(p.check_delete(who, "Class 5b"), forbidden);
        assert_eq!(
            p.set_role(who, person_id(4), ProjectRole::Manager),
            forbidden
        );
        assert_eq!(p.put_pledge(who, pledge(9, 9)), forbidden);
        assert_eq!(p.offer(who, person_id(4)), forbidden);
        assert_eq!(p.withdraw_offer(who), forbidden);
        assert_eq!(
            p.invite(who, invitation(9, ProjectRole::Manager, 3)),
            forbidden
        );
    }
    assert_eq!(
        p.invite(&mia, invitation(9, ProjectRole::Member, 3)),
        forbidden
    );
    p.invite(&max, invitation(9, ProjectRole::Member, 3))
        .unwrap();
    assert_eq!(
        p.check_delete(&ana, "class 5b"),
        Err(ProjectRefusal::Invalid("confirm"))
    );
    assert_eq!(p.check_delete(&ana, "Class 5b"), Ok(()));
    p.set_role(&ana, person_id(4), ProjectRole::Manager)
        .unwrap();
    assert_eq!(
        p.person_of(&user("moe")).unwrap().role,
        ProjectRole::Manager
    );
    // The owner's role is given by an offer alone, and never taken by a role.
    for (person, role) in [(1, ProjectRole::Member), (4, ProjectRole::Owner)] {
        assert_eq!(
            p.set_role(&ana, person_id(person), role),
            Err(ProjectRefusal::Invalid("role"))
        );
    }
}

#[test]
fn who_removes_whom_and_who_leaves() {
    let forbidden = Err(ProjectRefusal::Forbidden);
    let p = full();
    let tried = |by: &str, person| p.clone().remove(&user(by), person_id(person), at(3));
    assert_eq!(tried("mia", 4), forbidden);
    assert_eq!(tried("max", 1), forbidden);
    assert_eq!(tried("ana", 1), forbidden, "an owner does not leave");
    assert_eq!(tried("ana", 99), Err(ProjectRefusal::PersonNotFound));
    for (by, person) in [("ana", 2), ("ana", 3), ("max", 3), ("max", 2), ("mia", 3)] {
        assert_eq!(tried(by, person), Ok(()), "{by} {person}");
    }

    let mut p = p;
    p.offer(&user("ana"), person_id(3)).unwrap();
    p.remove(&user("max"), person_id(3), at(3)).unwrap();
    assert_eq!(p.person_of(&user("mia")), Err(ProjectRefusal::NotFound));
    assert_eq!(p.present().len(), 3);
    assert_eq!(p.offered_to, None, "an offer to somebody who left is gone");
    let again = p.remove(&user("ana"), person_id(3), at(4));
    assert_eq!(again, Err(ProjectRefusal::PersonNotFound));
}

#[test]
fn a_person_who_comes_back_keeps_their_id_and_not_their_role() {
    let mut p = full();
    p.remove(&user("ana"), person_id(2), at(3)).unwrap();
    p.invite(&user("ana"), invitation(8, ProjectRole::Member, 4))
        .unwrap();
    p.join(&user("max"), &digest(8), person_id(8), "Maxim", at(5))
        .unwrap();
    let max = p.person_of(&user("max")).unwrap();
    assert_eq!(
        (max.id, max.role, max.name.as_str()),
        (person_id(2), ProjectRole::Member, "Maxim")
    );
}

#[test]
fn an_invitation_is_good_once_for_a_week_and_after_a_pledge() {
    let ana = user("ana");
    let mut p = project();
    p.put_pledge(&ana, pledge(2, 0)).unwrap();
    let refused = p.invite(&ana, invitation(2, ProjectRole::Member, 1));
    assert_eq!(
        refused,
        Err(ProjectRefusal::PledgeNeeded),
        "a limit of zero ends the pledge"
    );
    p.put_pledge(&ana, pledge(3, 5)).unwrap();
    let owner = p.invite(&ana, invitation(2, ProjectRole::Owner, 1));
    assert_eq!(owner, Err(ProjectRefusal::Invalid("role")));
    p.invite(&ana, invitation(2, ProjectRole::Member, 1))
        .unwrap();

    let gone = Err(ProjectRefusal::InvitationNotFound);
    let late = at(1 + 7 * DAY);
    assert_eq!(
        p.clone()
            .join(&user("mia"), &digest(2), person_id(2), "Mia", late),
        gone
    );
    assert_eq!(
        p.join(&user("mia"), &digest(5), person_id(2), "Mia", at(2)),
        gone
    );
    // Somebody who is in it does not use the invitation up.
    p.join(&ana, &digest(2), person_id(2), "Ana", at(2))
        .unwrap();
    p.join(&user("mia"), &digest(2), person_id(2), "Mia", at(2))
        .unwrap();
    assert_eq!(
        p.join(&user("moe"), &digest(2), person_id(3), "Moe", at(2)),
        gone
    );
    let id = ProjectInvitationId(Uuid::from_u128(2));
    assert_eq!(
        p.revoke(&ana, id),
        gone,
        "a membership is not ended by its invitation"
    );

    p.invite(&ana, invitation(3, ProjectRole::Member, 2))
        .unwrap();
    p.revoke(&ana, ProjectInvitationId(Uuid::from_u128(3)))
        .unwrap();
    assert_eq!(
        p.join(&user("moe"), &digest(3), person_id(3), "Moe", at(3)),
        gone
    );
    p.invite(&ana, invitation(4, ProjectRole::Member, 30 * DAY))
        .unwrap();
    assert_eq!(p.invitations.len(), 1, "the ended ones are forgotten");
}

#[test]
fn people_and_open_invitations_are_fifty_together() {
    let ana = user("ana");
    let mut p = project();
    joined(&mut p, "mia", 2, ProjectRole::Member);
    for n in 3..=50 {
        p.invite(&ana, invitation(n, ProjectRole::Member, 3))
            .unwrap();
    }
    let one_more = invitation(51, ProjectRole::Member, 3);
    assert_eq!(
        p.invite(&ana, one_more.clone()),
        Err(ProjectRefusal::PeopleLimit)
    );
    p.remove(&ana, person_id(2), at(4)).unwrap();
    p.invite(&ana, one_more).unwrap();
}

#[test]
fn an_old_pledge_never_comes_back() {
    let (ana, mia) = (user("ana"), user("mia"));
    let mut p = full();
    let stale = Err(ProjectRefusal::StaleRevision);
    p.put_pledge(&ana, pledge(5, 5)).unwrap();
    assert_eq!(p.put_pledge(&ana, pledge(5, 50)), stale);
    assert_eq!(p.put_pledge(&ana, pledge(4, 50)), stale);
    // a revision nobody could go above is none
    let ahead = Err(ProjectRefusal::BadStatement);
    assert_eq!(p.put_pledge(&ana, pledge(u64::MAX, 50)), ahead);
    let second = u64::try_from(at(0).as_second()).unwrap();
    assert_eq!(p.put_pledge(&ana, pledge(second + 86_401, 50)), ahead);

    let nothing = Err(ProjectRefusal::OfferNotFound);
    assert_eq!(p.answer_offer(&mia, Some(pledge(1, 9)), at(3)), nothing);
    p.offer(&ana, person_id(3)).unwrap();
    assert_eq!(
        p.answer_offer(&user("moe"), Some(pledge(1, 9)), at(3)),
        nothing
    );
    p.answer_offer(&mia, None, at(3)).unwrap();
    assert_eq!(p.owner().unwrap().id, person_id(1), "she declined");
    p.offer(&ana, person_id(3)).unwrap();
    assert_eq!(p.answer_offer(&mia, Some(pledge(5, 9)), at(4)), stale);
    p.answer_offer(&mia, Some(pledge(6, 9)), at(4)).unwrap();
    assert_eq!(p.owner().unwrap().id, person_id(3));
    assert_eq!(p.pledge().unwrap().monthly_limit, 9);
    assert_eq!(p.person_of(&ana).unwrap().role, ProjectRole::Manager);

    // Handed back, Ana's former limit does not hold again.
    p.offer(&mia, person_id(1)).unwrap();
    assert_eq!(p.answer_offer(&ana, Some(pledge(6, 5)), at(5)), stale);
    assert_eq!(p.owner().unwrap().id, person_id(3));
    p.answer_offer(&ana, Some(pledge(7, 5)), at(5)).unwrap();
    let owners = p.people.iter().filter(|x| x.role == ProjectRole::Owner);
    assert_eq!(owners.count(), 1);
}

#[test]
fn an_erased_account_leaves_no_name_and_takes_its_own_projects() {
    let mut p = full();
    p.offer(&user("ana"), person_id(3)).unwrap();
    assert_eq!(p.forget(&user("mia"), at(9)), ProjectFate::Keep);
    let mia = p.people.iter().find(|x| x.id == person_id(3)).unwrap();
    assert_eq!(
        (mia.user.as_ref(), mia.name.as_str()),
        (None, FORMER_MEMBER)
    );
    assert_eq!((mia.left_at, p.offered_to), (Some(at(9)), None));
    assert_eq!(p.forget(&user("ana"), at(9)), ProjectFate::Delete);
}

#[test]
fn a_member_adds_agents_and_only_they_and_who_manages_take_them_out() {
    let mut p = full();
    let (ana, mia, moe) = (user("ana"), user("mia"), user("moe"));
    let (agent, team) = (ProjectAgentKind::Agent, ProjectAgentKind::Team);
    let ids = |p: &Project| p.agents.iter().map(|a| a.id.clone()).collect::<Vec<_>>();
    p.add_agent(&mia, agent, "k-1", at(1)).unwrap();
    p.add_agent(&mia, agent, "k-1", at(2)).unwrap();
    p.add_agent(&ana, team, "t-1", at(3)).unwrap();
    assert_eq!(ids(&p), ["k-1", "t-1"], "a second call changes nothing");
    let kept = p.agent(agent, "k-1").unwrap();
    assert_eq!((kept.added_by, kept.added_at), (person_id(3), at(1)));
    assert_eq!(p.maker_of(kept), Some(&mia));
    assert!(p.agent(team, "k-1").is_none());

    let stranger = p.add_agent(&user("eve"), agent, "k-2", at(4));
    assert_eq!(stranger, Err(ProjectRefusal::NotFound));
    assert_eq!(p.remove_agent(&mia, "t-1"), Err(ProjectRefusal::Forbidden));
    let none = p.remove_agent(&mia, "k-9");
    assert_eq!(none, Err(ProjectRefusal::AgentNotFound));
    p.remove_agent(&mia, "k-1").unwrap();
    p.add_agent(&moe, agent, "k-3", at(5)).unwrap();
    p.remove_agent(&ana, "k-3").unwrap();
    assert_eq!(ids(&p), ["t-1"]);

    for n in 1..MAX_PROJECT_AGENTS {
        p.add_agent(&moe, agent, &format!("k-m{n}"), at(6)).unwrap();
    }
    let full = p.add_agent(&moe, team, "t-2", at(7));
    assert_eq!(full, Err(ProjectRefusal::AgentLimit));
    // they are Moe's: they go with Moe, and with an account that is erased
    let moe_id = p.person_of(&moe).unwrap().id;
    p.remove(&moe, moe_id, at(8)).unwrap();
    assert_eq!(ids(&p), ["t-1"]);
    p.add_agent(&mia, agent, "k-1", at(9)).unwrap();
    assert_eq!(p.forget(&mia, at(9)), ProjectFate::Keep);
    assert_eq!(ids(&p), ["t-1"]);
}

#[test]
fn nothing_personal_is_in_a_debug() {
    let shown = format!("{:?} {:?}", full(), pledge(1, 5));
    for secret in [
        "Class",
        "Our work",
        "mia",
        "for a friend",
        "abc",
        &digest(3),
    ] {
        assert!(!shown.contains(secret), "{secret}: {shown}");
    }
}
