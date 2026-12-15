# `orch-app`: seen roles

This page is part of the [`orch-app` README](README.md).

`src/app/person_roles.rs` (draft ADR amendment to ADR 0083). `App::record_person_roles` keeps the roles a person's own credential carried. It writes at most once an hour unless the set changed. It never records for an API key or a credential with no roles. `App::fresh_person_roles` reads them while they are at most `auth.followRoles.maxAgeHours` old. Erasing an account deletes the row. `PersonRolesSettings` is in `AppConfig::person_roles`; `None` records nothing. `tests/person_roles.rs`.
