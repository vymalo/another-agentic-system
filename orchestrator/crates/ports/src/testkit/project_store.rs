//! `ProjectStore` conformance cases (ADR 0139). Each takes a fresh, empty store;
//! [`project_store_conformance!`](crate::project_store_conformance) runs them all.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use orch_core::{
    KeptPledge, NewProject, Project, ProjectAgentKind, ProjectFate, ProjectId, ProjectInvitation,
    ProjectInvitationId, ProjectPersonId, ProjectRefusal, ProjectRole, ProjectStop, Timestamp,
    UserId,
};
use uuid::Uuid;

use crate::{KeyDigest, ProjectStore};

fn at(second: i64) -> Timestamp {
    Timestamp::from_second(1_800_000_000 + second).unwrap()
}

fn user(name: &str) -> UserId {
    UserId::new(name)
}

fn digest(n: u8) -> KeyDigest {
    KeyDigest::from_hex(&format!("{n:064x}")).unwrap()
}

fn pledge(revision: u64) -> KeptPledge {
    KeptPledge {
        statement: "hEOhASag".to_owned(),
        revision,
        monthly_limit: 20_000_000,
        person_limit: Some(2_000_000),
        currency: "EUR".to_owned(),
        signed_at: at(0),
    }
}

fn invitation(n: u8) -> ProjectInvitation {
    ProjectInvitation {
        id: ProjectInvitationId(Uuid::from_u128(u128::from(n))),
        label: "for a friend".to_owned(),
        role: ProjectRole::Member,
        digest: digest(n).as_str().to_owned(),
        created_at: at(1),
        expires_at: at(1000),
        accepted: false,
    }
}

/// The project `n` of `owner`, whose person there is `n * 100`.
fn project(n: u128, owner: &str, name: &str) -> Project {
    let mut project = Project::new(
        NewProject {
            id: ProjectId(Uuid::from_u128(n)),
            person: ProjectPersonId(Uuid::from_u128(n * 100)),
            owner: &user(owner),
            name,
            about: "Two\nlines",
            my_name: owner,
        },
        at(0),
    )
    .unwrap();
    project.put_pledge(&user(owner), pledge(1)).unwrap();
    project
}

async fn join<S: ProjectStore>(s: &S, id: ProjectId, owner: &str, name: &'static str, n: u8) {
    let owner = user(owner);
    s.change(
        id,
        Box::new(move |p| {
            p.invite(&owner, invitation(n))?;
            let person = ProjectPersonId(Uuid::from_u128(1000 + u128::from(n)));
            p.join(&user(name), digest(n).as_str(), person, name, at(2))?;
            Ok(ProjectFate::Keep)
        }),
    )
    .await
    .unwrap()
    .unwrap();
}

/// Every member of a project reads back as it was kept, after a create and after a change.
pub async fn a_project_reads_back_whole<S: ProjectStore>(s: S) {
    let made = project(1, "ana", "Class 4b");
    s.create(&made).await.unwrap();
    assert_eq!(s.find(made.id).await.unwrap().as_ref(), Some(&made));
    assert!(s.create(&made).await.is_err(), "the id is taken");

    let changed = s
        .change(
            made.id,
            Box::new(|p| {
                let ana = user("ana");
                p.update(
                    &ana,
                    Some("Class 5b"),
                    Some(""),
                    Some(true),
                    Some(false),
                    at(5),
                )?;
                p.invite(&ana, invitation(1))?;
                p.join(
                    &user("mia"),
                    digest(1).as_str(),
                    ProjectPersonId(Uuid::from_u128(2)),
                    "Mia",
                    at(6),
                )?;
                p.offer(&ana, ProjectPersonId(Uuid::from_u128(2)))?;
                p.invite(&ana, invitation(2))?;
                p.put_pledge(&ana, pledge(2))?;
                p.add_agent(&ana, ProjectAgentKind::Team, "t-1", at(7))?;
                p.add_agent(&user("mia"), ProjectAgentKind::Agent, "k-1", at(8))?;
                p.stand_still(ProjectStop::Limit, at(9));
                Ok(ProjectFate::Keep)
            }),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!((changed.people.len(), changed.invitations.len()), (2, 2));
    assert_eq!(changed.agents.len(), 2);
    let mut kept = s.find(made.id).await.unwrap().unwrap();
    // A store may answer the rows in an order of its own.
    kept.people.sort_by_key(|p| std::cmp::Reverse(p.id));
    kept.invitations.sort_by_key(|i| i.id);
    let mut expected = changed;
    expected.people.sort_by_key(|p| std::cmp::Reverse(p.id));
    expected.invitations.sort_by_key(|i| i.id);
    assert_eq!(kept, expected);

    let other = s.find(ProjectId(Uuid::from_u128(9))).await.unwrap();
    assert_eq!(other, None);
}

/// A change that is refused keeps nothing, whatever it did before it refused.
pub async fn a_refused_change_keeps_nothing<S: ProjectStore>(s: S) {
    let made = project(1, "ana", "Class 4b");
    s.create(&made).await.unwrap();
    let refused = s
        .change(
            made.id,
            Box::new(|p| {
                p.invite(&user("ana"), invitation(1))?;
                p.name = "gone".to_owned();
                Err(ProjectRefusal::Forbidden)
            }),
        )
        .await
        .unwrap();
    assert_eq!(refused, Err(ProjectRefusal::Forbidden));
    assert_eq!(s.find(made.id).await.unwrap(), Some(made));
    let none = s
        .change(
            ProjectId(Uuid::from_u128(9)),
            Box::new(|_| panic!("there is no project to change")),
        )
        .await
        .unwrap();
    assert_eq!(none, Err(ProjectRefusal::NotFound));
}

/// The projects of a person are the ones they are in now, by name; the ones they left are there on request.
pub async fn a_person_has_the_projects_they_are_in<S: ProjectStore>(s: S) {
    for (n, owner, name) in [(1, "ana", "Zoo"), (2, "ben", "Art"), (3, "ben", "Music")] {
        s.create(&project(n, owner, name)).await.unwrap();
    }
    let zoo = ProjectId(Uuid::from_u128(1));
    join(&s, ProjectId(Uuid::from_u128(2)), "ben", "ana", 2).await;
    join(&s, zoo, "ana", "mia", 1).await;
    let names = async |who: &str, former| -> Vec<String> {
        let projects = s.of_person(&user(who), former).await.unwrap();
        projects.into_iter().map(|p| p.name).collect()
    };
    assert_eq!(names("ana", false).await, ["Art", "Zoo"]);
    assert_eq!(names("ben", false).await, ["Art", "Music"]);
    assert_eq!(names("eve", true).await, [""; 0]);

    let left = s.change(
        zoo,
        Box::new(|p| {
            let mia = p.person_of(&user("mia"))?.id;
            p.remove(&user("mia"), mia, at(9))?;
            Ok(ProjectFate::Keep)
        }),
    );
    left.await.unwrap().unwrap();
    assert_eq!(names("mia", false).await, [""; 0]);
    assert_eq!(names("mia", true).await, ["Zoo"]);
    let whole = s.of_person(&user("ana"), false).await.unwrap();
    assert_eq!(whole[1].people.len(), 2, "each is whole");
    assert_eq!(whole[1].invitations.len(), 1);
}

/// A code's digest finds its project until the invitation is gone.
pub async fn a_digest_finds_its_project<S: ProjectStore>(s: S) {
    let made = project(1, "ana", "Class 4b");
    s.create(&made).await.unwrap();
    s.create(&project(2, "ben", "Other")).await.unwrap();
    s.change(
        made.id,
        Box::new(|p| {
            p.invite(&user("ana"), invitation(1))
                .map(|()| ProjectFate::Keep)
        }),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(s.of_invitation(&digest(1)).await.unwrap(), Some(made.id));
    assert_eq!(s.of_invitation(&digest(2)).await.unwrap(), None);
    s.change(
        made.id,
        Box::new(|p| {
            p.revoke(&user("ana"), invitation(1).id)?;
            Ok(ProjectFate::Keep)
        }),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(s.of_invitation(&digest(1)).await.unwrap(), None);
}

/// A deleted project leaves nothing, and its neighbour stays.
pub async fn a_deleted_project_is_gone<S: ProjectStore>(s: S) {
    let made = project(1, "ana", "Class 4b");
    s.create(&made).await.unwrap();
    s.create(&project(2, "ana", "Other")).await.unwrap();
    join(&s, made.id, "ana", "mia", 1).await;
    let gone = s
        .change(made.id, Box::new(|_| Ok(ProjectFate::Delete)))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(gone.id, made.id);
    assert_eq!(s.find(made.id).await.unwrap(), None);
    assert_eq!(s.of_invitation(&digest(1)).await.unwrap(), None);
    assert!(s.of_person(&user("mia"), true).await.unwrap().is_empty());
    assert_eq!(s.of_person(&user("ana"), true).await.unwrap().len(), 1);
}

/// Of many people who use one code at once, one joins.
pub async fn one_of_many_takes_an_invitation<S: ProjectStore>(s: S) {
    let made = project(1, "ana", "Class 4b");
    s.create(&made).await.unwrap();
    s.change(
        made.id,
        Box::new(|p| {
            p.invite(&user("ana"), invitation(1))
                .map(|()| ProjectFate::Keep)
        }),
    )
    .await
    .unwrap()
    .unwrap();
    let tries = (0..8_u32).map(|n| {
        s.change(
            made.id,
            Box::new(move |p| {
                let person = ProjectPersonId(Uuid::from_u128(5000 + u128::from(n)));
                let who = user(&format!("p{n}"));
                p.join(&who, digest(1).as_str(), person, "P", at(3))?;
                Ok(ProjectFate::Keep)
            }),
        )
    });
    let done = futures::future::join_all(tries).await;
    let joined = done.iter().filter(|r| r.as_ref().unwrap().is_ok()).count();
    assert_eq!(joined, 1);
    assert_eq!(s.find(made.id).await.unwrap().unwrap().present().len(), 2);
}

/// An erased account is in no row.
pub async fn an_erase_leaves_no_row_of_the_person<S: ProjectStore>(s: S) {
    let made = project(1, "ana", "Class 4b");
    s.create(&made).await.unwrap();
    join(&s, made.id, "ana", "mia", 1).await;
    let forgot = s
        .change(made.id, Box::new(|p| Ok(p.forget(&user("mia"), at(9)))))
        .await;
    forgot.unwrap().unwrap();
    assert!(s.of_person(&user("mia"), true).await.unwrap().is_empty());
    let kept = s.find(made.id).await.unwrap().unwrap();
    assert_eq!(kept.people.len(), 2, "their words keep a place");
}
