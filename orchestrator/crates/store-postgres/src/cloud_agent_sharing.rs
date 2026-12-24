//! `CloudAgentSharing` over Postgres: the invitations to a person's cloud agent and the members they make
//! (ADR 0131, amendment 13). The table is `cloud_agent_invitations` (migration `0091`), beside
//! `cloud_agents`, whose rows it goes with.
//!
//! - **Accepting is one conditional `UPDATE`**, so of many callers at once one takes an open invitation.
//! - **Every value is a bound parameter**, and a driver's error that carries a row is not kept.

use std::collections::BTreeSet;

use jiff::Timestamp;
use orch_core::{CloudAgentForm, CloudAgentId, UserId};
use orch_ports::{
    CloudAgentInvitation, CloudAgentInvitationId, CloudAgentSharing, CloudAgentStoreError,
    InviteOutcome, KeyDigest, NewCloudAgentInvitation,
};
use uuid::Uuid;

use crate::cloud_agents::{PgCloudAgents, db_err};
use crate::codec::to_db;
use crate::sql::{query, query_as};

type InvitationRow = (Uuid, String, Timestamp, Timestamp, Option<Timestamp>);

fn undecodable() -> CloudAgentStoreError {
    CloudAgentStoreError::internal("a row of the cloud agent invitations does not decode")
}

impl CloudAgentSharing for PgCloudAgents {
    async fn invite(
        &self,
        owner: &UserId,
        agent: &CloudAgentId,
        invitation: &NewCloudAgentInvitation,
        max: usize,
    ) -> Result<InviteOutcome, CloudAgentStoreError> {
        let (owned,): (bool,) =
            query_as("SELECT EXISTS (SELECT 1 FROM cloud_agents WHERE id = $1 AND owner = $2)")
                .bind(agent.as_str())
                .bind(owner.as_str())
                .fetch_one(self.pool())
                .await
                .map_err(db_err)?;
        if !owned {
            return Ok(InviteOutcome::NoAgent);
        }
        let now = to_db(invitation.created_at);
        query(
            "DELETE FROM cloud_agent_invitations \
             WHERE agent = $1 AND owner IS NULL AND expires_at <= $2",
        )
        .bind(agent.as_str())
        .bind(now)
        .execute(self.pool())
        .await
        .map_err(db_err)?;
        // The agent is asked again: one deleted since is no agent, not a broken foreign key.
        let done = query(
            "INSERT INTO cloud_agent_invitations (id, agent, label, digest, created_at, expires_at) \
             SELECT $1, a.id, $3, $4, $5, $6 FROM cloud_agents a \
             WHERE a.id = $2 AND a.owner = $7 \
               AND (SELECT count(*) FROM cloud_agent_invitations WHERE agent = $2) < $8",
        )
        .bind(invitation.id.0)
        .bind(agent.as_str())
        .bind(invitation.label.as_str())
        .bind(invitation.digest.as_str())
        .bind(now)
        .bind(to_db(invitation.expires_at))
        .bind(owner.as_str())
        .bind(i64::try_from(max).unwrap_or(i64::MAX))
        .execute(self.pool())
        .await
        .map_err(db_err)?;
        Ok(if done.rows_affected() == 0 {
            InviteOutcome::Full
        } else {
            InviteOutcome::Kept
        })
    }

    async fn invitations(
        &self,
        owner: &UserId,
        agent: &CloudAgentId,
    ) -> Result<Vec<CloudAgentInvitation>, CloudAgentStoreError> {
        let rows: Vec<InvitationRow> = query_as(
            "SELECT i.id, i.label, i.created_at, i.expires_at, i.accepted_at \
             FROM cloud_agent_invitations i JOIN cloud_agents a ON a.id = i.agent \
             WHERE a.id = $1 AND a.owner = $2 ORDER BY i.created_at, i.id",
        )
        .bind(agent.as_str())
        .bind(owner.as_str())
        .fetch_all(self.pool())
        .await
        .map_err(db_err)?;
        Ok(rows
            .into_iter()
            .map(
                |(id, label, created_at, expires_at, accepted_at)| CloudAgentInvitation {
                    id: CloudAgentInvitationId(id),
                    label,
                    created_at,
                    expires_at,
                    accepted_at,
                },
            )
            .collect())
    }

    async fn revoke_invitation(
        &self,
        owner: &UserId,
        agent: &CloudAgentId,
        id: CloudAgentInvitationId,
    ) -> Result<bool, CloudAgentStoreError> {
        // The row, and every other row of the same member of the same agent.
        let done = query(
            "WITH gone AS ( \
               SELECT i.id, i.owner FROM cloud_agent_invitations i JOIN cloud_agents a ON a.id = i.agent \
               WHERE i.id = $1 AND a.id = $2 AND a.owner = $3) \
             DELETE FROM cloud_agent_invitations d USING gone \
             WHERE d.agent = $2 AND (d.id = gone.id OR d.owner = gone.owner)",
        )
        .bind(id.0)
        .bind(agent.as_str())
        .bind(owner.as_str())
        .execute(self.pool())
        .await
        .map_err(db_err)?;
        Ok(done.rows_affected() > 0)
    }

    async fn accept_invitation(
        &self,
        digest: &KeyDigest,
        person: &UserId,
        now: Timestamp,
    ) -> Result<Option<CloudAgentId>, CloudAgentStoreError> {
        let now = to_db(now);
        let taken: Option<(String,)> = query_as(
            "UPDATE cloud_agent_invitations i SET owner = $2, accepted_at = $3 FROM cloud_agents a \
             WHERE i.digest = $1 AND i.owner IS NULL AND i.expires_at > $3 \
               AND a.id = i.agent AND a.owner <> $2 \
               AND NOT EXISTS (SELECT 1 FROM cloud_agent_invitations m \
                               WHERE m.agent = i.agent AND m.owner = $2) \
             RETURNING i.agent",
        )
        .bind(digest.as_str())
        .bind(person.as_str())
        .bind(now)
        .fetch_optional(self.pool())
        .await
        .map_err(db_err)?;
        let found = match taken {
            Some(taken) => Some(taken),
            // Nothing was taken: the person may be a member already, by this invitation or another.
            None => query_as::<(String,)>(
                "SELECT i.agent FROM cloud_agent_invitations i \
                 WHERE i.digest = $1 AND (i.owner = $2 OR (i.owner IS NULL AND i.expires_at > $3)) \
                   AND EXISTS (SELECT 1 FROM cloud_agent_invitations m \
                               WHERE m.agent = i.agent AND m.owner = $2)",
            )
            .bind(digest.as_str())
            .bind(person.as_str())
            .bind(now)
            .fetch_optional(self.pool())
            .await
            .map_err(db_err)?,
        };
        found
            .map(|(agent,)| CloudAgentId::parse(&agent).map_err(|_| undecodable()))
            .transpose()
    }

    async fn members(
        &self,
        agent: &CloudAgentId,
    ) -> Result<BTreeSet<UserId>, CloudAgentStoreError> {
        let rows: Vec<(String,)> = query_as(
            "SELECT owner FROM cloud_agent_invitations WHERE agent = $1 AND owner IS NOT NULL",
        )
        .bind(agent.as_str())
        .fetch_all(self.pool())
        .await
        .map_err(db_err)?;
        Ok(rows.iter().map(|(owner,)| UserId::new(owner)).collect())
    }

    async fn shared_with(
        &self,
        person: &UserId,
    ) -> Result<Vec<(CloudAgentId, CloudAgentForm)>, CloudAgentStoreError> {
        let rows: Vec<(String, serde_json::Value)> = query_as(
            "SELECT a.id, a.form FROM cloud_agents a \
             WHERE a.id IN (SELECT agent FROM cloud_agent_invitations WHERE owner = $1) \
             ORDER BY a.id",
        )
        .bind(person.as_str())
        .fetch_all(self.pool())
        .await
        .map_err(db_err)?;
        rows.into_iter()
            .map(|(id, form)| {
                Ok((
                    CloudAgentId::parse(&id).map_err(|_| undecodable())?,
                    serde_json::from_value(form).map_err(|_| undecodable())?,
                ))
            })
            .collect()
    }

    async fn forget_member(&self, person: &UserId) -> Result<u64, CloudAgentStoreError> {
        let done = query("DELETE FROM cloud_agent_invitations WHERE owner = $1")
            .bind(person.as_str())
            .execute(self.pool())
            .await
            .map_err(db_err)?;
        Ok(done.rows_affected())
    }
}
