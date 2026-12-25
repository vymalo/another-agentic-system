use super::*;

fn user(email: &str) -> UserId {
    UserId::new(email)
}

fn principal(email: &str, roles: &[&str]) -> Principal {
    Principal {
        edge_client: None,
        key_scopes: None,
        key_id: None,
        subject: None,
        user: user(email),
        email: Some(email.to_owned()),
        name: None,
        roles: roles.iter().map(|r| Role::new(*r)).collect(),
        expires_at: None,
        client_id: None,
    }
}

fn thread_of(owner: &UserId) -> Resource<'_> {
    Resource::Thread { owner }
}

#[test]
fn permission_names_round_trip_and_nothing_else_parses() {
    for p in Permission::ALL {
        assert_eq!(Permission::parse(p.as_str()), Some(p));
        assert_eq!(p.to_string(), p.as_str());
    }
    for bad in ["", "thread", "Thread.Read", "thread.read ", "thread.*", "*"] {
        assert_eq!(Permission::parse(bad), None, "{bad:?}");
    }
}

#[test]
fn scoped_permissions_are_the_ones_over_threads() {
    let scoped: Vec<_> = Permission::ALL
        .into_iter()
        .filter(|p| p.is_scoped())
        .collect();
    assert_eq!(
        scoped,
        [
            Permission::ThreadRead,
            Permission::ThreadWrite,
            Permission::ArtifactRead
        ]
    );
    let agents: Vec<_> = Permission::ALL
        .into_iter()
        .filter(|p| p.is_over_agents())
        .collect();
    assert_eq!(agents, [Permission::AgentRead, Permission::AgentInvoke]);
}

#[test]
fn agent_patterns() {
    assert_eq!(AgentScope::from_patterns(["*"]), AgentScope::All);
    assert_eq!(AgentScope::from_patterns(["coder", "*"]), AgentScope::All);
    let only = AgentScope::from_patterns([" coder ", "researcher", ""]);
    assert!(only.admits(&AgentId::new("coder")));
    assert!(only.admits(&AgentId::new("researcher")));
    assert!(!only.admits(&AgentId::new("chat")));
    // No glob: a pattern that is not `*` names one agent.
    let prefix = AgentScope::from_patterns(["cod*"]);
    assert!(!prefix.admits(&AgentId::new("coder")));
    let none = AgentScope::from_patterns(Vec::<String>::new());
    assert!(!none.admits(&AgentId::new("coder")));
    assert_eq!(only.patterns(), ["coder", "researcher"]);
    assert_eq!(AgentScope::All.patterns(), ["*"]);
    assert_eq!(
        only.clone()
            .union(AgentScope::from_patterns(["chat"]))
            .patterns(),
        ["chat", "coder", "researcher"]
    );
    assert_eq!(only.union(AgentScope::All), AgentScope::All);
}

// The matrix: who, what they ask, over whose thread. Alice and Bob are users, Root is an
// administrator. Every row is one decision of the default policy: nobody reaches another
// person's thread (ADR 0039), and the administrator is no exception.
#[test]
fn the_default_policy_over_threads() {
    let policy = Policy::default();
    let (alice, bob) = (user("alice@x.io"), user("bob@x.io"));
    let a = principal("alice@x.io", &["user"]);
    let root = principal("root@x.io", &["admin"]);
    // (who, permission, owner of the thread, allowed)
    let rows: [(&Principal, Permission, &UserId, bool); 12] = [
        (&a, Permission::ThreadRead, &alice, true),
        (&a, Permission::ThreadRead, &bob, false),
        (&a, Permission::ThreadWrite, &alice, true),
        (&a, Permission::ThreadWrite, &bob, false),
        (&a, Permission::ArtifactRead, &alice, true),
        (&a, Permission::ArtifactRead, &bob, false),
        // The administrator reads and acts on their own, as a user does, and on no one's else.
        (&root, Permission::ThreadRead, &alice, false),
        (&root, Permission::ThreadRead, &user("root@x.io"), true),
        (&root, Permission::ThreadWrite, &alice, false),
        (&root, Permission::ThreadWrite, &user("root@x.io"), true),
        (&root, Permission::ArtifactRead, &bob, false),
        (&root, Permission::ArtifactRead, &user("root@x.io"), true),
    ];
    for (who, permission, owner, expected) in rows {
        assert_eq!(
            policy.allows(who, permission, &thread_of(owner)),
            expected,
            "{} {permission} on a thread of {owner}",
            who.user
        );
    }
}

#[test]
fn only_the_administrator_holds_admin() {
    let policy = Policy::default();
    assert!(!policy.allows(
        &principal("a@x.io", &["user"]),
        Permission::Admin,
        &Resource::Anything
    ));
    assert!(policy.allows(
        &principal("r@x.io", &["admin"]),
        Permission::Admin,
        &Resource::Anything
    ));
    // Roles are compared exactly.
    for spelled in ["Admin", "ADMIN", "admin ", "administrator", "realm:admin"] {
        let p = principal("r@x.io", &[spelled]);
        // Unknown roles grant nothing, so the person is a plain user (the default role).
        assert!(
            !policy.allows(&p, Permission::Admin, &Resource::Anything),
            "{spelled}"
        );
    }
}

#[test]
fn a_permission_asked_of_a_resource_it_is_not_about_is_denied() {
    let policy = Policy::default();
    let root = principal("root@x.io", &["admin"]);
    let owner = user("root@x.io");
    let coder = AgentId::new("coder");
    for permission in Permission::ALL {
        for resource in [
            Resource::Thread { owner: &owner },
            Resource::SharedThread {
                effective: Visibility::Internal,
            },
            Resource::Agent {
                id: &coder,
                audience: &AgentAudience::Static,
            },
            Resource::Anything,
        ] {
            let expected = matches!(
                (permission, &resource),
                (
                    Permission::ThreadRead
                        | Permission::ThreadWrite
                        | Permission::ThreadShare
                        | Permission::ThreadDelete
                        | Permission::ArtifactRead,
                    Resource::Thread { .. }
                ) | (
                    Permission::ThreadRead | Permission::ArtifactRead,
                    Resource::SharedThread { .. }
                ) | (
                    Permission::AgentRead | Permission::AgentInvoke,
                    Resource::Agent { .. } | Resource::Anything
                ) | (
                    Permission::Admin | Permission::ThreadWrite,
                    Resource::Anything
                )
            );
            assert_eq!(
                policy.allows(&root, permission, &resource),
                expected,
                "{permission} on {resource:?}"
            );
        }
    }
}

/// ADR 0040: reading through a link is a second check. Who (a user, an administrator, a role
/// that reads and nothing else, a role that grants nothing) over a thread somebody else
/// shared, at each effective visibility, for each permission that could be asked.
#[test]
fn the_shared_thread_matrix() {
    let reader_only = Policy::new(
        BTreeMap::from([
            (Role::new("user"), RoleGrant::user()),
            (Role::new("admin"), RoleGrant::admin()),
            (
                Role::new("reader"),
                RoleGrant {
                    permissions: BTreeSet::from([Permission::ThreadRead]),
                    ..RoleGrant::none()
                },
            ),
            (Role::new("nobody"), RoleGrant::none()),
        ]),
        None,
    )
    .unwrap();
    let alice = principal("alice@x.io", &["user"]);
    let root = principal("root@x.io", &["admin"]);
    let reader = principal("rita@x.io", &["reader"]);
    let nobody = principal("nick@x.io", &["nobody"]);
    let stranger = principal("sam@x.io", &["wizard"]);
    use Visibility::{Internal, Private, Public};
    // (who, effective, thread.read, artifact.read)
    let rows: [(&Principal, Visibility, bool, bool); 15] = [
        (&alice, Private, false, false),
        (&alice, Internal, true, true),
        (&alice, Public, true, true),
        // an administrator has no more reach than anybody else
        (&root, Private, false, false),
        (&root, Internal, true, true),
        (&root, Public, true, true),
        // a role that reads, and cannot read files
        (&reader, Private, false, false),
        (&reader, Internal, true, false),
        (&reader, Public, true, false),
        // a role that grants nothing, or that nothing names (and there is no default role)
        (&nobody, Internal, false, false),
        (&nobody, Public, false, false),
        (&stranger, Internal, false, false),
        (&stranger, Public, false, false),
        (&stranger, Private, false, false),
        (&nobody, Private, false, false),
    ];
    for (who, effective, read, files) in rows {
        let resource = Resource::SharedThread { effective };
        assert_eq!(
            reader_only.allows(who, Permission::ThreadRead, &resource),
            read,
            "{} thread.read on a {effective} thread",
            who.user
        );
        assert_eq!(
            reader_only.allows(who, Permission::ArtifactRead, &resource),
            files,
            "{} artifact.read on a {effective} thread",
            who.user
        );
        // neither the link nor any role grants more than reading: no writing, no sharing, no
        // admin over a thread that is somebody else's
        for permission in [
            Permission::ThreadWrite,
            Permission::ThreadShare,
            Permission::ThreadDelete,
            Permission::Admin,
            Permission::AgentInvoke,
        ] {
            assert!(
                !reader_only.allows(who, permission, &resource),
                "{} {permission} on a {effective} thread",
                who.user
            );
        }
    }
}

/// ADR 0040: `thread.share` is the owner's, over their own thread, and takes no scope.
#[test]
fn sharing_is_the_owners_and_has_no_scope() {
    let policy = Policy::default();
    let (alice, bob) = (user("alice@x.io"), user("bob@x.io"));
    let a = principal("alice@x.io", &["user"]);
    let root = principal("root@x.io", &["admin"]);
    assert!(policy.allows(&a, Permission::ThreadShare, &thread_of(&alice)));
    assert_eq!(
        policy.check(&a, Permission::ThreadShare, &thread_of(&bob)),
        Err(Denied::OutOfScope(Permission::ThreadShare))
    );
    // the administrator shares their own, and nobody else's
    assert!(policy.allows(
        &root,
        Permission::ThreadShare,
        &thread_of(&user("root@x.io"))
    ));
    assert!(!policy.allows(&root, Permission::ThreadShare, &thread_of(&alice)));
    assert_eq!(policy.access(&a).scope(Permission::ThreadShare), None);
    assert!(!Permission::ThreadShare.is_scoped());
    assert_eq!(
        Permission::parse("thread.share"),
        Some(Permission::ThreadShare)
    );
    // a role that lacks the permission shares nothing, its own threads included
    let no_share = Policy::new(
        BTreeMap::from([(
            Role::new("user"),
            RoleGrant {
                permissions: RoleGrant::user()
                    .permissions
                    .into_iter()
                    .filter(|p| *p != Permission::ThreadShare)
                    .collect(),
                ..RoleGrant::user()
            },
        )]),
        Some(Role::new("user")),
    )
    .unwrap();
    assert_eq!(
        no_share.check(&a, Permission::ThreadShare, &thread_of(&alice)),
        Err(Denied::Permission(Permission::ThreadShare))
    );
}

/// ADR 0043: `thread.delete` is the owner's, over their own thread, takes no scope, and is
/// held by the built-in `user` and `admin` roles without `thread.write`.
#[test]
fn deleting_is_the_owners_has_no_scope_and_needs_no_write_permission() {
    let policy = Policy::default();
    let (alice, bob) = (user("alice@x.io"), user("bob@x.io"));
    let a = principal("alice@x.io", &["user"]);
    let root = principal("root@x.io", &["admin"]);
    assert!(policy.allows(&a, Permission::ThreadDelete, &thread_of(&alice)));
    assert_eq!(
        policy.check(&a, Permission::ThreadDelete, &thread_of(&bob)),
        Err(Denied::OutOfScope(Permission::ThreadDelete))
    );
    // the administrator erases their own, and nobody else's
    assert!(policy.allows(
        &root,
        Permission::ThreadDelete,
        &thread_of(&user("root@x.io"))
    ));
    assert!(!policy.allows(&root, Permission::ThreadDelete, &thread_of(&alice)));
    assert_eq!(policy.access(&a).scope(Permission::ThreadDelete), None);
    assert!(!Permission::ThreadDelete.is_scoped());
    assert_eq!(
        Permission::parse("thread.delete"),
        Some(Permission::ThreadDelete)
    );
    // a role that only reads may still erase its own data
    let reader = Policy::new(
        BTreeMap::from([(
            Role::new("reader"),
            RoleGrant {
                permissions: BTreeSet::from([Permission::ThreadRead, Permission::ThreadDelete]),
                ..RoleGrant::none()
            },
        )]),
        Some(Role::new("reader")),
    )
    .unwrap();
    let r = principal("alice@x.io", &["reader"]);
    assert!(reader.allows(&r, Permission::ThreadDelete, &thread_of(&alice)));
    assert!(!reader.allows(&r, Permission::ThreadWrite, &thread_of(&alice)));
    // a role that lists its permissions without it erases nothing, its own threads included
    let no_delete = Policy::new(
        BTreeMap::from([(
            Role::new("user"),
            RoleGrant {
                permissions: RoleGrant::user()
                    .permissions
                    .into_iter()
                    .filter(|p| *p != Permission::ThreadDelete)
                    .collect(),
                ..RoleGrant::user()
            },
        )]),
        Some(Role::new("user")),
    )
    .unwrap();
    assert_eq!(
        no_delete.check(&a, Permission::ThreadDelete, &thread_of(&alice)),
        Err(Denied::Permission(Permission::ThreadDelete))
    );
}

/// ADR 0046: `tools.user.add` is granted to no role by default. The built-in `user` and `admin`
/// do not hold it, and `admin` does not imply it; a role that lists it holds it, over nothing in
/// particular (a server of the person's own), with no scope; a role that lists its permissions
/// without it adds nothing.
#[test]
fn adding_a_server_of_ones_own_is_granted_to_no_role_by_default() {
    let policy = Policy::default();
    let a = principal("alice@x.io", &["user"]);
    let root = principal("root@x.io", &["admin"]);
    for who in [&a, &root] {
        assert!(
            !policy.access(who).has(Permission::ToolsUserAdd),
            "a built-in role holds tools.user.add"
        );
        assert_eq!(
            policy.check(who, Permission::ToolsUserAdd, &Resource::Anything),
            Err(Denied::Permission(Permission::ToolsUserAdd))
        );
    }
    for grant in [RoleGrant::user(), RoleGrant::admin()] {
        assert!(!grant.permissions.contains(&Permission::ToolsUserAdd));
    }
    // admin is a user with `admin`, and `admin` alone gives nothing else
    let admin_only = Policy::new(
        BTreeMap::from([(
            Role::new("ops"),
            RoleGrant {
                permissions: BTreeSet::from([Permission::Admin]),
                ..RoleGrant::none()
            },
        )]),
        Some(Role::new("ops")),
    )
    .unwrap();
    let ops = principal("ops@x.io", &["ops"]);
    assert!(admin_only.allows(&ops, Permission::Admin, &Resource::Anything));
    assert!(!admin_only.allows(&ops, Permission::ToolsUserAdd, &Resource::Anything));

    // a role that lists it
    let maker = Policy::new(
        BTreeMap::from([
            (Role::new("user"), RoleGrant::user()),
            (
                Role::new("maker"),
                RoleGrant {
                    permissions: BTreeSet::from([Permission::ToolsUserAdd]),
                    ..RoleGrant::none()
                },
            ),
        ]),
        Some(Role::new("user")),
    )
    .unwrap();
    let m = principal("alice@x.io", &["maker"]);
    assert!(maker.allows(&m, Permission::ToolsUserAdd, &Resource::Anything));
    // it is not about a thread or an agent: asked of those it is no
    let (alice, coder) = (user("alice@x.io"), AgentId::new("coder"));
    assert!(!maker.allows(&m, Permission::ToolsUserAdd, &thread_of(&alice)));
    assert!(!maker.allows(
        &m,
        Permission::ToolsUserAdd,
        &Resource::Agent {
            id: &coder,
            audience: &AgentAudience::Static
        }
    ));
    // and it gives nothing else
    assert!(!maker.allows(&m, Permission::ThreadRead, &thread_of(&alice)));
    // a person with both roles has it, and everything the user has
    let both = principal("alice@x.io", &["user", "maker"]);
    assert!(maker.allows(&both, Permission::ToolsUserAdd, &Resource::Anything));
    assert!(maker.allows(&both, Permission::ThreadRead, &thread_of(&alice)));

    assert_eq!(maker.access(&m).scope(Permission::ToolsUserAdd), None);
    assert!(!Permission::ToolsUserAdd.is_scoped());
    assert!(!Permission::ToolsUserAdd.is_over_agents());
    assert_eq!(
        Permission::parse("tools.user.add"),
        Some(Permission::ToolsUserAdd)
    );
    assert_eq!(Permission::ToolsUserAdd.to_string(), "tools.user.add");
    assert!(Permission::ALL.contains(&Permission::ToolsUserAdd));
}

/// ADR 0070: `prompts.share` is granted to no role by default, `admin` does not imply it, and a
/// role that lists it holds it, with no scope and no agents.
#[test]
fn prompts_share_is_held_by_no_built_in_role() {
    let policy = Policy::default();
    let a = principal("alice@x.io", &["user"]);
    let root = principal("root@x.io", &["admin"]);
    for who in [&a, &root] {
        assert!(!policy.access(who).has(Permission::PromptsShare));
        assert_eq!(
            policy.check(who, Permission::PromptsShare, &Resource::Anything),
            Err(Denied::Permission(Permission::PromptsShare))
        );
    }
    for grant in [RoleGrant::user(), RoleGrant::admin()] {
        assert!(!grant.permissions.contains(&Permission::PromptsShare));
    }
    let sharer = Policy::new(
        BTreeMap::from([
            (Role::new("user"), RoleGrant::user()),
            (
                Role::new("sharer"),
                RoleGrant {
                    permissions: BTreeSet::from([Permission::PromptsShare]),
                    ..RoleGrant::none()
                },
            ),
        ]),
        Some(Role::new("user")),
    )
    .unwrap();
    let s = principal("sharer@x.io", &["sharer"]);
    assert!(sharer.allows(&s, Permission::PromptsShare, &Resource::Anything));
    assert!(!sharer.allows(&a, Permission::PromptsShare, &Resource::Anything));
    assert_eq!(sharer.access(&s).scope(Permission::PromptsShare), None);
    assert_eq!(
        Permission::parse("prompts.share"),
        Some(Permission::PromptsShare)
    );
    assert_eq!(Permission::PromptsShare.to_string(), "prompts.share");
    assert!(Permission::ALL.contains(&Permission::PromptsShare));
    assert!(!Permission::PromptsShare.is_scoped());
    assert!(!Permission::PromptsShare.is_over_agents());
}

/// ADR 0064: `account.link` is granted to no built-in role, `admin` does not imply it, and a role that
/// lists it holds it, with no scope and no agents.
#[test]
fn account_link_is_held_by_no_built_in_role() {
    let policy = Policy::default();
    let a = principal("alice@x.io", &["user"]);
    let root = principal("root@x.io", &["admin"]);
    for who in [&a, &root] {
        assert!(!policy.access(who).has(Permission::AccountLink));
        assert_eq!(
            policy.check(who, Permission::AccountLink, &Resource::Anything),
            Err(Denied::Permission(Permission::AccountLink))
        );
    }
    for grant in [RoleGrant::user(), RoleGrant::admin()] {
        assert!(!grant.permissions.contains(&Permission::AccountLink));
    }
    let linker = Policy::new(
        BTreeMap::from([
            (Role::new("user"), RoleGrant::user()),
            (
                Role::new("linker"),
                RoleGrant {
                    permissions: BTreeSet::from([Permission::AccountLink]),
                    ..RoleGrant::none()
                },
            ),
        ]),
        Some(Role::new("user")),
    )
    .unwrap();
    let l = principal("linker@x.io", &["linker"]);
    assert!(linker.allows(&l, Permission::AccountLink, &Resource::Anything));
    assert!(!linker.allows(&a, Permission::AccountLink, &Resource::Anything));
    assert!(
        !linker.allows(
            &l,
            Permission::AccountLink,
            &thread_of(&UserId::new("linker@x.io"))
        ),
        "a link is not about a thread"
    );
    assert_eq!(linker.access(&l).scope(Permission::AccountLink), None);
    assert_eq!(
        Permission::parse("account.link"),
        Some(Permission::AccountLink)
    );
    assert_eq!(Permission::AccountLink.to_string(), "account.link");
    assert!(Permission::ALL.contains(&Permission::AccountLink));
    assert!(!Permission::AccountLink.is_scoped());
    assert!(!Permission::AccountLink.is_over_agents());
}

/// Issue #295: `person.block` is in no built-in role, and gives nothing of what `admin` gives.
#[test]
fn person_block_is_a_permission_of_its_own() {
    let policy = Policy::new(
        BTreeMap::from([(
            Role::new("moderator"),
            RoleGrant {
                max_network_tier: None,
                permissions: BTreeSet::from([Permission::PersonBlock]),
                agents: AgentScope::All,
                max_tier: None,
                models: None,
            },
        )]),
        None,
    )
    .unwrap();
    let who = Principal {
        roles: [Role::new("moderator")].into(),
        ..Principal::of(UserId::new("m@example.test"))
    };
    let access = policy.access(&who);
    assert!(
        access
            .check(Permission::PersonBlock, &Resource::Anything)
            .is_ok()
    );
    for other in Permission::ALL {
        assert_eq!(
            access.has(other),
            other == Permission::PersonBlock,
            "{other}"
        );
    }
    assert!(!access.meets_audience(&AgentAudience::AdminsOnly));
    for grant in built_in_roles().values() {
        assert!(!grant.permissions.contains(&Permission::PersonBlock));
    }
    assert_eq!(
        Permission::parse("person.block"),
        Some(Permission::PersonBlock)
    );
}

/// ADR 0098: `account.delete` is granted to no built-in role, `admin` does not imply it, and a role that
/// lists it holds it, with no scope and no agents.
#[test]
fn account_delete_is_held_by_no_built_in_role() {
    let policy = Policy::default();
    let a = principal("alice@x.io", &["user"]);
    let root = principal("root@x.io", &["admin"]);
    for who in [&a, &root] {
        assert!(!policy.access(who).has(Permission::AccountDelete));
        assert_eq!(
            policy.check(who, Permission::AccountDelete, &Resource::Anything),
            Err(Denied::Permission(Permission::AccountDelete))
        );
    }
    for grant in [RoleGrant::user(), RoleGrant::admin()] {
        assert!(!grant.permissions.contains(&Permission::AccountDelete));
    }
    let eraser = Policy::new(
        BTreeMap::from([
            (Role::new("user"), RoleGrant::user()),
            (
                Role::new("eraser"),
                RoleGrant {
                    permissions: BTreeSet::from([Permission::AccountDelete]),
                    ..RoleGrant::none()
                },
            ),
        ]),
        Some(Role::new("user")),
    )
    .unwrap();
    let e = principal("eraser@x.io", &["eraser"]);
    assert!(eraser.allows(&e, Permission::AccountDelete, &Resource::Anything));
    assert!(!eraser.allows(&a, Permission::AccountDelete, &Resource::Anything));
    assert_eq!(eraser.access(&e).scope(Permission::AccountDelete), None);
    assert_eq!(
        Permission::parse("account.delete"),
        Some(Permission::AccountDelete)
    );
    assert_eq!(Permission::AccountDelete.to_string(), "account.delete");
    assert!(Permission::ALL.contains(&Permission::AccountDelete));
    assert!(!Permission::AccountDelete.is_scoped());
    assert!(!Permission::AccountDelete.is_over_agents());
}

#[test]
fn an_unknown_role_grants_nothing_and_falls_back_to_the_default_role() {
    let policy = Policy::default();
    let alice = user("alice@x.io");
    let stranger = principal("alice@x.io", &["wizard"]);
    // Nothing the unknown role says counts; the person is what the default role makes them.
    let access = policy.access(&stranger);
    assert_eq!(
        access.roles().map(Role::as_str).collect::<Vec<_>>(),
        ["user"]
    );
    assert!(access.allows(Permission::ThreadRead, &thread_of(&alice)));
    assert!(!access.has(Permission::Admin));

    // Without a default role the same person has nothing at all.
    let strict = Policy::new(
        BTreeMap::from([(Role::new("user"), RoleGrant::user())]),
        None,
    )
    .unwrap();
    let access = strict.access(&stranger);
    assert!(access.is_empty());
    assert_eq!(access.roles().count(), 0);
    for permission in Permission::ALL {
        assert!(!access.has(permission));
        assert_eq!(access.scope(permission), None);
        assert_eq!(
            access.check(permission, &Resource::Anything),
            Err(Denied::Permission(permission))
        );
    }
    // A known role is not replaced by the default.
    assert!(
        !strict
            .access(&principal("a@x.io", &["user", "wizard"]))
            .is_empty()
    );
}

#[test]
fn a_bare_user_is_a_person_with_no_roles() {
    let policy = Policy::default();
    let alice = user("alice@x.io");
    assert!(policy.allows(&alice, Permission::ThreadWrite, &thread_of(&alice)));
    assert!(!policy.allows(
        &alice,
        Permission::ThreadRead,
        &thread_of(&user("bob@x.io"))
    ));
    assert!(!policy.allows(&alice, Permission::Admin, &Resource::Anything));
    assert!(!Policy::deny_all().allows(&alice, Permission::ThreadRead, &thread_of(&alice)));
}

#[test]
fn the_owner_is_compared_as_the_user_key() {
    // The key is the e-mail, trimmed and lower-cased by `UserId::new`.
    let policy = Policy::default();
    let me = principal("  Alice@X.io ", &["user"]);
    assert!(policy.allows(
        &me,
        Permission::ThreadWrite,
        &thread_of(&user("alice@x.io"))
    ));
    assert!(!policy.allows(
        &me,
        Permission::ThreadWrite,
        &thread_of(&user("alice@x.io.evil"))
    ));
}

#[test]
fn roles_are_unioned_and_each_is_judged_alone() {
    let policy = Policy::new(
        BTreeMap::from([
            (
                Role::new("reader"),
                RoleGrant {
                    max_network_tier: None,
                    permissions: BTreeSet::from([Permission::ThreadRead, Permission::AgentRead]),
                    agents: AgentScope::All,
                    max_tier: None,
                    models: None,
                },
            ),
            (
                Role::new("coder-user"),
                RoleGrant {
                    max_network_tier: None,
                    permissions: BTreeSet::from([Permission::ThreadWrite, Permission::AgentInvoke]),
                    agents: AgentScope::from_patterns(["coder"]),
                    max_tier: None,
                    models: None,
                },
            ),
        ]),
        None,
    )
    .unwrap();
    let alice = user("alice@x.io");
    let bob = user("bob@x.io");
    let both = principal("alice@x.io", &["reader", "coder-user"]);
    let access = policy.access(&both);
    // Read from the first role, write from the second, both over the person's own threads.
    assert!(access.allows(Permission::ThreadRead, &thread_of(&alice)));
    assert!(!access.allows(Permission::ThreadRead, &thread_of(&bob)));
    assert!(access.allows(Permission::ThreadWrite, &thread_of(&alice)));
    assert!(!access.allows(Permission::ThreadWrite, &thread_of(&bob)));
    // Invoking is limited by the role that holds it; reading agents by the one that does.
    let coder = AgentId::new("coder");
    let chat = AgentId::new("chat");
    assert!(access.allows(
        Permission::AgentInvoke,
        &Resource::Agent {
            id: &coder,
            audience: &AgentAudience::Static
        }
    ));
    assert!(!access.allows(
        Permission::AgentInvoke,
        &Resource::Agent {
            id: &chat,
            audience: &AgentAudience::Static
        }
    ));
    assert!(access.allows(
        Permission::AgentRead,
        &Resource::Agent {
            id: &chat,
            audience: &AgentAudience::Static
        }
    ));
    // A role's agents do not leak into a permission it does not hold.
    assert_eq!(access.agents(Permission::AgentInvoke).patterns(), ["coder"]);
    assert_eq!(access.agents(Permission::AgentRead).patterns(), ["*"]);
    assert_eq!(
        access.agents(Permission::Admin),
        AgentScope::Only(BTreeSet::new())
    );
    assert_eq!(
        access.permissions(),
        [
            (Permission::AgentRead, None),
            (Permission::AgentInvoke, None),
            (Permission::ThreadRead, Some(Scope::Own)),
            (Permission::ThreadWrite, Some(Scope::Own)),
        ]
    );
    // Only the reader alone cannot write at all.
    let reader = principal("alice@x.io", &["reader"]);
    assert!(!policy.allows(&reader, Permission::ThreadWrite, &thread_of(&alice)));
}

#[test]
fn every_scoped_permission_is_over_the_persons_own_threads_in_every_role() {
    let policy = Policy::default();
    let both = principal("root@x.io", &["user", "admin"]);
    let access = policy.access(&both);
    for permission in [
        Permission::ThreadRead,
        Permission::ThreadWrite,
        Permission::ArtifactRead,
    ] {
        assert_eq!(access.scope(permission), Some(Scope::Own), "{permission}");
    }
    for permission in [
        Permission::AgentRead,
        Permission::AgentInvoke,
        Permission::Admin,
    ] {
        assert_eq!(access.scope(permission), None, "{permission}");
    }
    // A permission no role holds has no scope to speak of.
    let reader = Policy::new(
        BTreeMap::from([(
            Role::new("r"),
            RoleGrant {
                permissions: BTreeSet::from([Permission::ThreadRead]),
                ..RoleGrant::none()
            },
        )]),
        Some(Role::new("r")),
    )
    .unwrap();
    let access = reader.access(&both);
    assert_eq!(access.scope(Permission::ThreadRead), Some(Scope::Own));
    assert_eq!(access.scope(Permission::ThreadWrite), None);
    assert_eq!(access.roles().map(Role::as_str).collect::<Vec<_>>(), ["r"]);
}

#[test]
fn a_role_that_names_no_agent_grants_no_agent_permission() {
    let mut grant = RoleGrant::user();
    grant.agents = AgentScope::from_patterns(Vec::<String>::new());
    let policy = Policy::new(
        BTreeMap::from([(Role::new("user"), grant)]),
        Some(Role::new("user")),
    )
    .unwrap();
    let alice = user("alice@x.io");
    let coder = AgentId::new("coder");
    assert!(!policy.allows(
        &alice,
        Permission::AgentInvoke,
        &Resource::Agent {
            id: &coder,
            audience: &AgentAudience::Static
        }
    ));
    assert!(!policy.allows(&alice, Permission::AgentInvoke, &Resource::Anything));
    // The thread permissions are not about agents.
    assert!(policy.allows(&alice, Permission::ThreadRead, &thread_of(&alice)));
}

#[test]
fn check_tells_a_missing_permission_from_an_out_of_scope_resource() {
    let policy = Policy::default();
    let (alice, bob) = (user("alice@x.io"), user("bob@x.io"));
    let a = principal("alice@x.io", &["user"]);
    assert_eq!(
        policy.check(&a, Permission::ThreadRead, &thread_of(&alice)),
        Ok(())
    );
    assert_eq!(
        policy.check(&a, Permission::ThreadRead, &thread_of(&bob)),
        Err(Denied::OutOfScope(Permission::ThreadRead))
    );
    assert_eq!(
        policy.check(&a, Permission::Admin, &Resource::Anything),
        Err(Denied::Permission(Permission::Admin))
    );
    let coder = AgentId::new("coder");
    let only_chat = Policy::new(
        BTreeMap::from([(
            Role::new("chatter"),
            RoleGrant {
                agents: AgentScope::from_patterns(["chat"]),
                ..RoleGrant::user()
            },
        )]),
        Some(Role::new("chatter")),
    )
    .unwrap();
    assert_eq!(
        only_chat.check(
            &a,
            Permission::AgentInvoke,
            &Resource::Agent {
                id: &coder,
                audience: &AgentAudience::Static
            }
        ),
        Err(Denied::OutOfScope(Permission::AgentInvoke))
    );
}

#[test]
fn a_default_role_must_be_defined() {
    assert_eq!(
        Policy::new(BTreeMap::new(), Some(Role::new("user"))).unwrap_err(),
        PolicyError::UnknownDefaultRole("user".to_owned())
    );
    assert!(Policy::new(BTreeMap::new(), None).is_ok());
    let policy = Policy::default();
    assert_eq!(policy.default_role().map(Role::as_str), Some("user"));
    assert_eq!(
        policy.role_names().map(Role::as_str).collect::<Vec<_>>(),
        ["admin", "user"]
    );
}

#[test]
fn a_role_with_no_permissions_is_an_empty_access() {
    let policy = Policy::new(
        BTreeMap::from([(Role::new("nobody"), RoleGrant::none())]),
        Some(Role::new("nobody")),
    )
    .unwrap();
    let access = policy.access(&user("a@x.io"));
    assert!(access.is_empty());
    assert!(access.permissions().is_empty());
}

#[test]
fn the_built_in_roles_are_the_adr_s() {
    let user = RoleGrant::user();
    assert!(!user.permissions.contains(&Permission::Admin));
    // The administrator is a user who also holds `admin`, and nothing more: no reach, no
    // permission over anyone's threads that a user lacks (ADR 0039).
    let admin = RoleGrant::admin();
    let mut expected = user.permissions.clone();
    expected.insert(Permission::Admin);
    assert_eq!(admin.permissions, expected);
    assert!(admin.permissions.contains(&Permission::Admin));
    assert_eq!(admin.agents, AgentScope::All);
}

// ---- an agent's audience (ADR 0045, decision 1) ----

fn values<const N: usize>(values: [&str; N]) -> AgentAudience {
    AgentAudience::from_values(values)
}

/// May `who`, under `policy`, use `permission` on the agent `id` whose audience is `audience`?
fn may(
    policy: &Policy,
    who: &Principal,
    permission: Permission,
    id: &str,
    audience: &AgentAudience,
) -> bool {
    let id = AgentId::new(id);
    policy.allows(who, permission, &Resource::Agent { id: &id, audience })
}

#[test]
fn a_static_agent_has_no_audience_and_the_roles_alone_decide() {
    let policy = Policy::default();
    let id = AgentId::new("coder");
    for who in [
        principal("a@x.io", &["user"]),
        principal("a@x.io", &[]),
        principal("a@x.io", &["something-unknown"]),
        principal("a@x.io", &["admin"]),
    ] {
        for permission in [Permission::AgentRead, Permission::AgentInvoke] {
            assert!(
                policy.allows(
                    &who,
                    permission,
                    &Resource::Agent {
                        id: &id,
                        audience: &AgentAudience::Static
                    }
                ),
                "{who:?} {permission}"
            );
        }
    }
    // and the roles still say no where they say no
    let only_chat = Policy::new(
        BTreeMap::from([(
            Role::new("chatter"),
            RoleGrant {
                agents: AgentScope::from_patterns(["chat"]),
                ..RoleGrant::user()
            },
        )]),
        None,
    )
    .unwrap();
    let chatter = principal("a@x.io", &["chatter"]);
    assert!(!may(
        &only_chat,
        &chatter,
        Permission::AgentInvoke,
        "coder",
        &AgentAudience::Static
    ));
}

#[test]
fn a_registry_agent_with_none_is_for_administrators_only() {
    let policy = Policy::default();
    let none = AgentAudience::AdminsOnly;
    for permission in [Permission::AgentRead, Permission::AgentInvoke] {
        assert!(
            !may(
                &policy,
                &principal("a@x.io", &["user"]),
                permission,
                "new",
                &none
            ),
            "a user"
        );
        assert!(
            !may(&policy, &principal("a@x.io", &[]), permission, "new", &none),
            "a person with no roles, who is a user by default"
        );
        assert!(
            !may(
                &policy,
                &principal("a@x.io", &["agent.use:new"]),
                permission,
                "new",
                &none
            ),
            "a use permission is a value of an audience, and there is none"
        );
        assert!(
            may(
                &policy,
                &principal("a@x.io", &["admin"]),
                permission,
                "new",
                &none
            ),
            "an administrator"
        );
    }
}

#[test]
fn star_admits_everyone_the_roles_let_in() {
    let policy = Policy::default();
    for who in [
        principal("a@x.io", &["user"]),
        principal("a@x.io", &[]),
        principal("a@x.io", &["admin"]),
    ] {
        assert!(may(
            &policy,
            &who,
            Permission::AgentInvoke,
            "chat",
            &AgentAudience::Everyone
        ));
        assert!(may(
            &policy,
            &who,
            Permission::AgentRead,
            "chat",
            &AgentAudience::Everyone
        ));
    }
}

#[test]
fn values_are_met_by_one_of_the_roles_claim_known_to_the_policy_or_not() {
    let policy = Policy::default();
    let some = values(["agent.use:coder-me", "agent.use:coder-vymalo"]);
    let who = |roles: &[&str]| principal("a@x.io", roles);
    // the claim holds one of the values: `agent.use:coder-me` is a role of the identity
    // provider that `auth.roles` knows nothing of
    assert!(may(
        &policy,
        &who(&["user", "agent.use:coder-me"]),
        Permission::AgentInvoke,
        "coder-me",
        &some
    ));
    assert!(may(
        &policy,
        &who(&["agent.use:coder-vymalo"]),
        Permission::AgentInvoke,
        "coder-me",
        &some
    ));
    // none of them
    assert!(!may(
        &policy,
        &who(&["user"]),
        Permission::AgentInvoke,
        "coder-me",
        &some
    ));
    assert!(!may(
        &policy,
        &who(&[]),
        Permission::AgentInvoke,
        "coder-me",
        &some
    ));
    assert!(!may(
        &policy,
        &who(&["user", "agent.use:chat"]),
        Permission::AgentInvoke,
        "coder-me",
        &some
    ));
    // byte for byte: no case folding, no trimming, no prefix
    assert!(!may(
        &policy,
        &who(&["user", "Agent.Use:Coder-Me"]),
        Permission::AgentInvoke,
        "coder-me",
        &some
    ));
    assert!(!may(
        &policy,
        &who(&["user", "agent.use:coder-me "]),
        Permission::AgentInvoke,
        "coder-me",
        &some
    ));
    assert!(!may(
        &policy,
        &who(&["user", "agent.use:coder"]),
        Permission::AgentInvoke,
        "coder-me",
        &some
    ));
    // an administrator needs no value
    assert!(may(
        &policy,
        &who(&["admin"]),
        Permission::AgentInvoke,
        "coder-me",
        &some
    ));
}

#[test]
fn a_person_who_has_no_role_grant_is_refused_whatever_the_audience() {
    // `agent.use:x` is in the claim and in the audience, and no role of the policy is known
    // and there is no default role: (a) fails, and (b) cannot make up for it
    let policy = Policy::new(
        BTreeMap::from([(Role::new("user"), RoleGrant::user())]),
        None,
    )
    .unwrap();
    let stranger = principal("a@x.io", &["agent.use:x"]);
    let audiences = [
        AgentAudience::Everyone,
        AgentAudience::AdminsOnly,
        values(["agent.use:x"]),
        AgentAudience::Static,
    ];
    for audience in &audiences {
        for permission in [Permission::AgentRead, Permission::AgentInvoke] {
            assert!(
                !may(&policy, &stranger, permission, "x", audience),
                "{audience:?}"
            );
            let id = AgentId::new("x");
            assert_eq!(
                policy
                    .access(&stranger)
                    .check(permission, &Resource::Agent { id: &id, audience }),
                Err(Denied::Permission(permission)),
                "{audience:?}"
            );
        }
    }
    // a role that grants the permission over other agents only: out of scope, audience or not
    let only_chat = Policy::new(
        BTreeMap::from([
            (
                Role::new("chatter"),
                RoleGrant {
                    agents: AgentScope::from_patterns(["chat"]),
                    ..RoleGrant::user()
                },
            ),
            (Role::new("admin"), RoleGrant::admin()),
        ]),
        None,
    )
    .unwrap();
    let chatter = principal("a@x.io", &["chatter", "agent.use:x"]);
    assert!(!may(
        &only_chat,
        &chatter,
        Permission::AgentInvoke,
        "x",
        &values(["agent.use:x"])
    ));
    let id = AgentId::new("x");
    assert_eq!(
        only_chat.access(&chatter).check(
            Permission::AgentInvoke,
            &Resource::Agent {
                id: &id,
                audience: &values(["agent.use:x"])
            }
        ),
        Err(Denied::OutOfScope(Permission::AgentInvoke))
    );
}

#[test]
fn an_administrator_passes_the_audience_and_still_needs_a_role_over_the_agent() {
    // `ops` holds `admin` and `agent.invoke` over `chat` only
    let policy = Policy::new(
        BTreeMap::from([(
            Role::new("ops"),
            RoleGrant {
                agents: AgentScope::from_patterns(["chat"]),
                ..RoleGrant::admin()
            },
        )]),
        None,
    )
    .unwrap();
    let ops = principal("a@x.io", &["ops"]);
    // (b) by `admin`, (a) over `chat`
    assert!(may(
        &policy,
        &ops,
        Permission::AgentInvoke,
        "chat",
        &AgentAudience::AdminsOnly
    ));
    assert!(may(
        &policy,
        &ops,
        Permission::AgentInvoke,
        "chat",
        &values(["agent.use:chat"])
    ));
    // (b) by `admin`, but (a) is not over `coder`
    assert!(!may(
        &policy,
        &ops,
        Permission::AgentInvoke,
        "coder",
        &AgentAudience::AdminsOnly
    ));
    assert!(!may(
        &policy,
        &ops,
        Permission::AgentRead,
        "coder",
        &AgentAudience::Everyone
    ));
    // `admin` held by one role and the grant over the agent by another is still an administrator
    let split = Policy::new(
        BTreeMap::from([
            (
                Role::new("watch"),
                RoleGrant {
                    max_network_tier: None,
                    permissions: BTreeSet::from([Permission::Admin]),
                    max_tier: None,
                    agents: AgentScope::Only(BTreeSet::new()),
                    models: None,
                },
            ),
            (
                Role::new("chatter"),
                RoleGrant {
                    agents: AgentScope::from_patterns(["chat"]),
                    ..RoleGrant::user()
                },
            ),
        ]),
        None,
    )
    .unwrap();
    let both = principal("a@x.io", &["watch", "chatter"]);
    assert!(may(
        &split,
        &both,
        Permission::AgentInvoke,
        "chat",
        &AgentAudience::AdminsOnly
    ));
    let chatter_only = principal("a@x.io", &["chatter"]);
    assert!(!may(
        &split,
        &chatter_only,
        Permission::AgentInvoke,
        "chat",
        &AgentAudience::AdminsOnly
    ));
}

#[test]
fn check_tells_the_audience_from_the_roles_and_check_scope_leaves_it_out() {
    let policy = Policy::default();
    let id = AgentId::new("new");
    let alice = principal("a@x.io", &["user"]);
    let access = policy.access(&alice);
    let none = AgentAudience::AdminsOnly;
    assert_eq!(
        access.check(
            Permission::AgentInvoke,
            &Resource::Agent {
                id: &id,
                audience: &none
            }
        ),
        Err(Denied::Audience(Permission::AgentInvoke))
    );
    assert_eq!(
        access.check(
            Permission::AgentRead,
            &Resource::Agent {
                id: &id,
                audience: &none
            }
        ),
        Err(Denied::Audience(Permission::AgentRead))
    );
    // the roles' half alone: yes, which is why it must never be the last word
    assert_eq!(access.check_scope(Permission::AgentInvoke, &id), Ok(()));
    assert!(access.meets_audience(&AgentAudience::Everyone));
    assert!(!access.meets_audience(&none));
    let root = principal("r@x.io", &["admin"]);
    assert_eq!(
        policy.access(&root).check(
            Permission::AgentInvoke,
            &Resource::Agent {
                id: &id,
                audience: &none
            }
        ),
        Ok(())
    );
}

#[test]
fn an_audience_is_about_agents_and_no_other_permission_or_resource() {
    let policy = Policy::default();
    let alice = principal("a@x.io", &["user"]);
    let owner = user("a@x.io");
    let none = AgentAudience::AdminsOnly;
    let id = AgentId::new("new");
    // a thread is the person's whatever the audience of the agent it talks to
    assert!(policy.allows(&alice, Permission::ThreadRead, &thread_of(&owner)));
    // and a permission over threads asked of an agent is still no
    assert!(!policy.allows(
        &alice,
        Permission::ThreadRead,
        &Resource::Agent {
            id: &id,
            audience: &AgentAudience::Everyone
        }
    ));
    assert!(!policy.allows(
        &alice,
        Permission::ThreadWrite,
        &Resource::Agent {
            id: &id,
            audience: &none
        }
    ));
    // the permission itself, for the listing, is not an agent's
    assert!(policy.allows(&alice, Permission::AgentInvoke, &Resource::Anything));
}

#[test]
fn somebody_could_invoke_an_agent_when_a_role_may_and_its_audience_can_let_somebody_in() {
    let user_only = Policy::new(
        BTreeMap::from([(Role::new("user"), RoleGrant::user())]),
        Some(Role::new("user")),
    )
    .unwrap();
    let with_admin = Policy::default();
    let coder = AgentId::new("coder");
    let everyone = AgentAudience::Everyone;
    let some = values(["agent.use:coder"]);
    let none = AgentAudience::AdminsOnly;
    for audience in [&AgentAudience::Static, &everyone, &some] {
        assert!(
            user_only.any_role_may_invoke(&coder, audience),
            "{audience:?}"
        );
        assert!(
            with_admin.any_role_may_invoke(&coder, audience),
            "{audience:?}"
        );
    }
    // none: only a deployment with an administrator can have anybody in
    assert!(!user_only.any_role_may_invoke(&coder, &none));
    assert!(with_admin.any_role_may_invoke(&coder, &none));
    // and the roles' side still decides first
    let only_chat = Policy::new(
        BTreeMap::from([
            (
                Role::new("chatter"),
                RoleGrant {
                    agents: AgentScope::from_patterns(["chat"]),
                    ..RoleGrant::user()
                },
            ),
            (
                Role::new("admin"),
                RoleGrant {
                    max_network_tier: None,
                    permissions: BTreeSet::from([Permission::Admin]),
                    max_tier: None,
                    agents: AgentScope::Only(BTreeSet::new()),
                    models: None,
                },
            ),
        ]),
        None,
    )
    .unwrap();
    assert!(!only_chat.any_role_may_invoke(&coder, &none));
    assert!(!only_chat.any_role_may_invoke(&coder, &everyone));
    assert!(only_chat.any_role_may_invoke(&AgentId::new("chat"), &none));
}

mod audience_properties {
    use proptest::prelude::*;

    use super::*;

    const NAMES: [&str; 5] = ["a", "b", "c", "admin", "user"];

    /// An audience made of the same few names the claims are, so that a match is likely.
    fn audience() -> impl Strategy<Value = AgentAudience> {
        prop_oneof![
            Just(AgentAudience::Static),
            Just(AgentAudience::Everyone),
            Just(AgentAudience::AdminsOnly),
            prop::collection::vec(
                prop::sample::select(vec!["a", "b", "c", "admin", "user", "*", "z"]),
                0..5
            )
            .prop_map(AgentAudience::from_values),
        ]
    }

    fn claims() -> impl Strategy<Value = Vec<&'static str>> {
        prop::collection::vec(prop::sample::select(NAMES.to_vec()), 0..5)
    }

    /// The rule of ADR 0045 decision 1.4, written out once more, independently.
    fn model(granted: bool, is_admin: bool, claims: &[&str], audience: &AgentAudience) -> bool {
        let met = match audience {
            AgentAudience::Static | AgentAudience::Everyone => true,
            AgentAudience::AdminsOnly => is_admin,
            AgentAudience::Roles(wanted) => is_admin || claims.iter().any(|c| wanted.contains(c)),
            // Never generated here; the rules of the owner and the members have their own tests.
            AgentAudience::Owner(_) | AgentAudience::Shared { .. } => false,
        };
        granted && met
    }

    /// A policy where `a` grants both agent permissions over `x`, `b` over `y`, `admin` holds
    /// `admin` and everything over every agent; the rest of the names are unknown.
    fn policy() -> Policy {
        Policy::new(
            BTreeMap::from([
                (
                    Role::new("a"),
                    RoleGrant {
                        agents: AgentScope::from_patterns(["x"]),
                        ..RoleGrant::user()
                    },
                ),
                (
                    Role::new("b"),
                    RoleGrant {
                        agents: AgentScope::from_patterns(["y"]),
                        ..RoleGrant::user()
                    },
                ),
                (Role::new("admin"), RoleGrant::admin()),
            ]),
            None,
        )
        .unwrap()
    }

    proptest! {
        #[test]
        fn the_rule_is_both_halves(claims in claims(), audience in audience(), on_y in any::<bool>()) {
            let policy = policy();
            let who = principal("p@x.io", &claims);
            let agent = if on_y { "y" } else { "x" };
            let granted = claims.contains(&"admin")
                || claims.contains(&if on_y { "b" } else { "a" });
            let is_admin = claims.contains(&"admin");
            for permission in [Permission::AgentRead, Permission::AgentInvoke] {
                prop_assert_eq!(
                    may(&policy, &who, permission, agent, &audience),
                    model(granted, is_admin, &claims, &audience),
                    "{:?} {} {:?}", claims, agent, audience
                );
            }
        }

        #[test]
        fn an_audience_never_grants_what_the_roles_do_not(claims in claims(), audience in audience()) {
            let policy = policy();
            let who = principal("p@x.io", &claims);
            let id = AgentId::new("x");
            let access = policy.access(&who);
            let by_scope = access.check_scope(Permission::AgentInvoke, &id);
            let full = access.check(Permission::AgentInvoke, &Resource::Agent { id: &id, audience: &audience });
            // the audience can refuse what the roles allow, and never allow what they refuse
            if by_scope.is_err() {
                prop_assert!(full.is_err());
                prop_assert!(!matches!(full, Err(Denied::Audience(_))), "the roles refuse first");
            }
            if full.is_ok() {
                prop_assert!(by_scope.is_ok());
            }
        }

        #[test]
        fn more_roles_in_the_claim_never_lose_access(
            claims in claims(), more in claims(), audience in audience()
        ) {
            // only the audience's half is monotone: a role can also take the policy's
            // default away, so ask the audience alone
            let few = principal("p@x.io", &claims);
            let mut all = claims.clone();
            all.extend(more);
            let many = principal("p@x.io", &all);
            let policy = policy();
            if policy.access(&few).meets_audience(&audience) {
                prop_assert!(policy.access(&many).meets_audience(&audience));
            }
        }

        #[test]
        fn everyone_and_static_admit_all_and_the_administrator_is_admitted_by_all(
            claims in claims(), audience in audience()
        ) {
            let policy = policy();
            let access = policy.access(&principal("p@x.io", &claims));
            if matches!(audience, AgentAudience::Everyone | AgentAudience::Static) {
                prop_assert!(access.meets_audience(&audience));
            }
            if claims.contains(&"admin") {
                prop_assert!(access.meets_audience(&audience));
            }
        }
    }
}

// ---- a person's own cloud agent: its audience is its owner (ADR 0131, amendment 12) ----

/// The id of a cloud agent whose owner is `email`, and its audience.
fn kombi_of(email: &str) -> (AgentId, AgentAudience) {
    let owner = AgentOwner::of(&user(email));
    let id = CloudAgentId::new(owner.as_str(), "abc123").unwrap();
    (AgentId::new(id.as_str()), AgentAudience::Owner(owner))
}

/// A policy whose `user` role invokes `chat` only, and whose `admin` role holds everything.
fn narrow_policy() -> Policy {
    Policy::new(
        BTreeMap::from([
            (
                Role::new("user"),
                RoleGrant {
                    agents: AgentScope::from_patterns(["chat"]),
                    ..RoleGrant::user()
                },
            ),
            (Role::new("admin"), RoleGrant::admin()),
        ]),
        None,
    )
    .unwrap()
}

#[test]
fn the_owner_meets_an_owner_audience_and_nobody_else_does() {
    let (_, audience) = kombi_of("ann@x.io");
    let policy = narrow_policy();
    assert!(
        policy
            .access(&principal("ann@x.io", &["user"]))
            .meets_audience(&audience)
    );
    assert!(
        !policy
            .access(&principal("bob@x.io", &["user"]))
            .meets_audience(&audience)
    );
    // An administrator who is not the owner is not let in.
    assert!(
        !policy
            .access(&principal("root@x.io", &["admin"]))
            .meets_audience(&audience)
    );
    // An administrator who is the owner is.
    assert!(
        policy
            .access(&principal("ann@x.io", &["admin"]))
            .meets_audience(&audience)
    );
}

#[test]
fn the_owner_invokes_their_agent_whatever_the_agents_of_their_role_say() {
    let (id, audience) = kombi_of("ann@x.io");
    let policy = narrow_policy();
    let ann = principal("ann@x.io", &["user"]);
    for permission in [Permission::AgentInvoke, Permission::AgentRead] {
        assert!(may(&policy, &ann, permission, id.as_str(), &audience));
    }
    // The scope still binds every other agent.
    assert!(!may(
        &policy,
        &ann,
        Permission::AgentInvoke,
        "coder",
        &AgentAudience::Everyone
    ));
    // Another person, and an administrator, are refused for the audience, not the scope.
    for other in [
        principal("bob@x.io", &["user"]),
        principal("root@x.io", &["admin"]),
    ] {
        assert!(!may(
            &policy,
            &other,
            Permission::AgentInvoke,
            id.as_str(),
            &audience
        ));
        assert_eq!(
            policy.access(&other).check(
                Permission::AgentInvoke,
                &Resource::Agent {
                    id: &id,
                    audience: &audience
                }
            ),
            Err(Denied::Audience(Permission::AgentInvoke))
        );
    }
}

/// A shared cloud agent (ADR 0131, amendment 13): its owner and its members use it, whatever the agents of
/// their role say. Nobody else does, an administrator included.
#[test]
fn a_shared_audience_admits_the_owner_and_the_members_and_nobody_else() {
    let (id, audience) = kombi_of("ann@x.io");
    let AgentAudience::Owner(owner) = audience else {
        panic!("not an owner's");
    };
    let audience = AgentAudience::Shared {
        owner,
        members: BTreeSet::from([user("bob@x.io")]),
    };
    let policy = narrow_policy();
    for permission in [Permission::AgentInvoke, Permission::AgentRead] {
        for (who, role, may_use) in [
            ("ann@x.io", "user", true),
            ("bob@x.io", "user", true),
            ("eve@x.io", "user", false),
            ("root@x.io", "admin", false),
        ] {
            let who = principal(who, &[role]);
            assert_eq!(
                may(&policy, &who, permission, id.as_str(), &audience),
                may_use,
                "{who:?}"
            );
        }
    }
    assert!(policy.any_role_may_invoke(&id, &audience));
    // A member whose roles invoke nothing is refused as anyone is.
    let guests = Policy::new(
        BTreeMap::from([(Role::new("guest"), RoleGrant::none())]),
        None,
    )
    .unwrap();
    let bob = principal("bob@x.io", &["guest"]);
    assert!(!may(
        &guests,
        &bob,
        Permission::AgentInvoke,
        id.as_str(),
        &audience
    ));
}

#[test]
fn the_owner_without_the_permission_is_refused() {
    let (id, audience) = kombi_of("ann@x.io");
    let policy = Policy::new(
        BTreeMap::from([(Role::new("guest"), RoleGrant::none())]),
        None,
    )
    .unwrap();
    let ann = principal("ann@x.io", &["guest"]);
    assert!(!may(
        &policy,
        &ann,
        Permission::AgentInvoke,
        id.as_str(),
        &audience
    ));
}

#[test]
fn check_scope_asks_only_the_permission_of_a_cloud_agents_id() {
    let (id, _) = kombi_of("ann@x.io");
    let policy = narrow_policy();
    let bob = principal("bob@x.io", &["user"]);
    assert_eq!(
        policy
            .access(&bob)
            .check_scope(Permission::AgentInvoke, &id),
        Ok(())
    );
    assert_eq!(
        policy
            .access(&bob)
            .check_scope(Permission::AgentInvoke, &AgentId::new("coder")),
        Err(Denied::OutOfScope(Permission::AgentInvoke))
    );
    let guest = Policy::new(
        BTreeMap::from([(Role::new("guest"), RoleGrant::none())]),
        None,
    )
    .unwrap();
    assert_eq!(
        guest
            .access(&principal("bob@x.io", &["guest"]))
            .check_scope(Permission::AgentInvoke, &id),
        Err(Denied::Permission(Permission::AgentInvoke))
    );
}

/// An agent asking a person's own cloud agent (ADR 0131, amendment 12): the check made before the registry is read
/// (`Static`, no audience yet) asks the permission, not a role's `agents`, which never name a cloud agent's id; the
/// check with the entry's `Owner` audience does the same. The deployment's only role invokes `chat` alone.
#[test]
fn an_ask_to_a_cloud_agent_needs_the_permission_and_not_a_role_s_agents() {
    let (id, audience) = kombi_of("ann@x.io");
    let chat_only = Policy::new(
        BTreeMap::from([(
            Role::new("user"),
            RoleGrant {
                agents: AgentScope::from_patterns(["chat"]),
                ..RoleGrant::user()
            },
        )]),
        None,
    )
    .unwrap();
    assert!(chat_only.any_role_may_invoke(&id, &AgentAudience::Static));
    assert!(chat_only.any_role_may_invoke(&id, &audience));
    // an id that is not a cloud agent's is still asked of the roles' `agents`
    assert!(!chat_only.any_role_may_invoke(&AgentId::new("coder"), &AgentAudience::Static));
    // a deployment where no role invokes anything refuses it before the registry, as any agent
    let reader = Policy::new(
        BTreeMap::from([(
            Role::new("reader"),
            RoleGrant {
                max_network_tier: None,
                permissions: BTreeSet::from([Permission::AgentRead]),
                max_tier: None,
                agents: AgentScope::from_patterns(["*"]),
                models: None,
            },
        )]),
        None,
    )
    .unwrap();
    assert!(!reader.any_role_may_invoke(&id, &AgentAudience::Static));
}

/// A role's cap holds on a cloud agent too, though no role's `agents` names one: its id is admitted by
/// the permission alone, and a cap that asked for the scope would be no cap at all.
#[test]
fn a_cap_holds_on_a_cloud_agent_no_role_names() {
    let (id, _) = kombi_of("ann@x.io");
    let policy = Policy::new(
        BTreeMap::from([(
            Role::new("user"),
            RoleGrant {
                agents: AgentScope::from_patterns(["chat"]),
                max_tier: Some(AccessTier::Edits),
                max_network_tier: Some(NetworkTier::Offline),
                models: Some(BTreeSet::from([ModelId::parse("fast").unwrap()])),
                ..RoleGrant::user()
            },
        )]),
        None,
    )
    .unwrap();
    let ann = principal("ann@x.io", &["user"]);
    let access = policy.access(&ann);
    assert_eq!(access.max_tier_for(&id), Some(AccessTier::Edits));
    assert_eq!(access.max_network_tier_for(&id), Some(NetworkTier::Offline));
    assert_eq!(
        access.models_for(&id),
        Some(BTreeSet::from([ModelId::parse("fast").unwrap()]))
    );
    assert_eq!(
        access.models_for(&AgentId::new("coder")),
        Some(BTreeSet::new())
    );
}

/// The ceiling that goes with a message for the agents it may lead to: never wider than what the
/// person would get from one of them directly.
#[test]
fn an_asked_agent_gets_no_more_models_than_any_the_person_may_start() {
    let set = |ids: &[&str]| {
        ids.iter()
            .map(|id| ModelId::parse(id).unwrap())
            .collect::<BTreeSet<_>>()
    };
    let asked = |roles: &[(&[&str], Option<&[&str]>)]| {
        let names: Vec<String> = (0..roles.len()).map(|i| format!("r{i}")).collect();
        let policy = Policy::new(
            names
                .iter()
                .zip(roles)
                .map(|(name, (agents, models))| {
                    let grant = RoleGrant {
                        agents: AgentScope::from_patterns(*agents),
                        models: models.map(set),
                        ..RoleGrant::user()
                    };
                    (Role::new(name.as_str()), grant)
                })
                .collect(),
            None,
        )
        .unwrap();
        let held: Vec<&str> = names.iter().map(String::as_str).collect();
        policy.access(&principal("ann@x.io", &held)).models_asked()
    };
    let (fast, deep): (&[&str], &[&str]) = (&["fast"], &["deep"]);
    assert_eq!(asked(&[(&["*"], None)]), None);
    assert_eq!(asked(&[(&["*"], Some(fast))]), Some(set(fast)));
    assert_eq!(asked(&[(&["*"], None), (&["helper"], Some(fast))]), None);
    assert_eq!(
        asked(&[(&["main"], None), (&["helper"], Some(fast))]),
        Some(set(fast))
    );
    assert_eq!(
        asked(&[(&["main"], Some(deep)), (&["helper"], Some(fast))]),
        Some(set(&[]))
    );
    assert_eq!(
        asked(&[(&["*"], Some(deep)), (&["helper"], Some(fast))]),
        Some(set(deep))
    );
}

/// ADR 0083: an API key acts as its maker's roles cut to its scopes, and never holds the three permissions no key
/// may hold, whatever its scopes or the roles say.
mod api_keys {
    use super::*;

    fn maker_policy() -> Policy {
        let all: BTreeSet<Permission> = Permission::ALL.into_iter().collect();
        Policy::new(
            BTreeMap::from([(
                Role::new("maker"),
                RoleGrant {
                    permissions: all,
                    agents: AgentScope::from_patterns(["coder"]),
                    ..RoleGrant::none()
                },
            )]),
            None,
        )
        .unwrap()
    }

    fn key(scopes: &[&str]) -> Principal {
        Principal {
            key_scopes: Some(scopes.iter().map(|s| (*s).to_owned()).collect()),
            ..principal("ana@example.test", &["maker"])
        }
    }

    #[test]
    fn a_person_is_not_cut_and_a_key_is() {
        let policy = maker_policy();
        let person = policy.access(&principal("ana@example.test", &["maker"]));
        assert!(!person.is_api_key());
        assert_eq!(person.permissions().len(), Permission::ALL.len());
        let access = policy.access(&key(&["thread.read", "agent.invoke"]));
        assert!(access.is_api_key());
        let held: Vec<Permission> = access.permissions().into_iter().map(|(p, _)| p).collect();
        assert_eq!(held, [Permission::AgentInvoke, Permission::ThreadRead]);
        assert!(!access.is_empty());
    }

    #[test]
    fn every_question_is_cut_not_only_has() {
        let policy = maker_policy();
        let access = policy.access(&key(&["thread.read", "agent.invoke"]));
        let id = AgentId::new("coder");
        let owner = user("ana@example.test");
        // inside the scopes, as the maker's roles grant it
        assert!(access.allows(Permission::ThreadRead, &thread_of(&owner)));
        assert!(access.check_scope(Permission::AgentInvoke, &id).is_ok());
        assert_eq!(access.roles_holding(Permission::ThreadRead).count(), 1);
        assert_eq!(
            access.agents(Permission::AgentInvoke),
            AgentScope::from_patterns(["coder"])
        );
        // outside them: refused, as a person who lacks the permission is
        assert!(!access.allows(Permission::ThreadWrite, &thread_of(&owner)));
        assert_eq!(
            access.check(Permission::ThreadWrite, &Resource::Anything),
            Err(Denied::Permission(Permission::ThreadWrite))
        );
        assert_eq!(access.roles_holding(Permission::ThreadWrite).count(), 0);
        assert_eq!(
            access.agents(Permission::AgentRead),
            AgentScope::Only(BTreeSet::new())
        );
        assert!(access.check_scope(Permission::AgentRead, &id).is_err());
        assert!(!access.has(Permission::Admin));
        assert_eq!(access.scope(Permission::ThreadWrite), None);
    }

    #[test]
    fn no_key_holds_the_three_permissions_even_when_a_scope_names_them() {
        let policy = maker_policy();
        let barred = [
            Permission::ApiKeyCreate,
            Permission::AccountDelete,
            Permission::ToolsUserAdd,
        ];
        for p in Permission::ALL {
            assert_eq!(p.barred_for_a_key(), barred.contains(&p), "{p}");
        }
        let access = policy.access(&key(&[
            "apikey.create",
            "account.delete",
            "tools.user.add",
            "thread.read",
        ]));
        for p in barred {
            assert!(!access.has(p), "{p}");
            assert!(access.check(p, &Resource::Anything).is_err(), "{p}");
        }
        assert!(access.has(Permission::ThreadRead));
    }

    #[test]
    fn a_scope_that_is_no_permission_counts_for_nothing_and_no_scope_is_no_access() {
        let policy = maker_policy();
        let access = policy.access(&key(&["nonsense", "thread.*", "*", ""]));
        assert!(access.permissions().is_empty());
        assert!(
            access.is_empty(),
            "a key that holds nothing is 403 no_access"
        );
        let none = policy.access(&Principal {
            key_scopes: Some(BTreeSet::new()),
            ..principal("ana@example.test", &["maker"])
        });
        assert!(none.is_empty());
    }

    #[test]
    fn a_key_is_no_wider_than_the_roles_it_kept() {
        let policy = maker_policy();
        // the maker's roles were not kept (an old key): a person with no known role holds nothing
        let no_roles = Principal {
            key_scopes: Some(["thread.read".to_owned()].into()),
            ..principal("ana@example.test", &[])
        };
        assert!(policy.access(&no_roles).is_empty());
        // a scope names a permission the roles do not grant: still not held
        let narrow = Policy::new(
            BTreeMap::from([(
                Role::new("maker"),
                RoleGrant {
                    permissions: [Permission::ThreadRead].into(),
                    ..RoleGrant::none()
                },
            )]),
            None,
        )
        .unwrap();
        let access = narrow.access(&key(&["thread.read", "thread.write"]));
        assert!(access.has(Permission::ThreadRead) && !access.has(Permission::ThreadWrite));
    }
}
