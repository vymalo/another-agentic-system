//! The procedures of the chat schema's six modules and of the public schema, from one table each.
//!
//! A row says how a procedure is served by the handlers behind it ([`Route`]); the macro writes the
//! method of the generated `ProcedureRegistry` trait for it, so what is written by hand is the
//! tables and the generic functions of [`Forwarder`](crate::forward::Forwarder).
//!
//! `unary` is a procedure with one answer (a list is a JSON array, which is the `Vec` the trait asks
//! for); `stream` is one of the `@stream` procedures, which yield frames as the handler's stream
//! produces them; `live` is a `stream` whose caller may ask for short live pieces (`?short-pieces=true`).

use cratestack::futures::{Stream, StreamExt};
use cratestack::{CratestackContext, CratestackError};
use orch_agui_proto::short::Shortener;

use crate::forward::{FileItem, Forwarder, Frame};
use crate::route::{Route, Verb};

macro_rules! method {
    (unary, $schema:ident, $method:ident, $route:expr) => {
        async fn $method(
            &self,
            _db: &crate::$schema::Cratestack,
            ctx: &CratestackContext,
            args: crate::$schema::procedures::$method::Args,
            _authorized: crate::$schema::procedures::$method::Authorized,
        ) -> Result<crate::$schema::procedures::$method::Output, CratestackError> {
            const ROUTE: Route = $route;
            // boxed: the forwarder's future is large in a debug build, and the generated dispatch holds one of these for
            // every procedure of the schema, so each new procedure grew the stack of every call (system e2e overflowed)
            Box::pin(self.forwarder.unary(&ROUTE, ctx, &args)).await
        }
    };
    (upload, $schema:ident, $method:ident, $route:expr) => {
        async fn $method(
            &self,
            _db: &crate::$schema::Cratestack,
            ctx: &CratestackContext,
            mut args: crate::$schema::procedures::$method::Args,
            _authorized: crate::$schema::procedures::$method::Authorized,
        ) -> Result<crate::$schema::procedures::$method::Output, CratestackError> {
            const ROUTE: Route = $route;
            // the file is the body of the request, never a member of a JSON value
            let data = std::mem::take(&mut args.data);
            Box::pin(self.forwarder.upload(&ROUTE, ctx, &args, data)).await
        }
    };
    (file, $schema:ident, $method:ident, $route:expr) => {
        fn $method(
            &self,
            _db: &crate::$schema::Cratestack,
            ctx: &CratestackContext,
            args: crate::$schema::procedures::$method::Args,
            _authorized: crate::$schema::procedures::$method::Authorized,
        ) -> impl Stream<Item = Result<crate::$schema::procedures::$method::Item, CratestackError>>
        + Send {
            const ROUTE: Route = $route;
            self.forwarder
                .file(&ROUTE, ctx, &args)
                .map(|item| item.map(file_frame_of))
        }
    };
    (stream, $schema:ident, $method:ident, $route:expr) => {
        fn $method(
            &self,
            _db: &crate::$schema::Cratestack,
            ctx: &CratestackContext,
            args: crate::$schema::procedures::$method::Args,
            _authorized: crate::$schema::procedures::$method::Authorized,
        ) -> impl Stream<Item = Result<crate::$schema::procedures::$method::Item, CratestackError>>
        + Send {
            const ROUTE: Route = $route;
            self.forwarder
                .frames(&ROUTE, ctx, &args)
                .map(|frame| frame.map(frame_of))
        }
    };
    (live, $schema:ident, $method:ident, $route:expr) => {
        fn $method(
            &self,
            _db: &crate::$schema::Cratestack,
            ctx: &CratestackContext,
            args: crate::$schema::procedures::$method::Args,
            _authorized: crate::$schema::procedures::$method::Authorized,
        ) -> impl Stream<Item = Result<crate::$schema::procedures::$method::Item, CratestackError>>
        + Send {
            const ROUTE: Route = $route;
            let mut shortener = crate::auth::short_pieces(ctx).then(Shortener::new);
            self.forwarder
                .frames(&ROUTE, ctx, &args)
                .map(move |frame| frame.map(|frame| frame_of(frame.shortened(&mut shortener))))
        }
    };
}

/// Writes a registry for `$schema` (a module that holds the generated schema), the table of its
/// routes, and the conversion of a [`Frame`] to the schema's `AguiFrame`.
macro_rules! procedures {
    (
        $registry:ident, $table:ident, $schema:ident;
        $( $kind:ident $method:ident = $name:literal $verb:ident $path:literal
           query [$($query:literal),*] headers [$($arg:literal => $header:literal),*] body $body:literal; )*
    ) => {
        /// The routes of the schema, one per procedure, in the order of the table.
        pub const $table: &[Route] = &[
            $( Route {
                name: $name,
                verb: Verb::$verb,
                path: $path,
                query: &[$($query),*],
                headers: &[$(($arg, $header)),*],
                body: $body,
                stream: procedures!(@is_stream $kind),
                upload: procedures!(@is_upload $kind),
                file: procedures!(@is_file $kind),
            } ),*
        ];

        /// The `ProcedureRegistry` of the schema: every procedure forwards to the handlers.
        #[derive(Clone)]
        pub struct $registry {
            forwarder: Forwarder,
        }

        impl $registry {
            /// A registry that forwards to `forwarder`.
            #[must_use]
            pub fn new(forwarder: Forwarder) -> Self {
                $registry { forwarder }
            }
        }

        #[allow(dead_code)]
        fn frame_of(frame: Frame) -> crate::$schema::AguiFrame {
            match frame {
                Frame::Event { id, event } => crate::$schema::AguiFrame {
                    kind: crate::$schema::AguiFrameKind::event,
                    id,
                    seq: None,
                    event: Some(cratestack::Json(crate::forward::json_value(event))),
                },
                Frame::Cursor(seq) => crate::$schema::AguiFrame {
                    kind: crate::$schema::AguiFrameKind::cursor,
                    id: None,
                    seq: Some(seq),
                    event: None,
                },
                Frame::Keepalive => crate::$schema::AguiFrame {
                    kind: crate::$schema::AguiFrameKind::keepalive,
                    id: None,
                    seq: None,
                    event: None,
                },
            }
        }

        #[allow(dead_code)]
        fn file_frame_of(item: FileItem) -> crate::$schema::FileFrame {
            use crate::$schema::FileFrameKind;
            let empty = crate::$schema::FileFrame {
                kind: FileFrameKind::data,
                mediaType: None,
                contentDisposition: None,
                cacheControl: None,
                etag: None,
                size: None,
                location: None,
                data: None,
            };
            match item {
                FileItem::Head {
                    media_type,
                    content_disposition,
                    cache_control,
                    etag,
                    size,
                } => crate::$schema::FileFrame {
                    kind: FileFrameKind::head,
                    mediaType: media_type,
                    contentDisposition: content_disposition,
                    cacheControl: cache_control,
                    etag,
                    size: size.and_then(|size| i64::try_from(size).ok()),
                    ..empty
                },
                FileItem::Data(piece) => crate::$schema::FileFrame {
                    data: Some(piece.to_vec()),
                    ..empty
                },
                FileItem::Redirect {
                    location,
                    cache_control,
                } => crate::$schema::FileFrame {
                    kind: FileFrameKind::redirect,
                    location: Some(location),
                    cacheControl: cache_control,
                    ..empty
                },
            }
        }

        impl crate::$schema::procedures::ProcedureRegistry for $registry {
            $( method!($kind, $schema, $method, Route {
                name: $name,
                verb: Verb::$verb,
                path: $path,
                query: &[$($query),*],
                headers: &[$(($arg, $header)),*],
                body: $body,
                stream: procedures!(@is_stream $kind),
                upload: procedures!(@is_upload $kind),
                file: procedures!(@is_file $kind),
            }); )*
        }
    };
    (@is_stream unary) => { false };
    (@is_stream stream) => { true };
    (@is_stream live) => { true };
    (@is_stream upload) => { false };
    (@is_stream file) => { false };
    (@is_upload upload) => { true };
    (@is_upload unary) => { false };
    (@is_upload live) => { false };
    (@is_upload stream) => { false };
    (@is_upload file) => { false };
    (@is_file file) => { true };
    (@is_file unary) => { false };
    (@is_file live) => { false };
    (@is_file stream) => { false };
    (@is_file upload) => { false };
}

/// The routes of the `conversation` module of `chat.cstack` (`schema/modules/conversation.cstack`): behind the identity layer.
pub mod conversation_table {
    use super::*;

    procedures! {
        ConversationProcedures, CONVERSATION, conversation;
        live run_agent = "runAgent" Post "/agui/agents/{agentId}" query [] headers ["promptUserSignature" => "Prompt-User-Signature"] body true;
        live connect_thread = "connectThread" Get "/agui/threads/{threadId}/connect" query ["mode"] headers ["lastEventId" => "Last-Event-ID", "deviceId" => "X-Vymalo-Device"] body false;
        stream connect_shared_thread = "connectSharedThread" Get "/agui/shared/{token}/connect" query ["mode"] headers ["lastEventId" => "Last-Event-ID"] body false;
        unary get_thread_history = "getThreadHistory" Get "/agui/threads/{threadId}/history" query ["before", "limit", "since", "after"] headers [] body false;
        unary get_shared_thread_history = "getSharedThreadHistory" Get "/agui/shared/{token}/history" query ["before", "limit", "since", "after"] headers [] body false;
        unary get_agent_capabilities = "getAgentCapabilities" Get "/agui/agents/{agentId}/capabilities" query [] headers [] body false;
        unary list_prompts = "listPrompts" Get "/api/prompts" query ["scope", "cursor"] headers [] body false;
        unary create_prompt = "createPrompt" Post "/api/prompts" query [] headers [] body true;
        unary get_prompt = "getPrompt" Get "/api/prompts/{promptId}" query [] headers [] body false;
        unary update_prompt = "updatePrompt" Patch "/api/prompts/{promptId}" query [] headers [] body true;
        unary delete_prompt = "deletePrompt" Delete "/api/prompts/{promptId}" query ["revision"] headers [] body false;
        unary render_prompt = "renderPrompt" Post "/api/prompts/{promptId}/render" query [] headers [] body true;
        unary create_comment = "createComment" Post "/api/threads/{threadId}/comments" query [] headers [] body true;
        unary list_comments = "listComments" Get "/api/threads/{threadId}/comments" query ["cursor", "state"] headers [] body false;
        unary resolve_comment = "resolveComment" Post "/api/threads/{threadId}/comments/{commentId}/resolve" query [] headers [] body true;
        unary delete_comment = "deleteComment" Delete "/api/threads/{threadId}/comments/{commentId}" query [] headers [] body false;
        unary pin_message = "pinMessage" Post "/api/threads/{threadId}/pins/{messageId}" query [] headers [] body true;
        unary list_pins = "listPins" Get "/api/threads/{threadId}/pins" query [] headers [] body false;
        unary rate_answer = "rateAnswer" Put "/api/threads/{threadId}/ratings/{messageId}" query [] headers [] body true;
        unary list_answer_ratings = "listAnswerRatings" Get "/api/threads/{threadId}/ratings" query [] headers [] body false;
        unary report_answer = "reportAnswer" Post "/api/answer-reports" query [] headers [] body true;
        unary answer_approval = "answerApproval" Post "/api/threads/{threadId}/approvals/{callId}" query [] headers [] body true;
        unary list_pending_approvals = "listPendingApprovals" Get "/api/threads/{threadId}/approvals" query [] headers [] body false;
        unary list_threads = "listThreads" Get "/api/threads" query ["limit", "before", "branches", "order", "archived"] headers [] body false;
        unary list_thread_changes = "listThreadChanges" Get "/api/thread-changes" query ["cursor", "limit", "branches"] headers [] body false;
        unary check_removed_threads = "checkRemovedThreads" Post "/api/thread-changes/removed" query [] headers [] body true;
        unary list_hook_threads = "listHookThreads" Get "/api/hook-threads" query ["limit", "before"] headers [] body false;
        unary open_main_thread = "openMainThread" Post "/api/agents/{agentId}/main-thread" query [] headers [] body false;
        unary get_thread = "getThread" Get "/api/threads/{threadId}" query [] headers [] body false;
        unary patch_thread = "patchThread" Patch "/api/threads/{threadId}" query [] headers [] body true;
        unary delete_thread = "deleteThread" Delete "/api/threads/{threadId}" query [] headers [] body false;
        unary arrange_thread = "arrangeThread" Patch "/api/threads/{threadId}/rail" query [] headers [] body true;
        unary put_thread_tools = "putThreadTools" Put "/api/threads/{threadId}/tools" query [] headers [] body true;
        unary cancel_thread = "cancelThread" Post "/api/threads/{threadId}/cancel" query [] headers [] body false;
        unary go_on_in_account = "goOnInAccount" Post "/api/account/go-on" query [] headers [] body false;
        unary close_child_session = "closeChildSession" Post "/api/threads/{threadId}/session/close" query [] headers [] body true;
        unary start_child_session = "startChildSession" Post "/api/threads/{threadId}/sessions" query [] headers ["promptUserSignature" => "Prompt-User-Signature"] body true;
        unary fork_thread = "forkThread" Post "/api/threads/{threadId}/fork" query [] headers ["promptUserSignature" => "Prompt-User-Signature"] body true;
        unary list_branches = "listBranches" Get "/api/threads/{threadId}/branches" query [] headers [] body false;
        unary search_threads = "searchThreads" Post "/api/search/threads" query [] headers [] body true;
    }
}

/// The routes of the `collab` module of `chat.cstack` (`schema/modules/collab.cstack`): behind the identity layer.
pub mod collab_table {
    use super::*;

    procedures! {
        CollabProcedures, COLLAB, collab;
        unary share_thread = "shareThread" Put "/api/threads/{threadId}/share" query [] headers [] body true;
        unary unshare_thread = "unshareThread" Delete "/api/threads/{threadId}/share" query [] headers [] body false;
        unary rotate_thread_share = "rotateThreadShare" Post "/api/threads/{threadId}/share/rotate" query [] headers [] body false;
        unary get_account_sharing = "getAccountSharing" Get "/api/account/sharing" query [] headers [] body false;
        unary set_account_sharing = "setAccountSharing" Put "/api/account/sharing" query [] headers [] body true;
        unary get_shared_thread = "getSharedThread" Get "/api/shared/{token}" query [] headers [] body false;
        unary list_teams = "listTeams" Get "/api/teams" query ["cursor"] headers [] body false;
        unary create_team = "createTeam" Post "/api/teams" query [] headers [] body true;
        unary get_team = "getTeam" Get "/api/teams/{teamId}" query [] headers [] body false;
        unary replace_team = "replaceTeam" Put "/api/teams/{teamId}" query [] headers [] body true;
        unary delete_team = "deleteTeam" Delete "/api/teams/{teamId}" query ["revision"] headers [] body false;
        unary decide_handoff = "decideHandoff" Post "/api/threads/{threadId}/handoffs/{proposal}" query [] headers [] body true;
        unary add_team_member = "addTeamMember" Post "/api/threads/{threadId}/members" query [] headers [] body true;
        unary remove_team_member = "removeTeamMember" Delete "/api/threads/{threadId}/members/{name}" query [] headers [] body false;
        unary decide_checkpoint = "decideCheckpoint" Post "/api/threads/{threadId}/checkpoints/{checkpoint}" query [] headers [] body true;
        unary list_my_devices = "listMyDevices" Get "/api/me/devices" query [] headers [] body false;
        unary register_device = "registerDevice" Post "/api/me/devices" query [] headers [] body true;
        unary delete_device = "deleteDevice" Delete "/api/me/devices/{deviceId}" query [] headers [] body false;
        unary send_test_push = "sendTestPush" Post "/api/me/devices/{deviceId}/test" query [] headers [] body false;
        unary get_notification_settings = "getNotificationSettings" Get "/api/me/notification-settings" query [] headers [] body false;
        unary put_notification_settings = "putNotificationSettings" Put "/api/me/notification-settings" query [] headers [] body true;
        unary get_notification = "getNotification" Get "/api/me/notifications/{notificationId}" query [] headers [] body false;
        unary get_thread_notifications = "getThreadNotifications" Get "/api/threads/{threadId}/notifications" query [] headers [] body false;
        unary put_thread_notifications = "putThreadNotifications" Put "/api/threads/{threadId}/notifications" query [] headers [] body true;
        file export_thread = "exportThread" Get "/api/threads/{threadId}/export" query [] headers ["webRevision" => "X-Web-Revision"] body false;
        unary list_thread_artifacts = "listThreadArtifacts" Get "/api/threads/{threadId}/artifacts" query [] headers [] body false;
        file read_artifact = "readArtifact" Get "/api/threads/{threadId}/artifacts/{sha256}" query ["download"] headers [] body false;
        file read_shared_artifact = "readSharedArtifact" Get "/api/shared/{token}/artifacts/{sha256}" query ["download"] headers [] body false;
        upload upload_attachment = "uploadAttachment" Post "/api/threads/{threadId}/attachments" query [] headers [] body false;
        upload import_thread = "importThread" Post "/api/thread-imports" query ["agentId", "title"] headers [] body false;
        upload upload_file = "uploadFile" Post "/api/files/{threadId}" query [] headers [] body false;
        unary join_file = "joinFile" Post "/api/files/{threadId}/join" query [] headers [] body true;
        file read_file = "readFile" Get "/api/files/{threadId}/{sha256}" query [] headers [] body false;
        unary delete_file = "deleteFile" Delete "/api/files/{threadId}/{sha256}" query [] headers [] body false;
        unary delete_thread_files = "deleteThreadFiles" Delete "/api/files/{threadId}" query [] headers [] body false;
        unary assign_profile = "assignProfile" Post "/api/admin/limit-profiles/assign" query [] headers [] body true;
        unary unassign_profile = "unassignProfile" Post "/api/admin/limit-profiles/unassign" query [] headers [] body true;
        unary list_profile_assignments = "listProfileAssignments" Get "/api/admin/limit-profiles" query [] headers [] body false;
    }
}

/// The routes of the `agents` module of `chat.cstack` (`schema/modules/agents.cstack`): behind the identity layer.
pub mod agents_table {
    use super::*;

    procedures! {
        AgentsProcedures, AGENTS, agents;
        unary list_agents = "listAgents" Get "/api/agents" query [] headers [] body false;
        unary get_registry = "getRegistry" Get "/api/registry" query [] headers [] body false;
        unary list_schedules = "listSchedules" Get "/api/schedules" query ["agent"] headers [] body false;
        unary create_schedule = "createSchedule" Post "/api/schedules" query [] headers [] body true;
        unary get_schedule = "getSchedule" Get "/api/schedules/{scheduleId}" query [] headers [] body false;
        unary delete_schedule = "deleteSchedule" Delete "/api/schedules/{scheduleId}" query [] headers [] body false;
        unary list_my_cloud_agents = "listMyCloudAgents" Get "/api/cloud-agents" query [] headers [] body false;
        unary get_cloud_agent_offer = "getCloudAgentOffer" Get "/api/cloud-agents/offer" query [] headers [] body false;
        unary create_cloud_agent = "createCloudAgent" Post "/api/cloud-agents" query [] headers [] body true;
        unary update_cloud_agent = "updateCloudAgent" Put "/api/cloud-agents/{id}" query [] headers [] body true;
        unary delete_cloud_agent = "deleteCloudAgent" Delete "/api/cloud-agents/{id}" query [] headers [] body false;
        unary wake_cloud_agent = "wakeCloudAgent" Post "/api/cloud-agents/{id}/wake" query [] headers [] body false;
        unary get_cloud_agent_github = "getCloudAgentGithub" Get "/api/cloud-agents/{id}/github" query [] headers [] body false;
        unary start_cloud_agent_github = "startCloudAgentGithub" Post "/api/cloud-agents/{id}/github" query [] headers [] body true;
        unary complete_cloud_agent_github = "completeCloudAgentGithub" Post "/api/cloud-agents/{id}/github/complete" query [] headers [] body true;
        unary delete_cloud_agent_github = "deleteCloudAgentGithub" Delete "/api/cloud-agents/{id}/github" query [] headers [] body false;
        unary get_cloud_agent_access = "getCloudAgentAccess" Get "/api/cloud-agents/{id}/access" query [] headers [] body false;
        unary list_shared_cloud_agents = "listSharedCloudAgents" Get "/api/shared-cloud-agents" query [] headers [] body false;
        unary accept_cloud_agent_invitation = "acceptCloudAgentInvitation" Post "/api/shared-cloud-agents" query [] headers [] body true;
        unary list_cloud_agent_invitations = "listCloudAgentInvitations" Get "/api/cloud-agents/{id}/invitations" query [] headers [] body false;
        unary get_cloud_agent_sharing = "getCloudAgentSharing" Get "/api/cloud-agents/{id}/sharing" query [] headers [] body false;
        unary share_cloud_agent = "shareCloudAgent" Put "/api/cloud-agents/{id}/sharing" query [] headers [] body true;
        unary create_cloud_agent_invitation = "createCloudAgentInvitation" Post "/api/cloud-agents/{id}/invitations" query [] headers [] body true;
        unary revoke_cloud_agent_invitation = "revokeCloudAgentInvitation" Delete "/api/cloud-agents/{id}/invitations/{invitationId}" query [] headers [] body false;
        unary list_my_skills = "listMySkills" Get "/api/my-skills" query ["query", "limit", "offset"] headers [] body false;
        unary get_my_skill = "getMySkill" Get "/api/my-skills/{id}" query [] headers [] body false;
        unary create_my_skill = "createMySkill" Post "/api/my-skills" query [] headers [] body true;
        unary update_my_skill = "updateMySkill" Put "/api/my-skills/{id}" query [] headers [] body true;
        unary delete_my_skill = "deleteMySkill" Delete "/api/my-skills/{id}" query ["revision"] headers [] body false;
        unary list_skill_marketplace = "listSkillMarketplace" Get "/api/skill-marketplace" query ["query", "limit", "offset"] headers [] body false;
        unary get_skill_marketplace_item = "getSkillMarketplaceItem" Get "/api/skill-marketplace/{id}" query [] headers [] body false;
        unary list_tool_servers = "listToolServers" Get "/api/tool-servers" query [] headers [] body false;
        unary list_user_tool_servers = "listUserToolServers" Get "/api/user-tool-servers" query [] headers [] body false;
        unary create_user_tool_server = "createUserToolServer" Post "/api/user-tool-servers" query [] headers [] body true;
        unary update_user_tool_server = "updateUserToolServer" Patch "/api/user-tool-servers/{serverId}" query [] headers [] body true;
        unary delete_user_tool_server = "deleteUserToolServer" Delete "/api/user-tool-servers/{serverId}" query ["revision"] headers [] body false;
        unary list_user_tool_server_tools = "listUserToolServerTools" Get "/api/user-tool-servers/{serverId}/tools" query [] headers [] body false;
        unary authorize_user_tool_server = "authorizeUserToolServer" Post "/api/user-tool-servers/{serverId}/authorize" query [] headers [] body false;
    }
}

/// The routes of the `identity` module of `chat.cstack` (`schema/modules/identity.cstack`): behind the identity layer.
pub mod identity_table {
    use super::*;

    procedures! {
        IdentityProcedures, IDENTITY, identity;
        unary get_me = "getMe" Get "/api/me" query [] headers [] body false;
        unary get_my_usage = "getMyUsage" Get "/api/me/usage" query ["month"] headers [] body false;
        unary get_my_usage_breakdown = "getMyUsageBreakdown" Get "/api/me/usage/breakdown" query ["month", "by", "limit"] headers [] body false;
        unary get_config = "getConfig" Get "/api/config" query [] headers [] body false;
        unary delete_account = "deleteAccount" Delete "/api/accounts/{account}" query ["confirm"] headers [] body false;
        unary list_my_model_key_providers = "listMyModelKeyProviders" Get "/api/me/model-keys" query [] headers [] body false;
        unary set_my_model_key = "setMyModelKey" Put "/api/me/model-keys/{provider}" query [] headers [] body true;
        unary delete_my_model_key = "deleteMyModelKey" Delete "/api/me/model-keys/{provider}" query [] headers [] body false;
        unary set_my_model_key_cap = "setMyModelKeyCap" Put "/api/me/model-keys/{provider}/cap" query [] headers [] body true;
        unary list_key_pledges = "listKeyPledges" Get "/api/me/key-pledges" query [] headers [] body false;
        unary put_key_pledge = "putKeyPledge" Put "/api/me/key-pledges/{keyId}" query [] headers [] body true;
        unary list_my_links = "listMyLinks" Get "/api/me/links" query [] headers [] body false;
        unary start_github_link = "startGithubLink" Post "/api/me/links/github" query [] headers [] body true;
        unary complete_github_link = "completeGithubLink" Post "/api/me/links/github/complete" query [] headers [] body true;
        unary delete_github_link = "deleteGithubLink" Delete "/api/me/links/github" query ["force"] headers [] body false;
        unary list_my_api_keys = "listMyApiKeys" Get "/api/me/api-keys" query [] headers [] body false;
        unary create_api_key = "createApiKey" Post "/api/me/api-keys" query [] headers [] body true;
        unary revoke_api_key = "revokeApiKey" Delete "/api/me/api-keys/{keyId}" query [] headers [] body false;
        unary create_invitation = "createInvitation" Post "/api/admin/invitations" query [] headers [] body true;
        unary list_invitations = "listInvitations" Get "/api/admin/invitations" query [] headers [] body false;
        unary revoke_invitation = "revokeInvitation" Delete "/api/admin/invitations/{invitationId}" query [] headers [] body false;
        unary redeem_invitation = "redeemInvitation" Post "/api/me/invitation" query [] headers [] body true;
        unary block_person = "blockPerson" Post "/api/admin/blocks" query [] headers [] body true;
        unary unblock_person = "unblockPerson" Post "/api/admin/blocks/lift" query [] headers [] body true;
        unary list_blocks = "listBlocks" Get "/api/admin/blocks" query [] headers [] body false;
        unary list_safety_stops = "listSafetyStops" Get "/api/admin/safety-stops" query [] headers [] body false;
        unary list_my_memories = "listMyMemories" Get "/api/me/memories" query ["limit", "offset"] headers [] body false;
        unary create_my_memory = "createMyMemory" Post "/api/me/memories" query [] headers [] body true;
        unary edit_my_memory = "editMyMemory" Patch "/api/me/memories/{memoryId}" query [] headers [] body true;
        unary delete_my_memory = "deleteMyMemory" Delete "/api/me/memories/{memoryId}" query [] headers [] body false;
        unary get_my_memory_settings = "getMyMemorySettings" Get "/api/me/memory-settings" query [] headers [] body false;
        unary put_my_memory_settings = "putMyMemorySettings" Put "/api/me/memory-settings" query [] headers [] body true;
        unary list_my_lesson_places = "listMyLessonPlaces" Get "/api/me/lesson-places" query [] headers [] body false;
        unary list_my_lessons = "listMyLessons" Get "/api/me/lessons" query ["place", "placeId", "search", "cursor", "limit"] headers [] body false;
        unary forget_my_lesson = "forgetMyLesson" Delete "/api/me/lessons/{lessonId}" query ["place", "placeId"] headers [] body false;
        unary forget_my_lessons = "forgetMyLessons" Delete "/api/me/lessons" query ["place", "placeId"] headers [] body false;
        unary get_my_learning = "getMyLearning" Get "/api/me/learning" query [] headers [] body false;
        unary put_my_learning = "putMyLearning" Put "/api/me/learning" query [] headers [] body true;
        unary put_thread_memory = "putThreadMemory" Put "/api/threads/{threadId}/memory" query [] headers [] body true;
    }
}

/// The routes of the `projects` module of `chat.cstack` (`schema/modules/projects.cstack`): behind the identity layer.
pub mod projects_table {
    use super::*;

    procedures! {
        ProjectsProcedures, PROJECTS, projects;
        unary list_projects = "listProjects" Get "/api/projects" query [] headers [] body false;
        unary create_project = "createProject" Post "/api/projects" query [] headers [] body true;
        unary enter_account_projects = "enterAccountProjects" Post "/api/projects/enter" query [] headers [] body true;
        unary share_project = "shareProject" Put "/api/projects/{projectId}/share" query [] headers [] body true;
        unary get_project = "getProject" Get "/api/projects/{projectId}" query [] headers [] body false;
        unary update_project = "updateProject" Patch "/api/projects/{projectId}" query [] headers [] body true;
        unary delete_project = "deleteProject" Delete "/api/projects/{projectId}" query ["confirm"] headers [] body false;
        unary get_project_access = "getProjectAccess" Get "/api/projects/{projectId}/access" query ["threadId"] headers [] body false;
        unary list_project_people = "listProjectPeople" Get "/api/projects/{projectId}/people" query [] headers [] body false;
        unary set_project_role = "setProjectRole" Put "/api/projects/{projectId}/people/{personId}/role" query [] headers [] body true;
        unary remove_project_person = "removeProjectPerson" Delete "/api/projects/{projectId}/people/{personId}" query [] headers [] body false;
        unary list_project_invitations = "listProjectInvitations" Get "/api/projects/{projectId}/invitations" query [] headers [] body false;
        unary create_project_invitation = "createProjectInvitation" Post "/api/projects/{projectId}/invitations" query [] headers [] body true;
        unary revoke_project_invitation = "revokeProjectInvitation" Delete "/api/projects/{projectId}/invitations/{invitationId}" query [] headers [] body false;
        unary preview_project_invitation = "previewProjectInvitation" Post "/api/project-invitations/preview" query [] headers [] body true;
        unary accept_project_invitation = "acceptProjectInvitation" Post "/api/project-invitations" query [] headers [] body true;
        unary get_project_pledge = "getProjectPledge" Get "/api/projects/{projectId}/pledge" query [] headers [] body false;
        unary put_project_pledge = "putProjectPledge" Put "/api/projects/{projectId}/pledge" query [] headers [] body true;
        unary get_project_usage = "getProjectUsage" Get "/api/projects/{projectId}/usage" query ["month"] headers [] body false;
        unary offer_project = "offerProject" Post "/api/projects/{projectId}/offer" query [] headers [] body true;
        unary withdraw_project_offer = "withdrawProjectOffer" Delete "/api/projects/{projectId}/offer" query [] headers [] body false;
        unary answer_project_offer = "answerProjectOffer" Post "/api/projects/{projectId}/offer/answer" query [] headers [] body true;
        unary list_project_threads = "listProjectThreads" Get "/api/projects/{projectId}/threads" query ["readers", "cursor", "limit"] headers [] body false;
        unary create_project_thread = "createProjectThread" Post "/api/projects/{projectId}/threads" query [] headers [] body true;
        unary copy_thread_to_project = "copyThreadToProject" Post "/api/projects/{projectId}/threads/copy" query [] headers [] body true;
        unary open_project_line = "openProjectLine" Post "/api/projects/{projectId}/line" query [] headers [] body false;
        unary list_project_proposals = "listProjectProposals" Get "/api/projects/{projectId}/proposals" query [] headers [] body false;
        unary close_project_proposal = "closeProjectProposal" Post "/api/projects/{projectId}/proposals/{proposalId}/close" query [] headers [] body true;
        unary list_project_agents = "listProjectAgents" Get "/api/projects/{projectId}/agents" query [] headers [] body false;
        unary add_project_agent = "addProjectAgent" Post "/api/projects/{projectId}/agents" query [] headers [] body true;
        unary remove_project_agent = "removeProjectAgent" Delete "/api/projects/{projectId}/agents/{agentId}" query [] headers [] body false;
        unary list_tasks = "listTasks" Get "/api/tasks" query [] headers [] body false;
        unary create_task = "createTask" Post "/api/tasks" query [] headers [] body true;
        unary get_task = "getTask" Get "/api/tasks/{taskId}" query [] headers [] body false;
        unary update_task = "updateTask" Put "/api/tasks/{taskId}" query [] headers [] body true;
        unary delete_task = "deleteTask" Delete "/api/tasks/{taskId}" query [] headers [] body false;
        unary run_task = "runTask" Post "/api/tasks/{taskId}/run" query [] headers [] body false;
        unary offer_user_tools = "offerUserTools" Get "/api/user-tools" query [] headers [] body false;
        unary prepare_user_tools = "prepareUserTools" Post "/api/user-tools/prepare" query [] headers [] body false;
        unary call_user_tool = "callUserTool" Post "/api/user-tools/call" query [] headers [] body true;
    }
}

/// The routes of the `files` module of `chat.cstack` (`schema/modules/files.cstack`): behind the identity layer.
pub mod files_table {
    use super::*;

    procedures! {
        FilesProcedures, FILES, files;
        unary list_my_files = "listMyFiles" Get "/api/me/files" query ["query", "cursor", "limit"] headers [] body false;
        unary delete_my_file = "deleteMyFile" Delete "/api/me/files/{sha256}" query [] headers [] body false;
        unary replace_my_file = "replaceMyFile" Post "/api/me/files/{sha256}/replace" query [] headers [] body true;
    }
}

/// How many procedures `chat.cstack` has: the sum of its six modules.
const CHAT_LEN: usize = conversation_table::CONVERSATION.len()
    + collab_table::COLLAB.len()
    + agents_table::AGENTS.len()
    + identity_table::IDENTITY.len()
    + projects_table::PROJECTS.len()
    + files_table::FILES.len();

/// The routes of the six modules, one after the other.
const fn chat_routes() -> [Route; CHAT_LEN] {
    let modules: [&[Route]; 6] = [
        conversation_table::CONVERSATION,
        collab_table::COLLAB,
        agents_table::AGENTS,
        identity_table::IDENTITY,
        projects_table::PROJECTS,
        files_table::FILES,
    ];
    let mut out = [modules[0][0]; CHAT_LEN];
    let mut written = 0;
    let mut module = 0;
    while module < modules.len() {
        let mut row = 0;
        while row < modules[module].len() {
            out[written] = modules[module][row];
            written += 1;
            row += 1;
        }
        module += 1;
    }
    out
}

const CHAT_ROUTES: [Route; CHAT_LEN] = chat_routes();

/// The routes of `chat.cstack`, which the six modules add up to: one per procedure, behind the identity layer.
pub const CHAT: &[Route] = &CHAT_ROUTES;

/// The module of `chat.cstack` that serves a procedure (ADR 0125, amended 2026-12-19).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Module {
    /// Threads, the AG-UI binding, prompts, approvals, comments and answer reports.
    Conversation,
    /// Teams, sharing, files, devices and limit profiles.
    Collab,
    /// Agents, tool servers, cloud agents and schedules.
    Agents,
    /// The caller, accounts, sign-up, blocks, API keys, links, memories and model keys.
    Identity,
    /// Shared projects: their people, chats, agents and pledge.
    Projects,
    /// All the files a person uploaded, whatever the chat.
    Files,
}

impl Module {
    /// Every module, in the order of [`Module::routes`].
    pub const ALL: [Module; 6] = [
        Module::Conversation,
        Module::Collab,
        Module::Agents,
        Module::Identity,
        Module::Projects,
        Module::Files,
    ];

    /// The module's name, as its schema file is named (`schema/modules/<name>.cstack`).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Module::Conversation => "conversation",
            Module::Collab => "collab",
            Module::Agents => "agents",
            Module::Identity => "identity",
            Module::Projects => "projects",
            Module::Files => "files",
        }
    }

    /// The routes of the module's procedures.
    #[must_use]
    pub const fn routes(self) -> &'static [Route] {
        match self {
            Module::Conversation => conversation_table::CONVERSATION,
            Module::Collab => collab_table::COLLAB,
            Module::Agents => agents_table::AGENTS,
            Module::Identity => identity_table::IDENTITY,
            Module::Projects => projects_table::PROJECTS,
            Module::Files => files_table::FILES,
        }
    }

    /// The module that serves an op id (`procedure.getThread`), or `None` for a name no module holds.
    #[must_use]
    pub fn of_op(op_id: &str) -> Option<Module> {
        let name = op_id.strip_prefix("procedure.")?;
        Module::ALL
            .into_iter()
            .find(|module| module.routes().iter().any(|route| route.name == name))
    }
}

/// The routes of `public.cstack`: no identity.
pub mod public_table {
    use super::*;

    procedures! {
        PublicProcedures, PUBLIC, public;
        unary get_public_auth = "getPublicAuth" Get "/api/public/auth" query [] headers [] body false;
        unary get_public_shared_thread = "getPublicSharedThread" Get "/api/public/shared/{token}" query [] headers [] body false;
        unary get_public_shared_thread_history = "getPublicSharedThreadHistory" Get "/agui/public/shared/{token}/history" query ["before", "limit", "since", "after"] headers [] body false;
        file read_public_shared_artifact = "readPublicSharedArtifact" Get "/api/public/shared/{token}/artifacts/{sha256}" query ["download"] headers [] body false;
        stream connect_public_shared_thread = "connectPublicSharedThread" Get "/agui/public/shared/{token}/connect" query ["mode"] headers ["lastEventId" => "Last-Event-ID"] body false;
    }
}
