//! The procedures of shared projects about people, invitations and the owner's pledge (ADR 0139), as methods of the
//! application. The rules are [`orch_core::Project`]'s.
//!
//! - **An API key calls none of them**: a membership outlives the key that made it.
//! - **A blocked person starts nothing**: they make, join, change and pay for no project. They may still read and leave.
//! - **The code of an invitation** is `pinv_` and 256 random bits. It is shown once, in the answer that made it; the store
//!   keeps its SHA-256 digest.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use orch_core::{
    KeptPledge, MAX_OWNED_PROJECTS, MAX_PROJECTS_OF_PERSON, NewProject, Project, ProjectFate,
    ProjectId, ProjectInvitation, ProjectInvitationId, ProjectPerson, ProjectPersonId,
    ProjectRefusal, ProjectRole, Timestamp, UsageMonth, UserId,
};
use orch_ports::{Clock, IdGen, Ports, Principal, ProjectChange, SpendQuery};
use orch_prompt_envelope::read_pledge;
use secrecy::{ExposeSecret, SecretString};
use uuid::Uuid;

use super::App;
use super::signup::digest_of;
use crate::error::AppError;
use crate::projects::Projects;

/// How long an invitation can be accepted after it is made. A membership does not end with it.
pub const PROJECT_INVITATION_DAYS: i64 = 7;
/// The first year a usage can be asked for.
const FIRST_USAGE_YEAR: i16 = 1970;
/// The prefix of a code, so that a leaked one can be recognised by a scanner.
const CODE_PREFIX: &str = "pinv_";
/// The characters of a code: the prefix, and 32 bytes of unpadded base64url.
const CODE_CHARS: usize = 48;

/// A project, and who the caller is in it.
#[derive(Debug, Clone)]
pub struct SeenProject {
    /// The project, whole: what the caller may read of it is the API's to pick.
    pub project: Project,
    /// The caller in it.
    pub me: ProjectPerson,
}

/// What a project used in a month, as the caller may read it. Amounts are millionths of the currency's unit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectUsage {
    /// The UTC month.
    pub month: UsageMonth,
    /// The currency of the owner's pledge. `None` before the first one.
    pub currency: Option<String>,
    /// Everything the project used, by people whose account is erased too: for the owner alone.
    pub amount: Option<u64>,
    /// The pledge's limit a month: for the owner alone.
    pub monthly_limit: Option<u64>,
    /// The owner reads everybody who is in the project, and those who left and used something. Anybody else reads their
    /// own line.
    pub people: Vec<(ProjectPersonId, u64)>,
}

/// An invitation just made: the only value that holds its code. `Debug` shows nothing of the code.
#[derive(Debug)]
pub struct IssuedProjectInvitation {
    /// What the store keeps.
    pub invitation: ProjectInvitation,
    code: SecretString,
}

impl IssuedProjectInvitation {
    /// The code, to be written into the one answer that shows it.
    pub fn code(&self) -> &str {
        self.code.expose_secret()
    }
}

/// An id that is not one is an id that never existed.
fn uuid_or(text: &str, refusal: ProjectRefusal) -> Result<Uuid, AppError> {
    // The one form an answer writes: a second spelling of an id would be a second name for it.
    Uuid::parse_str(text)
        .ok()
        .filter(|id| id.to_string() == text)
        .ok_or_else(|| refusal.into())
}

fn project_id(text: &str) -> Result<ProjectId, AppError> {
    uuid_or(text, ProjectRefusal::NotFound).map(ProjectId)
}

fn person_id(text: &str) -> Result<ProjectPersonId, AppError> {
    uuid_or(text, ProjectRefusal::PersonNotFound).map(ProjectPersonId)
}

fn seen(project: Project, person: &UserId) -> Result<SeenProject, AppError> {
    let me = project.person_of(person)?.clone();
    Ok(SeenProject { project, me })
}

/// Reads `statement` as the pledge of `owner` for `project`.
fn pledge_of(
    statement: &str,
    project: ProjectId,
    owner: ProjectPersonId,
    now: Timestamp,
) -> Result<KeptPledge, ProjectRefusal> {
    let second = u64::try_from(now.as_second()).unwrap_or_default();
    let read = read_pledge(statement, second).map_err(|error| {
        tracing::info!(reason = %error, "the pledge of a project was refused");
        ProjectRefusal::BadStatement
    })?;
    if read.project != project.to_string() || read.owner != owner.to_string() {
        return Err(ProjectRefusal::BadStatement);
    }
    let signed_at = i64::try_from(read.iat)
        .ok()
        .and_then(|second| Timestamp::from_second(second).ok())
        .ok_or(ProjectRefusal::BadStatement)?;
    Ok(KeptPledge {
        statement: statement.to_owned(),
        revision: read.revision,
        monthly_limit: read.monthly_limit,
        person_limit: read.person_limit,
        currency: read.currency,
        signed_at,
    })
}

fn code_digest(code: &str) -> Result<orch_ports::KeyDigest, AppError> {
    if code.len() != CODE_CHARS || !code.starts_with(CODE_PREFIX) {
        return Err(ProjectRefusal::InvitationNotFound.into());
    }
    digest_of(code)
}

/// A change that keeps the project.
fn keep(
    change: impl FnOnce(&mut Project) -> Result<(), ProjectRefusal> + Send + 'static,
) -> ProjectChange {
    Box::new(move |project| change(project).map(|()| ProjectFate::Keep))
}

impl<P: Ports> App<P> {
    /// The projects, for a caller who may read and leave them.
    fn projects_of(&self, who: &Principal) -> Result<&Projects, AppError> {
        let projects = self.cfg.projects.as_ref().ok_or(ProjectRefusal::Off)?;
        if self.access(who).is_api_key() {
            return Err(ProjectRefusal::Forbidden.into());
        }
        Ok(projects)
    }

    /// The projects, for a caller who starts or changes something.
    async fn projects_for_change(&self, who: &Principal) -> Result<&Projects, AppError> {
        let projects = self.projects_of(who)?;
        self.check_block(&self.access(who), who).await?;
        Ok(projects)
    }

    /// Runs `change` on the project `id` as the caller, and answers it as they see it now.
    async fn change_project(
        &self,
        who: &Principal,
        id: &str,
        change: impl FnOnce(&mut Project, &UserId, Timestamp) -> Result<(), ProjectRefusal>
        + Send
        + 'static,
    ) -> Result<SeenProject, AppError> {
        let projects = self.projects_for_change(who).await?;
        let (user, now) = (who.user.clone(), self.ports().clock().now());
        let project = projects
            .change(project_id(id)?, keep(move |p| change(p, &user, now)))
            .await?;
        seen(project, &who.user)
    }

    /// Runs `change`, which keeps the pledge `statement` of the caller, after whoever counts the project's work has seen it.
    ///
    /// - Everything `change` refuses is refused before the payer hears of it, so nobody but the person who may pay sets a
    ///   term there.
    /// - A statement the payer refuses is not kept. One that ends the pledge is kept all the same: an owner can always stop
    ///   paying, and no call goes out for a project whose limit is zero.
    /// - A payer that cannot be reached refuses nothing. It may even have taken the statement and lost its answer. The
    ///   statement is kept and goes with every call, and the payer checks it there.
    /// - Both runs of `change` read one time, so a statement cannot grow too old between them. An offer taken back between
    ///   them is refused though the payer holds the next owner's terms: the owner's next pledge, which is a higher one, puts
    ///   that right.
    async fn change_who_pays(
        &self,
        who: &Principal,
        id: &str,
        statement: &str,
        change: impl Fn(&mut Project, &UserId, Timestamp) -> Result<(), ProjectRefusal> + Send + 'static,
    ) -> Result<SeenProject, AppError> {
        let projects = self.projects_for_change(who).await?;
        let now = self.ports().clock().now();
        if projects.has_payer() {
            let mut trial = projects.seen_by(&who.user, project_id(id)?).await?;
            change(&mut trial, &who.user, now)?;
            let ends = trial.pledge().is_some_and(|p| p.monthly_limit == 0);
            match projects
                .check_with_payer(trial.id, &who.user, statement)
                .await
            {
                Ok(()) => {}
                Err(AppError::Project(ProjectRefusal::PayerUnavailable)) => {
                    tracing::warn!(project = %trial.id, "a pledge is kept that the model gateway has not checked yet");
                }
                Err(AppError::Project(ProjectRefusal::BadStatement)) if ends => {
                    tracing::warn!(project = %trial.id, "a pledge of zero is kept that the model gateway refused");
                }
                Err(refused) => return Err(refused),
            }
        }
        self.change_project(who, id, move |p, me, _| change(p, me, now))
            .await
    }

    /// Refuses a caller who has as many projects as a person may. Calls at the same instant may pass it by their number: it
    /// bounds a list, and is not a security check.
    async fn check_project_limit(
        &self,
        projects: &Projects,
        who: &UserId,
        owned: bool,
    ) -> Result<(), AppError> {
        let mine = projects.of_person(who).await?;
        let owns = |p: &&Project| {
            p.person_of(who)
                .is_ok_and(|me| me.role == ProjectRole::Owner)
        };
        let full = if owned {
            mine.iter().filter(owns).count() >= MAX_OWNED_PROJECTS
        } else {
            mine.len() >= MAX_PROJECTS_OF_PERSON
        };
        if full {
            return Err(ProjectRefusal::Limit.into());
        }
        Ok(())
    }

    /// `listProjects`: the projects the caller is in, by name.
    ///
    /// # Errors
    /// [`ProjectRefusal::Off`], [`ProjectRefusal::Forbidden`] for an API key, and the store's failures, as every
    /// procedure of a project.
    pub async fn list_projects(&self, who: &Principal) -> Result<Vec<SeenProject>, AppError> {
        self.projects_of(who)?
            .of_person(&who.user)
            .await?
            .into_iter()
            .map(|project| seen(project, &who.user))
            .collect()
    }

    /// `createProject`: a project the caller owns.
    ///
    /// # Errors
    /// [`ProjectRefusal::Invalid`], [`ProjectRefusal::Limit`], and those of [`App::list_projects`].
    pub async fn create_project(
        &self,
        who: &Principal,
        name: &str,
        about: &str,
        my_name: &str,
    ) -> Result<SeenProject, AppError> {
        let projects = self.projects_for_change(who).await?;
        let ids = self.ports().ids();
        let new = NewProject {
            id: ProjectId(ids.new_id()),
            person: ProjectPersonId(ids.new_id()),
            owner: &who.user,
            name,
            about,
            my_name,
        };
        let project = Project::new(new, self.ports().clock().now())?;
        self.check_project_limit(projects, &who.user, true).await?;
        self.check_project_limit(projects, &who.user, false).await?;
        projects.create(&project).await?;
        seen(project, &who.user)
    }

    /// `getProject`, and what the lists of its people and `getProjectAccess` read.
    ///
    /// # Errors
    /// [`ProjectRefusal::NotFound`] for anybody who is not in it, and those of [`App::list_projects`].
    pub async fn get_project(&self, who: &Principal, id: &str) -> Result<SeenProject, AppError> {
        let project = self
            .projects_of(who)?
            .seen_by(&who.user, project_id(id)?)
            .await?;
        seen(project, &who.user)
    }

    /// `updateProject`. `None` keeps a value.
    ///
    /// # Errors
    /// Those of [`Project::update`] and [`App::list_projects`].
    pub async fn update_project(
        &self,
        who: &Principal,
        id: &str,
        name: Option<String>,
        about: Option<String>,
        chat_memory: Option<bool>,
    ) -> Result<SeenProject, AppError> {
        self.change_project(who, id, move |p, me, now| {
            p.update(me, name.as_deref(), about.as_deref(), chat_memory, now)
        })
        .await
    }

    /// `deleteProject`: everything of it goes. A blocked owner may.
    ///
    /// # Errors
    /// Those of [`Project::check_delete`] and [`App::list_projects`].
    pub async fn delete_project(
        &self,
        who: &Principal,
        id: &str,
        confirm: String,
    ) -> Result<(), AppError> {
        let projects = self.projects_of(who)?;
        let (user, id) = (who.user.clone(), project_id(id)?);
        projects
            .change(
                id,
                Box::new(move |p| {
                    p.check_delete(&user, &confirm)
                        .map(|()| ProjectFate::Delete)
                }),
            )
            .await?;
        tracing::info!(project = %id, "a shared project was deleted");
        Ok(())
    }

    /// `setProjectRole`.
    ///
    /// # Errors
    /// Those of [`Project::set_role`] and [`App::list_projects`].
    pub async fn set_project_role(
        &self,
        who: &Principal,
        id: &str,
        person: &str,
        role: ProjectRole,
    ) -> Result<ProjectPerson, AppError> {
        // The project comes first: a caller who is not in it learns nothing of the person's id.
        self.get_project(who, id).await?;
        let person = person_id(person)?;
        let seen = self
            .change_project(who, id, move |p, me, _| p.set_role(me, person, role))
            .await?;
        seen.project
            .people
            .into_iter()
            .find(|p| p.id == person)
            .ok_or_else(|| ProjectRefusal::PersonNotFound.into())
    }

    /// `removeProjectPerson`: the person is out at their next call. A person who names themselves leaves; a blocked one may.
    ///
    /// # Errors
    /// Those of [`Project::remove`] and [`App::list_projects`].
    pub async fn remove_project_person(
        &self,
        who: &Principal,
        id: &str,
        person: &str,
    ) -> Result<(), AppError> {
        let me = self.get_project(who, id).await?.me.id;
        let person = person_id(person)?;
        let projects = if me == person {
            self.projects_of(who)?
        } else {
            self.projects_for_change(who).await?
        };
        let (user, now) = (who.user.clone(), self.ports().clock().now());
        projects
            .change(project_id(id)?, keep(move |p| p.remove(&user, person, now)))
            .await?;
        tracing::info!(project = %id, person = %person, left = me == person, "a person is out of a shared project");
        Ok(())
    }

    /// `listProjectInvitations`: the owner's and the managers'.
    ///
    /// # Errors
    /// [`ProjectRefusal::Forbidden`] for a member, and those of [`App::get_project`].
    pub async fn list_project_invitations(
        &self,
        who: &Principal,
        id: &str,
    ) -> Result<Vec<ProjectInvitation>, AppError> {
        let seen = self.get_project(who, id).await?;
        seen.project.allowed(&who.user, ProjectRole::manages)?;
        Ok(seen.project.invitations)
    }

    /// `createProjectInvitation`: an invitation with its code, shown once.
    ///
    /// # Errors
    /// Those of [`Project::invite`] and [`App::list_projects`].
    pub async fn create_project_invitation(
        &self,
        who: &Principal,
        id: &str,
        label: &str,
        role: ProjectRole,
    ) -> Result<IssuedProjectInvitation, AppError> {
        let ids = self.ports().ids();
        let mut bytes = [0_u8; 32];
        bytes[..16].copy_from_slice(&ids.new_token_bytes());
        bytes[16..].copy_from_slice(&ids.new_token_bytes());
        let code = SecretString::from(format!("{CODE_PREFIX}{}", URL_SAFE_NO_PAD.encode(bytes)));
        let now = self.ports().clock().now();
        let new = ProjectInvitation {
            id: ProjectInvitationId(ids.new_id()),
            label: label.to_owned(),
            role,
            digest: digest_of(code.expose_secret())?.as_str().to_owned(),
            created_at: now,
            expires_at: now
                .checked_add(jiff::SignedDuration::from_hours(
                    PROJECT_INVITATION_DAYS * 24,
                ))
                .map_err(|_| AppError::internal("the end of an invitation is out of range"))?,
            accepted: false,
        };
        let invitation_id = new.id;
        let seen = self
            .change_project(who, id, move |p, me, _| p.invite(me, new))
            .await?;
        let invitation = seen
            .project
            .invitations
            .into_iter()
            .find(|i| i.id == invitation_id)
            .ok_or(ProjectRefusal::InvitationNotFound)?;
        Ok(IssuedProjectInvitation { invitation, code })
    }

    /// `revokeProjectInvitation`: ends an invitation nobody accepted.
    ///
    /// # Errors
    /// Those of [`Project::revoke`] and [`App::list_projects`].
    pub async fn revoke_project_invitation(
        &self,
        who: &Principal,
        id: &str,
        invitation: &str,
    ) -> Result<(), AppError> {
        self.get_project(who, id).await?;
        let invitation = uuid_or(invitation, ProjectRefusal::InvitationNotFound)?;
        self.change_project(who, id, move |p, me, _| {
            p.revoke(me, ProjectInvitationId(invitation))
        })
        .await?;
        Ok(())
    }

    /// `previewProjectInvitation`: the project a code opens, and the invitation. Nobody joins.
    ///
    /// # Errors
    /// [`ProjectRefusal::InvitationNotFound`], one answer for every code that opens nothing, and those of
    /// [`App::list_projects`].
    pub async fn preview_project_invitation(
        &self,
        who: &Principal,
        code: &str,
    ) -> Result<(Project, ProjectInvitation), AppError> {
        let projects = self.projects_of(who)?;
        let digest = code_digest(code)?;
        let id = projects.of_invitation(&digest).await?;
        let project = projects
            .find(id)
            .await?
            .ok_or(ProjectRefusal::InvitationNotFound)?;
        let now = self.ports().clock().now();
        let invitation = project.invitation(digest.as_str(), now)?.clone();
        Ok((project, invitation))
    }

    /// `acceptProjectInvitation`: makes the caller a person of the project. One who is in it gets it again.
    ///
    /// # Errors
    /// Those of [`Project::join`], [`ProjectRefusal::Limit`], and those of [`App::list_projects`].
    pub async fn accept_project_invitation(
        &self,
        who: &Principal,
        code: &str,
        my_name: String,
    ) -> Result<SeenProject, AppError> {
        let projects = self.projects_for_change(who).await?;
        let digest = code_digest(code)?;
        let id = projects.of_invitation(&digest).await?;
        self.check_project_limit(projects, &who.user, false).await?;
        let (user, now) = (who.user.clone(), self.ports().clock().now());
        let person = ProjectPersonId(self.ports().ids().new_id());
        let joined = projects
            .change(
                id,
                keep(move |p| p.join(&user, digest.as_str(), person, &my_name, now)),
            )
            .await;
        let project = match joined {
            // It was deleted since the code was looked up: the code opens nothing.
            Err(AppError::Project(ProjectRefusal::NotFound)) => {
                return Err(ProjectRefusal::InvitationNotFound.into());
            }
            joined => joined?,
        };
        let seen = seen(project, &who.user)?;
        tracing::info!(project = %id, person = %seen.me.id, "a person is in a shared project");
        Ok(seen)
    }

    /// `getProjectPledge`: the owner's alone.
    ///
    /// # Errors
    /// [`ProjectRefusal::Forbidden`], [`ProjectRefusal::NoPledge`], and those of [`App::get_project`].
    pub async fn get_project_pledge(
        &self,
        who: &Principal,
        id: &str,
    ) -> Result<KeptPledge, AppError> {
        let seen = self.get_project(who, id).await?;
        seen.project
            .allowed(&who.user, |role| role == ProjectRole::Owner)?;
        seen.me
            .pledge
            .ok_or_else(|| ProjectRefusal::NoPledge.into())
    }

    /// `putProjectPledge`. A blocked owner cannot.
    ///
    /// # Errors
    /// Those of [`Project::put_pledge`], [`ProjectRefusal::BadStatement`], and those of [`App::list_projects`].
    pub async fn put_project_pledge(
        &self,
        who: &Principal,
        id: &str,
        statement: String,
    ) -> Result<KeptPledge, AppError> {
        let text = statement.clone();
        let seen = self
            .change_who_pays(who, id, &text, move |p, me, now| {
                // Only the owner is told whether a statement is a good one.
                let owner = p.allowed(me, |role| role == ProjectRole::Owner)?.id;
                let pledge = pledge_of(&statement, p.id, owner, now)?;
                p.put_pledge(me, pledge)
            })
            .await?;
        seen.me
            .pledge
            .ok_or_else(|| ProjectRefusal::NoPledge.into())
    }

    /// `getProjectUsage`: a month (`YYYY-MM`, this UTC month without one) of what the present owner pays for. What a former
    /// owner paid is not in it.
    ///
    /// # Errors
    /// [`ProjectRefusal::Off`] where nobody counts a project's work, [`ProjectRefusal::Invalid`] for a month that is not
    /// one, [`ProjectRefusal::PayerUnavailable`], and those of [`App::get_project`].
    pub async fn get_project_usage(
        &self,
        who: &Principal,
        id: &str,
        month: Option<&str>,
    ) -> Result<ProjectUsage, AppError> {
        let projects = self.projects_of(who)?;
        if !projects.has_payer() {
            return Err(ProjectRefusal::Off.into());
        }
        let SeenProject { project, me } = self.get_project(who, id).await?;
        let month = match month {
            Some(text) => text
                .parse()
                .ok()
                .filter(|month: &UsageMonth| month.year() >= FIRST_USAGE_YEAR)
                .ok_or(ProjectRefusal::Invalid("month"))?,
            None => UsageMonth::of(self.ports().clock().now()),
        };
        let owner = project.owner().ok_or(ProjectRefusal::NotFound)?;
        let (Some(owner_user), Some(pledge)) = (&owner.user, &owner.pledge) else {
            return Ok(ProjectUsage {
                month,
                currency: None,
                amount: None,
                monthly_limit: None,
                people: Vec::new(),
            });
        };
        let spends = projects
            .spends(SpendQuery {
                project: project.id,
                owner: owner_user,
                currency: &pledge.currency,
                month,
            })
            .await?;
        let used = |person: &ProjectPerson| {
            spends
                .iter()
                .filter(|spend| person.user.as_ref() == Some(&spend.person))
                .fold(0_u64, |sum, spend| sum.saturating_add(spend.millionths))
        };
        let owns = me.role == ProjectRole::Owner;
        let people = if owns {
            let gone = project.people.iter().filter(|p| p.left_at.is_some());
            let mut lines: Vec<_> = project
                .present()
                .into_iter()
                .map(|p| (p.id, used(p)))
                .collect();
            lines.extend(gone.map(|p| (p.id, used(p))).filter(|(_, used)| *used > 0));
            lines
        } else {
            vec![(me.id, used(&me))]
        };
        let total = spends
            .iter()
            .fold(0_u64, |sum, spend| sum.saturating_add(spend.millionths));
        Ok(ProjectUsage {
            month,
            currency: Some(pledge.currency.clone()),
            amount: owns.then_some(total),
            monthly_limit: owns.then_some(pledge.monthly_limit),
            people,
        })
    }

    /// `offerProject`.
    ///
    /// # Errors
    /// Those of [`Project::offer`] and [`App::list_projects`].
    pub async fn offer_project(
        &self,
        who: &Principal,
        id: &str,
        person: &str,
    ) -> Result<SeenProject, AppError> {
        self.get_project(who, id).await?;
        let person = person_id(person)?;
        self.change_project(who, id, move |p, me, _| p.offer(me, person))
            .await
    }

    /// `withdrawProjectOffer`.
    ///
    /// # Errors
    /// Those of [`Project::withdraw_offer`] and [`App::list_projects`].
    pub async fn withdraw_project_offer(&self, who: &Principal, id: &str) -> Result<(), AppError> {
        self.change_project(who, id, |p, me, _| p.withdraw_offer(me))
            .await?;
        Ok(())
    }

    /// `answerProjectOffer`: with `statement`, the caller's own pledge, the project is theirs from now on.
    ///
    /// # Errors
    /// Those of [`Project::answer_offer`], [`ProjectRefusal::BadStatement`], [`ProjectRefusal::Limit`], and those of
    /// [`App::list_projects`].
    pub async fn answer_project_offer(
        &self,
        who: &Principal,
        id: &str,
        statement: Option<String>,
    ) -> Result<SeenProject, AppError> {
        let accepts = statement.is_some();
        let seen = self.get_project(who, id).await?;
        if seen.project.offered_to != Some(seen.me.id) {
            return Err(ProjectRefusal::OfferNotFound.into());
        }
        if accepts {
            let projects = self.projects_of(who)?;
            self.check_project_limit(projects, &who.user, true).await?;
        }
        let seen = match statement {
            Some(statement) => {
                let text = statement.clone();
                self.change_who_pays(who, id, &text, move |p, me, now| {
                    let person = p.person_of(me)?.id;
                    let pledge = pledge_of(&statement, p.id, person, now)?;
                    p.answer_offer(me, Some(pledge), now)
                })
                .await?
            }
            None => {
                self.change_project(who, id, |p, me, now| p.answer_offer(me, None, now))
                    .await?
            }
        };
        if accepts {
            tracing::info!(project = %id, owner = %seen.me.id, "a shared project has a new owner");
        }
        Ok(seen)
    }

    /// Forgets `owner` in every project for an account erase, whether or not the deployment still has projects, and says
    /// how many there were. The projects they own go.
    pub(super) async fn erase_projects_of(&self, owner: &UserId) -> Result<u64, AppError> {
        let kept = self.cfg.erase_stores.as_ref().map(|s| &s.projects);
        match kept.or(self.cfg.projects.as_ref()) {
            Some(projects) => projects.forget(owner, self.ports().clock().now()).await,
            None => Ok(0),
        }
    }
}
