//! The rules of the `limits` section (issue #282): what one person may use, as data and one pure function.
//!
//! A [`LimitRule`] is `{resource, window, max, applies_to, on_exceed}`. A [`LimitTable`] holds the default rules,
//! the named profiles that bundle rules and the named groups of people; [`LimitTable::effective`] says which rule
//! holds for one person. **The most specific rule wins**: person over group over role over default. A person's
//! assigned profile counts at the person's level, because the assignment names the person.
//!
//! A rule is identified by its resource and window. A more specific rule replaces a less specific one of the same
//! resource **and** window; a rule for another window of the same resource stays. Two rules of one level for the
//! same resource and window (two roles of a person, two groups) leave the **lowest `max`**: when two answers are
//! possible, the stricter holds.
//!
//! **Admin is exempt** unless a rule names it. A person who holds `admin` is held to no default rule and to no role
//! rule, except a rule for a role that itself holds `admin`; a group rule and a person rule (including their
//! profile) name the person explicitly and apply.
//!
//! What a resource is, and how its use is read, is [`Meter`](crate::Meter)'s; this module holds no I/O.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use orch_core::UserId;

use crate::Role;

/// How long a run waits for a slot under `onExceed: queue` when the rule names no wait (ADR 0081, decision 4: "a
/// short queue").
pub const DEFAULT_QUEUE_WAIT: Duration = Duration::from_secs(5);

/// The most rules in a table, in a profile and the most people in a group: a bound on what a file may hold.
pub const MAX_RULES: usize = 200;
/// The most profiles a table holds.
pub const MAX_PROFILES: usize = 50;
/// The most groups a table holds.
pub const MAX_GROUPS: usize = 50;
/// The most people one group holds.
pub const MAX_GROUP_MEMBERS: usize = 1000;

/// What a rule limits. A closed set: a new resource is a new [`Meter`](crate::Meter) and a new variant here, and
/// every `match` on it fails to compile until it says what the new one does. The meters do not know one another.
///
/// The two sandbox sizes are not metered: their cap is checked against what the agent declares ([`orch_core::sandbox_fits`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LimitResource {
    /// The person's jobs that have not finished (queued, working or waiting for an ask). No window.
    RunsAtOnce,
    /// The messages the person sent in a sliding window.
    Messages,
    /// The tokens the person used in a calendar window, from the usage ledger (ADR 0065).
    Tokens,
    /// The threads the person owns, archived ones included. No window: a count that falls when a thread is erased.
    Threads,
    /// The bytes of the files the person keeps (their uploads, ADR 0128). No window: a stock that falls when a file,
    /// a thread or the account is erased.
    FileStorage,
    /// The CPU limit of one run's sandbox, in millicores (sys#1077). No window: a property of the agent, not a use of
    /// the person's, so it has no meter.
    SandboxCpu,
    /// The memory limit of one run's sandbox, in bytes (sys#1077). No window and no meter, as
    /// [`SandboxCpu`](Self::SandboxCpu).
    SandboxMemory,
    /// The seconds the commands of the person's sandboxes ran in a calendar window (the UTC day or month), from the
    /// usage ledger (sys#295).
    SandboxTime,
}

impl LimitResource {
    /// Every resource.
    pub const ALL: [LimitResource; 8] = [
        LimitResource::RunsAtOnce,
        LimitResource::Messages,
        LimitResource::Tokens,
        LimitResource::Threads,
        LimitResource::FileStorage,
        LimitResource::SandboxCpu,
        LimitResource::SandboxMemory,
        LimitResource::SandboxTime,
    ];

    /// The name the file and the wire use.
    pub const fn name(self) -> &'static str {
        match self {
            LimitResource::RunsAtOnce => "runsAtOnce",
            LimitResource::Messages => "messages",
            LimitResource::Tokens => "tokens",
            LimitResource::Threads => "threads",
            LimitResource::FileStorage => "fileStorage",
            LimitResource::SandboxCpu => "sandboxCpu",
            LimitResource::SandboxMemory => "sandboxMemory",
            LimitResource::SandboxTime => "sandboxTime",
        }
    }

    /// The windows this resource can be counted in. Empty: the resource has none and a rule must not name one.
    pub const fn windows(self) -> &'static [LimitWindow] {
        match self {
            LimitResource::RunsAtOnce
            | LimitResource::Threads
            | LimitResource::FileStorage
            | LimitResource::SandboxCpu
            | LimitResource::SandboxMemory => &[],
            LimitResource::Messages => &[LimitWindow::Minute, LimitWindow::Hour, LimitWindow::Day],
            LimitResource::Tokens => &[LimitWindow::Month],
            LimitResource::SandboxTime => &[LimitWindow::Day, LimitWindow::Month],
        }
    }

    /// What a rule of this resource may do when the person is over it.
    pub const fn exceed_modes(self) -> &'static [OnExceed] {
        match self {
            LimitResource::RunsAtOnce => &[OnExceed::Refuse, OnExceed::Queue],
            LimitResource::Messages | LimitResource::Tokens => &[OnExceed::Refuse, OnExceed::Pause],
            LimitResource::Threads
            | LimitResource::FileStorage
            | LimitResource::SandboxCpu
            | LimitResource::SandboxMemory
            | LimitResource::SandboxTime => &[OnExceed::Refuse],
        }
    }
}

/// The window a rule counts in. Minute, hour and day slide back from now; the month is the UTC calendar month.
/// For [`LimitResource::SandboxTime`] the day is the UTC calendar day: the usage ledger keeps days, not moments.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LimitWindow {
    /// The last 60 seconds.
    Minute,
    /// The last 3600 seconds.
    Hour,
    /// The last 86400 seconds.
    Day,
    /// The current UTC calendar month.
    Month,
}

impl LimitWindow {
    /// The name the file uses.
    pub const fn name(self) -> &'static str {
        match self {
            LimitWindow::Minute => "minute",
            LimitWindow::Hour => "hour",
            LimitWindow::Day => "day",
            LimitWindow::Month => "month",
        }
    }

    /// The length of a sliding window in seconds; `None` for the calendar month.
    pub const fn sliding_secs(self) -> Option<i64> {
        match self {
            LimitWindow::Minute => Some(60),
            LimitWindow::Hour => Some(3600),
            LimitWindow::Day => Some(86_400),
            LimitWindow::Month => None,
        }
    }
}

/// What happens to work that would go over a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum OnExceed {
    /// Nothing is written and no agent is asked: the person is told no, now.
    Refuse,
    /// The run waits for a slot, up to the rule's wait (the admission wait of ADR 0081), then is refused. Only
    /// where a meter can wait: [`LimitResource::RunsAtOnce`].
    Queue,
    /// Like refuse, as a hold until the window turns: the answer says when. For a resource with a window.
    Pause,
}

impl OnExceed {
    /// The name the file uses.
    pub const fn name(self) -> &'static str {
        match self {
            OnExceed::Refuse => "refuse",
            OnExceed::Queue => "queue",
            OnExceed::Pause => "pause",
        }
    }
}

/// Whom a rule is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Applies {
    /// Everybody (the default level).
    Default,
    /// Every person who carries this role.
    Role(Role),
    /// Every member of the named group.
    Group(String),
    /// One person, by their key.
    Person(UserId),
}

/// How specific a rule is: a later variant wins over an earlier one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// Everybody.
    Default,
    /// A role.
    Role,
    /// A group.
    Group,
    /// One person, or the profile assigned to them.
    Person,
}

impl Applies {
    /// The level of this target.
    pub const fn level(&self) -> Level {
        match self {
            Applies::Default => Level::Default,
            Applies::Role(_) => Level::Role,
            Applies::Group(_) => Level::Group,
            Applies::Person(_) => Level::Person,
        }
    }
}

/// One limit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LimitRule {
    /// What it limits.
    pub resource: LimitResource,
    /// The window it counts in; `None` exactly for a resource with no window.
    pub window: Option<LimitWindow>,
    /// The most the person may use in the window; at least 1.
    pub max: u64,
    /// Whom it is for. Inside a profile it is ignored: the person assigned the profile is the target.
    pub applies_to: Applies,
    /// What happens to the work that would go over it.
    pub on_exceed: OnExceed,
    /// How long `queue` waits. `None`: [`DEFAULT_QUEUE_WAIT`]. Only with `queue`.
    pub wait: Option<Duration>,
}

impl LimitRule {
    /// The wait of a `queue` rule.
    pub fn queue_wait(&self) -> Duration {
        self.wait.unwrap_or(DEFAULT_QUEUE_WAIT)
    }

    /// Why this rule is not one, or `Ok`: the window and the exceed mode must be ones its resource has, `max` is at
    /// least 1, and a wait goes only with `queue`, at least a second.
    ///
    /// # Errors
    /// A fixed sentence that names no person.
    pub fn check(&self) -> Result<(), &'static str> {
        if self.max == 0 {
            return Err("`max` is at least 1");
        }
        match (self.resource.windows(), self.window) {
            ([], None) => {}
            ([], Some(_)) => return Err("this resource has no window"),
            (_, None) => return Err("this resource needs a window"),
            (allowed, Some(window)) if !allowed.contains(&window) => {
                return Err("this resource cannot be counted in that window");
            }
            _ => {}
        }
        if !self.resource.exceed_modes().contains(&self.on_exceed) {
            return Err("this resource cannot do that when it is exceeded");
        }
        match (self.on_exceed, self.wait) {
            (OnExceed::Queue, Some(wait)) if wait.is_zero() => Err("`waitSecs` is at least 1"),
            (OnExceed::Queue, _) | (_, None) => Ok(()),
            (_, Some(_)) => Err("`waitSecs` goes only with `queue`"),
        }
    }
}

/// Why a [`LimitTable`] cannot be built. The sentence names no person.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct TableError(pub String);

/// Who a table is asked about.
#[derive(Debug, Clone, Copy)]
pub struct Subject<'a> {
    /// The person.
    pub person: &'a UserId,
    /// The roles that count for them.
    pub roles: &'a [Role],
    /// Which of those roles hold `admin`.
    pub admin_roles: &'a [Role],
    /// Whether any role of theirs holds `admin`.
    pub admin: bool,
    /// The profile assigned to them, if any.
    pub profile: Option<&'a str>,
}

/// Every rule of a deployment, with the profiles and the groups they name.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LimitTable {
    rules: Vec<LimitRule>,
    profiles: BTreeMap<String, Vec<LimitRule>>,
    groups: BTreeMap<String, BTreeSet<UserId>>,
}

impl LimitTable {
    /// Whether any rule, of the table or of a profile, caps a sandbox: its size or its time.
    pub fn has_sandbox_rules(&self) -> bool {
        self.rules
            .iter()
            .chain(self.profiles.values().flatten())
            .any(|r| {
                matches!(
                    r.resource,
                    LimitResource::SandboxCpu
                        | LimitResource::SandboxMemory
                        | LimitResource::SandboxTime
                )
            })
    }

    /// A table of `rules` (each with its own target), `profiles` and `groups`.
    ///
    /// # Errors
    /// [`TableError`] when a rule is not one ([`LimitRule::check`]), a group rule names a group that is not there,
    /// a rule is written twice for one target, resource and window, or a bound is passed.
    pub fn new(
        rules: Vec<LimitRule>,
        profiles: BTreeMap<String, Vec<LimitRule>>,
        groups: BTreeMap<String, BTreeSet<UserId>>,
    ) -> Result<LimitTable, TableError> {
        let err = |s: &str| Err(TableError(s.to_owned()));
        if rules.len() > MAX_RULES
            || profiles.len() > MAX_PROFILES
            || groups.len() > MAX_GROUPS
            || profiles.values().any(|p| p.len() > MAX_RULES)
            || groups.values().any(|g| g.len() > MAX_GROUP_MEMBERS)
        {
            return err("the table is larger than the bounds allow");
        }
        let mut seen: BTreeSet<(String, LimitResource, Option<LimitWindow>)> = BTreeSet::new();
        for rule in &rules {
            rule.check().map_err(|e| TableError(e.to_owned()))?;
            if let Applies::Group(group) = &rule.applies_to
                && !groups.contains_key(group)
            {
                return err("a rule names a group that is not defined");
            }
            if !seen.insert((format!("{:?}", rule.applies_to), rule.resource, rule.window)) {
                return err("a rule is written twice for one target, resource and window");
            }
        }
        for rules in profiles.values() {
            let mut seen = BTreeSet::new();
            for rule in rules {
                rule.check().map_err(|e| TableError(e.to_owned()))?;
                if !seen.insert((rule.resource, rule.window)) {
                    return err("a profile has two rules for one resource and window");
                }
            }
        }
        Ok(LimitTable {
            rules,
            profiles,
            groups,
        })
    }

    /// Whether no rule exists anywhere: a table that limits nobody.
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty() && self.profiles.values().all(Vec::is_empty)
    }

    /// Whether a profile of this name is defined.
    pub fn has_profile(&self, name: &str) -> bool {
        self.profiles.contains_key(name)
    }

    /// The names of the profiles, in order.
    pub fn profile_names(&self) -> impl Iterator<Item = &str> {
        self.profiles.keys().map(String::as_str)
    }

    /// The rules that hold for `subject`: for each resource and window the most specific rule that applies, the
    /// stricter of two at one level. Sorted by resource and window. A profile the table does not define is ignored.
    pub fn effective(&self, subject: &Subject<'_>) -> Vec<LimitRule> {
        let mut best = Best::new();
        for rule in &self.rules {
            match &rule.applies_to {
                Applies::Default if !subject.admin => consider(&mut best, Level::Default, rule),
                Applies::Default => {}
                Applies::Role(role) => {
                    let carried = subject.roles.contains(role);
                    let exempt = subject.admin && !subject.admin_roles.contains(role);
                    if carried && !exempt {
                        consider(&mut best, Level::Role, rule);
                    }
                }
                Applies::Group(name) => {
                    if self
                        .groups
                        .get(name)
                        .is_some_and(|members| members.contains(subject.person))
                    {
                        consider(&mut best, Level::Group, rule);
                    }
                }
                Applies::Person(person) => {
                    if person == subject.person {
                        consider(&mut best, Level::Person, rule);
                    }
                }
            }
        }
        if let Some(profile) = subject.profile.and_then(|name| self.profiles.get(name)) {
            for rule in profile {
                consider(&mut best, Level::Person, rule);
            }
        }
        best.into_values().map(|(_, rule)| rule.clone()).collect()
    }
}

type Best<'a> = BTreeMap<(LimitResource, Option<LimitWindow>), (Level, &'a LimitRule)>;
fn consider<'a>(best: &mut Best<'a>, level: Level, rule: &'a LimitRule) {
    let key = (rule.resource, rule.window);
    match best.get(&key) {
        Some((l, r)) if *l > level || (*l == level && r.max <= rule.max) => {}
        _ => {
            best.insert(key, (level, rule));
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn rule(
        resource: LimitResource,
        window: Option<LimitWindow>,
        max: u64,
        to: Applies,
    ) -> LimitRule {
        LimitRule {
            resource,
            window,
            max,
            applies_to: to,
            on_exceed: OnExceed::Refuse,
            wait: None,
        }
    }

    fn msg(window: LimitWindow, max: u64, to: Applies) -> LimitRule {
        rule(LimitResource::Messages, Some(window), max, to)
    }

    fn who(name: &str) -> UserId {
        UserId::new(name)
    }

    fn subject<'a>(
        person: &'a UserId,
        roles: &'a [Role],
        admin_roles: &'a [Role],
        profile: Option<&'a str>,
    ) -> Subject<'a> {
        Subject {
            person,
            roles,
            admin_roles,
            admin: !admin_roles.is_empty(),
            profile,
        }
    }

    fn maxes(rules: &[LimitRule]) -> Vec<u64> {
        rules.iter().map(|r| r.max).collect()
    }

    fn table() -> LimitTable {
        let groups = BTreeMap::from([("pilot".to_owned(), BTreeSet::from([who("g@x.io")]))]);
        let profiles = BTreeMap::from([(
            "team".to_owned(),
            vec![msg(LimitWindow::Minute, 60, Applies::Default)],
        )]);
        LimitTable::new(
            vec![
                msg(LimitWindow::Minute, 20, Applies::Default),
                msg(LimitWindow::Day, 500, Applies::Default),
                msg(LimitWindow::Minute, 30, Applies::Role(Role::new("user"))),
                msg(LimitWindow::Minute, 40, Applies::Group("pilot".to_owned())),
                msg(LimitWindow::Minute, 50, Applies::Person(who("p@x.io"))),
                msg(LimitWindow::Minute, 5, Applies::Role(Role::new("admin"))),
            ],
            profiles,
            groups,
        )
        .unwrap()
    }

    #[test]
    fn the_most_specific_rule_wins_person_over_group_over_role_over_default() {
        let t = table();
        let user = [Role::new("user")];
        let minute = |p: &str, profile| {
            let person = who(p);
            let eff = t.effective(&subject(&person, &user, &[], profile));
            eff.iter()
                .find(|r| r.window == Some(LimitWindow::Minute))
                .unwrap()
                .max
        };
        assert_eq!(minute("n@x.io", None), 30, "role over default");
        assert_eq!(minute("g@x.io", None), 40, "group over role");
        assert_eq!(minute("p@x.io", None), 50, "person over group and role");
        assert_eq!(
            minute("n@x.io", Some("team")),
            60,
            "an assigned profile is the person's level"
        );
        assert_eq!(minute("g@x.io", Some("team")), 60, "profile over group");
        assert_eq!(
            minute("n@x.io", Some("missing")),
            30,
            "a profile not defined is ignored"
        );
    }

    #[test]
    fn a_rule_is_replaced_per_resource_and_window_only() {
        let t = table();
        let person = who("p@x.io");
        let eff = t.effective(&subject(&person, &[Role::new("user")], &[], None));
        assert_eq!(
            maxes(&eff),
            vec![50, 500],
            "the day rule of the default stays"
        );
    }

    #[test]
    fn two_rules_of_one_level_leave_the_stricter() {
        let t = LimitTable::new(
            vec![
                msg(LimitWindow::Minute, 30, Applies::Role(Role::new("a"))),
                msg(LimitWindow::Minute, 10, Applies::Role(Role::new("b"))),
            ],
            BTreeMap::new(),
            BTreeMap::new(),
        )
        .unwrap();
        let person = who("n@x.io");
        let roles = [Role::new("a"), Role::new("b")];
        assert_eq!(
            maxes(&t.effective(&subject(&person, &roles, &[], None))),
            vec![10]
        );
    }

    #[test]
    fn admin_is_exempt_unless_a_rule_names_it() {
        let t = table();
        let person = who("n@x.io");
        let roles = [Role::new("user"), Role::new("admin")];
        let admin_roles = [Role::new("admin")];
        // no default rule, no rule of the role `user`; the rule that names the role `admin` holds
        let eff = t.effective(&subject(&person, &roles, &admin_roles, None));
        assert_eq!(maxes(&eff), vec![5]);
        // a group and a person name the person: they apply to an administrator
        let person = who("g@x.io");
        let eff = t.effective(&subject(&person, &roles, &admin_roles, None));
        assert_eq!(maxes(&eff), vec![40]);
        // an administrator with no rule that names them has none
        let only_default = LimitTable::new(
            vec![msg(LimitWindow::Minute, 1, Applies::Default)],
            BTreeMap::new(),
            BTreeMap::new(),
        )
        .unwrap();
        let person = who("n@x.io");
        assert!(
            only_default
                .effective(&subject(&person, &admin_roles, &admin_roles, None))
                .is_empty()
        );
    }

    #[test]
    fn a_rule_must_fit_its_resource() {
        let bad = [
            rule(
                LimitResource::RunsAtOnce,
                Some(LimitWindow::Minute),
                1,
                Applies::Default,
            ),
            rule(LimitResource::Messages, None, 1, Applies::Default),
            rule(
                LimitResource::Messages,
                Some(LimitWindow::Month),
                1,
                Applies::Default,
            ),
            rule(
                LimitResource::Tokens,
                Some(LimitWindow::Day),
                1,
                Applies::Default,
            ),
            msg(LimitWindow::Minute, 0, Applies::Default),
            LimitRule {
                on_exceed: OnExceed::Queue,
                ..msg(LimitWindow::Minute, 1, Applies::Default)
            },
            LimitRule {
                on_exceed: OnExceed::Pause,
                ..rule(LimitResource::RunsAtOnce, None, 1, Applies::Default)
            },
            LimitRule {
                wait: Some(Duration::from_secs(3)),
                ..rule(LimitResource::RunsAtOnce, None, 1, Applies::Default)
            },
            LimitRule {
                on_exceed: OnExceed::Queue,
                wait: Some(Duration::ZERO),
                ..rule(LimitResource::RunsAtOnce, None, 1, Applies::Default)
            },
        ];
        for rule in bad {
            assert!(rule.check().is_err(), "{rule:?}");
        }
        let queued = LimitRule {
            on_exceed: OnExceed::Queue,
            wait: Some(Duration::from_secs(3)),
            ..rule(LimitResource::RunsAtOnce, None, 2, Applies::Default)
        };
        assert!(queued.check().is_ok());
        assert_eq!(queued.queue_wait(), Duration::from_secs(3));
    }

    #[test]
    fn the_stock_resources_have_no_window_and_only_refuse() {
        for resource in [LimitResource::Threads, LimitResource::FileStorage] {
            assert!(resource.windows().is_empty(), "{resource:?}");
            assert_eq!(resource.exceed_modes(), [OnExceed::Refuse]);
            assert!(LimitResource::ALL.contains(&resource));
            assert!(rule(resource, None, 1, Applies::Default).check().is_ok());
            for bad in [
                LimitRule {
                    window: Some(LimitWindow::Day),
                    ..rule(resource, None, 1, Applies::Default)
                },
                LimitRule {
                    on_exceed: OnExceed::Pause,
                    ..rule(resource, None, 1, Applies::Default)
                },
                LimitRule {
                    on_exceed: OnExceed::Queue,
                    ..rule(resource, None, 1, Applies::Default)
                },
            ] {
                assert!(bad.check().is_err(), "{bad:?}");
            }
        }
        assert_eq!(LimitResource::Threads.name(), "threads");
        assert_eq!(LimitResource::FileStorage.name(), "fileStorage");
    }

    #[test]
    fn a_table_refuses_an_unknown_group_and_a_rule_written_twice() {
        let unknown = LimitTable::new(
            vec![msg(
                LimitWindow::Minute,
                1,
                Applies::Group("nobody".to_owned()),
            )],
            BTreeMap::new(),
            BTreeMap::new(),
        );
        assert!(unknown.is_err());
        let twice = LimitTable::new(
            vec![
                msg(LimitWindow::Minute, 1, Applies::Default),
                msg(LimitWindow::Minute, 2, Applies::Default),
            ],
            BTreeMap::new(),
            BTreeMap::new(),
        );
        assert!(twice.is_err());
        assert!(LimitTable::default().is_empty());
        assert!(table().has_profile("team"));
    }
}
