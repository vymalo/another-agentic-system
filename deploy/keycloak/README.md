# Keycloak: the client, its roles and the groups

What the realm `vymalo` (`https://auth.verif.fyi/realms/vymalo`) needs for [`deploy/chart`](../chart/README.md) (ADR 0041). It is made **by hand** in the admin console. The Keycloak operator's `KeycloakRealmImport` "only supports creation of new realms and does not update" one (*verified 2026-10-03*, <https://www.keycloak.org/operator/realm-import>), and the realm exists. The JSON files are exports in Keycloak's format, to import or read as a checklist. **None holds a secret.** The client's secret is made by Keycloak and goes to AWS Secrets Manager (`oauth2_client_secret`). CI fails if a file gets a secret-looking member.

**For a realm and host of your own:** four exports carry this deployment's host: the confidential client and the web, Android and iOS clients. Write your host into a copy first ([Deploy, Keycloak](../../docs/guides/deploy/keycloak.md)).

## Parts

- [The files](readme/files.md) and [the import check](readme/import-check.md)
- [The dashboard's roles](readme/platform-roles.md) (ADR 0045)
- What each setting is for: [client](readme/settings.md), [roles](readme/settings-roles.md), [mappers](readme/settings-2.md), [groups and the CLI](readme/settings-3.md)
- [The web client](readme/web-client.md) (ADR 0054): [steps](readme/web-steps.md), [verified](readme/web-proof.md), [run](readme/web-run.md)
- [The desktop client](readme/desktop.md) and [the mobile clients](readme/mobile.md) (ADR 0047)
