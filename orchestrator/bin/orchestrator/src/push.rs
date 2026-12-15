//! Push devices, in the composition root (ADR 0077, slice N3b of issue 384, ADR 0009): the one place that
//! knows which adapter stands behind the secret store that seals a device's address, that reads the VAPID key
//! and that chooses between them from the configuration (`push` and `secrets`) and the role. The application
//! sees one vault and no adapter.
//!
//! | `push` | `secrets` | addresses sealed in |
//! |---|---|---|
//! | absent | any | nothing is built, nothing is opened |
//! | present | `store: pg` | a sealed table of Postgres (a pool of its own) |
//! | present | `store: openbao` | a KV v2 mount of OpenBao |
//!
//! `push` needs `secrets` (the file's rules refuse it without), so there is no third row, and it needs the Cargo
//! feature `push-webpush`: a build without it refuses the section when the file is read (exit 78) and never
//! ignores it. The deployment's `userToolServers` and `links` are **not** needed: push shares the sealed
//! store's keys and nothing else.
//!
//! **Which roles build the vault.** A process that serves routes (`all`, `control-plane`), where the
//! procedures of the devices and the presence of the streams are, and a process that runs workers (`all`,
//! `worker`), where the dispatcher sends and reads the sealed addresses. Nothing else opens a pool or a
//! secret store for them.
//!
//! **What is never shown.** `Debug` of the settings shows the subject and the ids of nothing secret: no key,
//! no digest key, no address.

#[cfg(feature = "push-webpush")]
mod enabled {
    use adam_host::Role;
    use orch_ports::Channel;
    use secrecy::{ExposeSecret, SecretString};

    /// What `push` (and `secrets`) say, in the terms of this process: present only when `push` is configured.
    #[derive(Clone)]
    pub struct PushSettings {
        /// The key of the address digests (`push.addressKey`), read.
        address_key: SecretString,
        /// The VAPID private key (`push.webPush.vapidPrivateKey`), read.
        vapid_private_key: SecretString,
        /// The contact of the VAPID token (`push.webPush.subject`).
        subject: String,
        /// The egress guard of ADR 0046 for a device's endpoint, at the registration and at the connection:
        /// the default one, plus the host names of `push.webPush.testOnlyEgressAllow` on a development or test
        /// stack (`push.webPush.testOnly`), which the file's rules refuse anywhere else.
        egress: orch_ports::EgressPolicy,
        /// How many hosts `push.webPush.testOnlyEgressAllow` names: the process warns at startup when it is
        /// not zero (the log is not set up yet when the file is read).
        test_only_hosts: usize,
        /// The keys of `secrets.pg`, with `secrets.pg.current` the one that seals.
        #[cfg(feature = "secrets-pg")]
        keyring: Option<orch_secrets_pg::Keyring>,
        /// `secrets.openbao`, with the token read.
        #[cfg(feature = "secrets-openbao")]
        openbao: Option<crate::user_tools::OpenBaoSettings>,
    }

    impl std::fmt::Debug for PushSettings {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_struct("PushSettings")
                .field("subject", &self.subject)
                .finish_non_exhaustive()
        }
    }

    impl PushSettings {
        /// The settings of a valid file, or `None` when `push` is absent.
        ///
        /// The file's rules have checked the shapes, so an error here is not a path a valid file takes: it is
        /// refused, never ignored.
        ///
        /// # Errors
        /// The words for the operator, naming the key.
        pub fn from_file(valid: &orch_config::Validated) -> Result<Option<Self>, String> {
            let Some(push) = valid.config.push.as_ref() else {
                return Ok(None);
            };
            let address_key = valid
                .secrets
                .push_address_key
                .as_ref()
                .ok_or_else(|| "push.addressKey: required".to_owned())?;
            let web = push
                .web_push
                .as_ref()
                .ok_or_else(|| "push.webPush: required".to_owned())?;
            let vapid = valid
                .secrets
                .push_vapid_private_key
                .as_ref()
                .ok_or_else(|| "push.webPush.vapidPrivateKey: required".to_owned())?;
            // the key must make a P-256 key, and the subject a VAPID subject: checked here, at startup, and
            // never at a person's first registration
            orch_push_webpush::Vapid::from_private_key(vapid.expose(), &web.subject)
                .map_err(|e| format!("push.webPush: {e}"))?;
            let egress = egress_policy(web)?;
            #[cfg(feature = "secrets-pg")]
            let keyring = match valid.config.secrets.as_ref().and_then(|s| s.pg.as_ref()) {
                Some(pg) => Some(
                    crate::user_tools::keyring(pg, &valid.secrets.user_secret_keys)
                        .map_err(|e| e.to_string())?,
                ),
                None => None,
            };
            #[cfg(feature = "secrets-openbao")]
            let openbao = crate::user_tools::openbao_settings(valid)?;
            Ok(Some(PushSettings {
                address_key: SecretString::from(address_key.expose().to_owned()),
                vapid_private_key: SecretString::from(vapid.expose().to_owned()),
                subject: web.subject.clone(),
                egress,
                test_only_hosts: web.test_only_egress_allow.len(),
                #[cfg(feature = "secrets-pg")]
                keyring,
                #[cfg(feature = "secrets-openbao")]
                openbao,
            }))
        }

        /// What the web is told (`getConfig`): the channels and the VAPID public key, derived from the
        /// private one.
        fn public(&self) -> anyhow::Result<orch_app::NotificationsPublic> {
            let vapid = orch_push_webpush::Vapid::from_private_key(
                self.vapid_private_key.expose_secret(),
                &self.subject,
            )
            .map_err(|e| crate::config::ConfigError::Invalid {
                var: "push.webPush",
                reason: e.to_string(),
            })?;
            Ok(orch_app::NotificationsPublic {
                channels: vec![Channel::WebPush, Channel::UnifiedPush],
                vapid_public_key: Some(vapid.public_key().to_owned()),
            })
        }
    }

    impl PushSettings {
        /// The sender of pushes: Web Push over the VAPID key, which also speaks UnifiedPush. Its egress guard
        /// judges the address again at the connection.
        #[cfg(any(feature = "secrets-pg", feature = "secrets-openbao"))]
        fn delivery(&self) -> anyhow::Result<std::sync::Arc<dyn orch_app::PushDelivery>> {
            let invalid = |reason: String| crate::config::ConfigError::Invalid {
                var: "push.webPush",
                reason,
            };
            let vapid = orch_push_webpush::Vapid::from_private_key(
                self.vapid_private_key.expose_secret(),
                &self.subject,
            )
            .map_err(|e| invalid(e.to_string()))?;
            let sender = orch_push_webpush::WebPushSender::new(vapid, self.egress.clone())
                .map_err(|e| invalid(e.to_string()))?;
            Ok(std::sync::Arc::new(orch_app::Delivering(sender)))
        }
    }

    /// [`build`] for the role of this process: the vault where the process serves routes, nothing where it
    /// does not.
    ///
    /// # Errors
    /// As [`build`].
    pub async fn build_for_role(
        role: Role,
        settings: Option<&PushSettings>,
        database_url: &str,
        direct_url: Option<&str>,
    ) -> anyhow::Result<Option<orch_app::DeviceSettings>> {
        let Some(settings) = settings else {
            return Ok(None);
        };
        // The control plane takes the devices and the presence of the streams; a worker runs the dispatcher
        // that sends, and reads the sealed addresses through the same vault.
        if !role.runs_control_plane() && !role.runs_workers() {
            tracing::info!(
                role = %role,
                "push is configured, and this process serves no routes and runs no dispatcher: it builds \
                 nothing for devices"
            );
            return Ok(None);
        }
        build(settings, database_url, direct_url).await
    }

    /// Builds the devices' settings: the addresses are sealed in the store `secrets` names (a pool of its own
    /// for the sealed Postgres table, so that a lock held in it never keeps a connection of the thread
    /// store).
    ///
    /// # Errors
    /// The secret store's database being down (exit 69, as the thread store's), a statement it refuses or its
    /// migrations not matching this build (exit 1), and a configuration error (exit 78) for a vault that
    /// cannot be built.
    #[allow(unused_variables)]
    pub async fn build(
        settings: &PushSettings,
        database_url: &str,
        direct_url: Option<&str>,
    ) -> anyhow::Result<Option<orch_app::DeviceSettings>> {
        #[cfg(any(feature = "secrets-pg", feature = "secrets-openbao"))]
        use std::sync::Arc;

        #[cfg(feature = "secrets-pg")]
        if let Some(keyring) = &settings.keyring {
            use anyhow::Context as _;
            use orch_secrets_pg::PgSecretStore;

            let secrets = PgSecretStore::connect(database_url, keyring.clone())
                .await
                .context("cannot connect the secret store to Postgres (secrets)")?;
            // Idempotent and serialised by the migrator's advisory lock: every replica, the broker of people's
            // own servers and the links may run it at boot.
            match direct_url {
                Some(direct) => PgSecretStore::migrate_direct(direct).await,
                None => secrets.migrate().await,
            }
            .context("cannot apply the migrations of the secret store (secrets)")?;
            announce(settings, "Postgres (secrets.store pg)");
            return Ok(Some(
                orch_app::DeviceSettings::new(
                    Arc::new(orch_app::SealedByStore(secrets)),
                    settings.address_key.expose_secret().as_bytes().to_vec(),
                    settings.public()?,
                )
                .with_egress(settings.egress.clone())
                .with_delivery(settings.delivery()?),
            ));
        }

        #[cfg(feature = "secrets-openbao")]
        if let Some(bao) = &settings.openbao {
            let secrets = crate::user_tools::openbao_store(bao)?;
            announce(settings, "OpenBao (secrets.store openbao)");
            return Ok(Some(
                orch_app::DeviceSettings::new(
                    Arc::new(orch_app::SealedByStore(secrets)),
                    settings.address_key.expose_secret().as_bytes().to_vec(),
                    settings.public()?,
                )
                .with_egress(settings.egress.clone())
                .with_delivery(settings.delivery()?),
            ));
        }

        // not a path a valid file takes: `push` needs `secrets`, and a store this build lacks was refused
        // when the file was read
        Err(crate::config::ConfigError::Invalid {
            var: "push",
            reason: "the addresses have nowhere to be sealed: the secrets section is absent or its store is not in this build"
                .to_owned(),
        }
        .into())
    }

    /// The egress guard of the push endpoints: the default one (`https`, no private address), and, only when
    /// `push.webPush.testOnly` is set, the exact host names of `push.webPush.testOnlyEgressAllow` as allowed
    /// (ADR 0046, draft amendment). The file's rules have refused the allowance without the flag and in
    /// production; this refuses it again, so that no other path of the code can build it. `announce` logs a loud
    /// warning when the allowance is set.
    pub(super) fn egress_policy(
        web: &orch_config::PushWebPush,
    ) -> Result<orch_ports::EgressPolicy, String> {
        if web.test_only_egress_allow.is_empty() {
            return Ok(orch_ports::EgressPolicy::new());
        }
        if !web.test_only {
            return Err(
                "push.webPush.testOnlyEgressAllow: needs push.webPush.testOnly: true".to_owned(),
            );
        }
        let policy = orch_ports::EgressPolicy::from_lists(
            &web.test_only_egress_allow,
            std::iter::empty::<&str>(),
        )
        .map_err(|e| format!("push.webPush.testOnlyEgressAllow: {e}"))?;
        Ok(policy)
    }

    /// Says once, at startup, that devices can be registered: never a key, an address or a URL.
    #[cfg(any(feature = "secrets-pg", feature = "secrets-openbao"))]
    fn announce(settings: &PushSettings, sealed_in: &str) {
        if settings.test_only_hosts > 0 {
            tracing::warn!(
                hosts = settings.test_only_hosts,
                "push.webPush.testOnly is set: the egress guard lets push endpoints name the hosts of \
                 push.webPush.testOnlyEgressAllow even when they resolve to a private address. This is for a \
                 development or test stack and must never run where real people are served"
            );
        }
        tracing::info!(
            channels = "webpush, unifiedpush",
            "people may register push devices (push); the addresses are sealed in {sealed_in}"
        );
    }
}

#[cfg(all(test, feature = "push-webpush"))]
mod egress_tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::enabled::egress_policy;

    fn web(test_only: bool, hosts: &[&str]) -> orch_config::PushWebPush {
        serde_json::from_value(serde_json::json!({
            "vapidPrivateKey": { "env": "X" },
            "subject": "mailto:ops@example.test",
            "testOnly": test_only,
            "testOnlyEgressAllow": hosts,
        }))
        .unwrap()
    }

    #[test]
    fn without_the_allowance_the_guard_is_the_default_one() {
        let policy = egress_policy(&web(false, &[])).unwrap();
        assert_eq!(policy, orch_ports::EgressPolicy::new());
    }

    #[test]
    fn the_allowance_is_refused_again_here_without_the_dev_flag() {
        assert!(egress_policy(&web(false, &["mock-push"])).is_err());
    }

    #[test]
    fn with_the_flag_the_named_host_passes_and_no_other_private_host() {
        let policy = egress_policy(&web(true, &["localhost"])).unwrap();
        assert!(policy.check_url("https://localhost/push").is_ok());
        for refused in [
            "https://127.0.0.1/push",
            "https://10.0.0.5/push",
            "https://other.localhost/push",
            "http://localhost/push",
        ] {
            assert!(policy.check_url(refused).is_err(), "{refused}");
        }
        assert!(
            orch_ports::EgressPolicy::new()
                .check_url("https://localhost/push")
                .is_err()
        );
    }
}

#[cfg(feature = "push-webpush")]
pub use enabled::{PushSettings, build_for_role};

/// A build without the Cargo feature `push-webpush`: the section is refused when the file is read, so
/// this type has no value and nothing is built.
#[cfg(not(feature = "push-webpush"))]
#[derive(Debug, Clone)]
pub enum PushSettings {}

#[cfg(not(feature = "push-webpush"))]
impl PushSettings {
    /// `None` without `push`; with it, the words for the operator.
    ///
    /// # Errors
    /// The words for the operator, naming the key.
    pub fn from_file(valid: &orch_config::Validated) -> Result<Option<Self>, String> {
        if valid.config.push.is_some() {
            return Err(
                "push: needs the Cargo feature \"push-webpush\", which this build does not have (ADR 0077)"
                    .to_owned(),
            );
        }
        Ok(None)
    }
}
