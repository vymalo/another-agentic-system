//! `ProjectPayer` conformance cases: a statement is taken or refused by its class, and a bill is one owner's, one
//! currency's and one month's.

use orch_core::{Classify, ErrorClass, ProjectId, UsageMonth, UserId};
use uuid::Uuid;

use crate::{PersonSpend, ProjectPayer, ProjectPayerError, SpendQuery};

/// A payer under test, with what a case writes behind it.
pub trait ProjectPayerFixture: Send + Sync + 'static {
    /// The payer under test.
    type Payer: ProjectPayer;

    /// The payer.
    fn payer(&self) -> &Self::Payer;

    /// What each person used, for the bill `query` asks for.
    fn set_spends(&self, query: SpendQuery<'_>, spends: Vec<PersonSpend>);

    /// What stands behind the payer answers with `error` until `None`.
    fn fail_with(&self, error: Option<ProjectPayerError>);

    /// The statements that arrived and were taken, in order.
    fn kept(&self) -> Vec<(ProjectId, UserId, String)>;
}

const STATEMENT: &str = "hEOhASagWCF-statement";

fn project(n: u128) -> ProjectId {
    ProjectId(Uuid::from_u128(n))
}

fn month(n: i8) -> UsageMonth {
    UsageMonth::new(2027, n).unwrap()
}

fn spend(person: &str, millionths: u64) -> PersonSpend {
    PersonSpend {
        person: UserId::new(person),
        millionths,
    }
}

/// A statement arrives whole, for its project and its owner.
pub async fn a_statement_arrives_whole<F: ProjectPayerFixture>(f: F) {
    let owner = UserId::new("ana-sub");
    f.payer().keep(project(1), &owner, STATEMENT).await.unwrap();
    assert_eq!(f.kept(), [(project(1), owner, STATEMENT.to_owned())]);
}

/// A refusal, a newer statement and an outage are told apart, and nothing is kept.
pub async fn each_failure_has_its_class<F: ProjectPayerFixture>(f: F) {
    let owner = UserId::new("ana-sub");
    for (error, class) in [
        (ProjectPayerError::Refused, ErrorClass::Invalid),
        (ProjectPayerError::Stale, ErrorClass::Rejected),
        (ProjectPayerError::Unavailable, ErrorClass::Transient),
    ] {
        f.fail_with(Some(error));
        let got = f
            .payer()
            .keep(project(1), &owner, STATEMENT)
            .await
            .unwrap_err();
        assert_eq!((got, got.class()), (error, class));
        let shown = format!("{got} {got:?}");
        assert!(
            !shown.contains("ana") && !shown.contains(STATEMENT),
            "{shown}"
        );
    }
    assert!(f.kept().is_empty());
}

/// A bill nobody used anything of is empty, and is no failure.
pub async fn nothing_used_is_an_empty_list<F: ProjectPayerFixture>(f: F) {
    let owner = UserId::new("ana-sub");
    let query = SpendQuery {
        project: project(1),
        owner: &owner,
        currency: "EUR",
        month: month(1),
    };
    assert_eq!(f.payer().usage(query).await.unwrap(), []);
}

/// Another project, owner, currency or month is another bill. An owner's id may hold any character.
pub async fn a_bill_is_one_owners_one_currencys_and_one_months<F: ProjectPayerFixture>(f: F) {
    let owner = UserId::new("ana sub&month=2027-02+x%2F@example.test");
    let other = UserId::new("ben-sub");
    let query = SpendQuery {
        project: project(1),
        owner: &owner,
        currency: "EUR",
        month: month(1),
    };
    let spends = vec![
        spend("ana sub&month=2027-02+x%2F@example.test", 1),
        spend("ben-sub", 9_007_199_254_740_993),
    ];
    f.set_spends(query, spends.clone());
    assert_eq!(f.payer().usage(query).await.unwrap(), spends);
    for another in [
        SpendQuery {
            project: project(2),
            ..query
        },
        SpendQuery {
            owner: &other,
            ..query
        },
        SpendQuery {
            currency: "USD",
            ..query
        },
        SpendQuery {
            month: month(2),
            ..query
        },
    ] {
        assert_eq!(f.payer().usage(another).await.unwrap(), []);
    }
}

/// An outage is no empty bill.
pub async fn an_outage_is_no_empty_bill<F: ProjectPayerFixture>(f: F) {
    let owner = UserId::new("ana-sub");
    f.fail_with(Some(ProjectPayerError::Unavailable));
    let query = SpendQuery {
        project: project(1),
        owner: &owner,
        currency: "EUR",
        month: month(1),
    };
    assert_eq!(
        f.payer().usage(query).await.unwrap_err(),
        ProjectPayerError::Unavailable
    );
}
