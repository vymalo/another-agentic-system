//! Conformance testkit (ADR 0009): every [`ThreadStore`](crate::ThreadStore),
//! [`Wakeup`](crate::Wakeup), [`AgentClient`](crate::AgentClient), [`ChatModel`](crate::ChatModel),
//! [`AgentRegistry`](crate::AgentRegistry), [`Authenticator`](crate::Authenticator),
//! [`SecretStore`](crate::SecretStore), [`VaultStore`](crate::VaultStore), [`UsageLedger`](crate::UsageLedger),
//! [`ThreadSearch`](crate::ThreadSearch),
//! [`UserToolServerStore`](crate::UserToolServerStore),
//! [`PendingAuthorizations`](crate::PendingAuthorizations), [`AccountLinks`](crate::AccountLinks),
//! [`TeamPresetStore`](crate::TeamPresetStore), [`TeamBindingStore`](crate::TeamBindingStore),
//! [`CommentStore`](crate::CommentStore), [`AnswerRatingStore`](crate::AnswerRatingStore),
//! [`MemoryNoteStore`](crate::MemoryNoteStore),
//! [`CredentialBroker`](crate::CredentialBroker), [`AgentProvisioner`](crate::AgentProvisioner) and
//! [`EntitlementSource`](crate::EntitlementSource) and
//! [`PlatformClientCertificates`](crate::PlatformClientCertificates) implementation must pass it.
//!
//! ```ignore
//! async fn make() -> Option<MyStore> { /* None skips, e.g. when a database URL is unset */ }
//! orch_ports::thread_store_conformance!(make);
//! ```
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

pub mod account_erase;
pub mod account_links;
pub mod account_sharing;
pub mod agent_client;
pub mod agent_copies;
pub mod agent_starts;
pub mod answer_ratings;
pub mod api_keys;
pub mod artifact_store;
pub mod authenticator;
pub mod bearer;
pub mod blocks;
pub mod chat_documents;
pub mod chat_model;
pub mod cloud_agent_sharing;
pub mod cloud_agent_store;
pub mod cloud_agents;
pub mod comments;
pub mod credential_broker;
pub mod entitlement;
pub mod key_payer;
pub mod key_pledges;
pub mod key_prover;
pub mod memory_notes;
pub mod meters;
pub mod model_forwarder;
pub mod model_keys;
pub mod notifications;
pub mod pending_authorizations;
pub mod person_files;
pub mod person_roles;
pub mod platform_client_certificates;
pub mod profiles;
pub mod project_documents;
pub mod project_payer;
pub mod project_store;
pub mod prompt_store;
pub mod provisioner;
pub mod rate_limit;
pub mod registry;
pub mod run_leases;
pub mod schedules;
pub mod secret_store;
pub mod signup;
pub mod signup_proofs;
pub mod skill_library;
pub mod team_bindings;
pub mod teams;
pub mod thread_search;
pub mod thread_store;
pub mod tool_server;
pub mod usage_ledger;
pub mod user_tool_server_store;
pub mod vault_store;
pub mod wakeup;

/// Generates one `#[tokio::test]` per `ThreadStore` conformance case. `$make` is an
/// `async fn() -> Option<S>` returning a fresh, isolated store (`None` skips the suite).
/// The calling crate needs `tokio` (with `macros` and `rt`) as a dev-dependency.
#[macro_export]
macro_rules! thread_store_conformance {
    ($make:path) => {
        $crate::thread_store_conformance!(@cases $make;
            two_messages_at_once_one_passes a_person_under_the_limit_sees_no_change
            two_first_messages_at_once_one_passes a_first_message_under_the_limit_sees_no_change
            ping create_get_roundtrip event_data_roundtrip owner_isolation list_newest_first_before_limit
            commit_contiguous_seq version_conflict_writes_nothing duplicate_key_writes_nothing
            a_recorded_key_is_seen_before_a_commit_and_only_in_its_thread
            concurrent_writers_keep_seq_contiguous list_events_after_limit
            list_events_of_kind_after_limit latest_events_newest_first
            messages_since_counts_the_owners_in_the_window
            count_threads_counts_the_owners_threads_and_no_others
            claim_once_and_concurrent_claimers lease_expiry_reclaim delegate_ordering_per_thread
            a_wait_is_refunded_and_a_retry_and_a_lapse_are_counted
            a_fair_claim_serves_the_person_with_fewer_jobs_running_first
            a_fair_claim_gives_one_person_every_slot a_fair_claim_interleaves_the_people
            a_fair_claim_counts_only_live_leases a_fair_claim_counts_running_rows_of_every_kind
            a_fair_claim_serves_cancel_rows_first
            a_cancel_row_takes_no_place_in_the_ranks_of_its_persons_rows
            a_fair_claim_keeps_the_per_thread_order
            fair_claimers_at_once_take_disjoint_rows_of_both_people
            a_fair_claim_is_not_blinded_by_a_long_queue
            a_fair_claim_takes_the_older_rows_among_equal_loads
            a_fair_claim_ranks_a_persons_rows_by_age_and_not_by_id
            a_fair_claim_does_not_rank_a_row_that_only_waited_before_newer_work
            a_fair_claim_keeps_the_place_of_a_row_whose_lease_lapsed
            a_fifo_claim_takes_the_oldest_rows_whoever_they_are_for
            retry_not_claimable_before_due complete_outcomes mark_sent_is_atomic
            a_context_names_its_thread_to_its_owners_alone
            the_binding_adopts_the_agents_context_once
            skip_unsent_delegates a_commit_can_skip_the_unsent_delegates_it_supersedes
            steer_rows_claim_beside_an_inflight_delegate
            a_requeued_steer_waits_behind_the_delegation_in_flight
            session_rows_ride_the_steer_lane_and_are_never_delegations
            unsent_steers_are_skipped_with_the_unsent_delegates
            release_leases outbox_stats binding_applied_with_commit
            stale_attempt_is_fenced commit_after_another_owner_reclaims_is_fenced
            commit_after_complete_is_fenced expired_unclaimed_lease_still_commits
            job_roundtrip job_tools_roundtrip job_is_written_with_the_state gate_events_roundtrip ui_catalog_roundtrip
            delegate_rows_keep_their_mentions steer_rows_keep_their_mentions
            outbox_rows_keep_their_parts
            ui_catalog_event_by_digest agent_step_roundtrip thread_titled_roundtrip
            title_rows_are_unordered_and_roundtrip thread_described_roundtrip
            notify_rows_are_enqueued_without_touching_the_thread
            thread_suggested_roundtrip run_limited_roundtrip
            a_fork_starts_with_the_description_it_is_given
            inbox_dedupes_by_source_and_key inbox_claims_are_leases_and_lapse
            inbox_claimers_never_share_a_row inbox_parks_and_rearms_in_one_commit
            inbox_park_finds_a_watch_that_appeared inbox_commit_is_fenced_and_marks_applied
            inbox_stale_lease_writes_nothing parked_rows_expire timer_is_claimed_only_when_due
            a_replayed_commit_arms_no_second_timer inbox_retry_complete_and_release
            create_thread_arms_timers_and_watches watches_are_first_come
            inbox_counts_only_the_claims_that_failed
            finished_inbox_rows_older_than_the_age_go_and_the_rest_stay
            the_inbox_sweep_takes_one_batch_at_a_time
            inbox_sweepers_at_once_remove_each_row_once
            idle_watches_go_and_the_watches_of_a_live_job_stay
            file_age_sweep_marks_idle_threads_and_only_while_they_stand
            temporary_chats_keep_their_flag_and_are_offered_when_idle
            a_temporary_chat_is_in_no_listing
            a_hook_thread_is_in_no_listing_and_in_its_own
            a_hook_origin_is_kept_as_given
            thread_changes_tell_what_the_list_shows thread_changes_tell_what_went
            thread_changes_say_why_one_went
            thread_changes_keep_to_the_list thread_changes_come_in_pages
            thread_changes_start_again_from_an_unusable_cursor
            inbox_only_commit_finishes_the_row_and_leaves_the_thread_alone
            verify_rows_are_unordered_and_keep_their_task_on_the_row
            ask_rows_are_unordered_and_keep_their_task_on_the_row ask_events_roundtrip
            a_commit_can_finish_the_claimed_row_with_what_it_writes
            fork_copies_the_parents_log_up_to_the_cut
            a_fork_commits_its_own_events_and_outbox_after_the_copy a_fork_at_zero_copies_nothing
            a_fork_copies_no_words_of_the_persons_notes
            a_refused_fork_writes_nothing list_hides_edits_unless_asked fork_family_follows_edits
            a_shared_thread_is_found_by_its_nonce a_revoked_share_is_not_found
            a_reshared_thread_is_found_by_its_new_nonce_only a_fork_of_a_shared_thread_is_private
            a_new_thread_is_private a_nonce_belongs_to_one_thread a_refused_commit_writes_no_share
            a_new_thread_is_on_top_of_the_rail a_thread_is_placed_on_top_before_or_after_another
            a_block_moves_with_its_parent pin_and_unpin_go_to_the_top_of_their_sections
            archived_threads_are_listed_only_when_asked unarchiving_keeps_the_place
            eject_lands_after_the_former_block a_bad_anchor_or_a_nested_row_is_refused
            arranging_is_the_owners_alone rail_pages_never_split_a_block
            an_arrangement_that_changes_nothing_writes_nothing
            a_threads_default_pick_is_its_owners_and_goes_with_the_thread
            a_rank_that_would_pass_the_cap_re_spreads_the_list
            ties_of_rank_are_broken_by_newest_first
            a_thread_is_nested_under_a_top_level_thread_of_its_owner
            a_fork_can_be_made_nested_under_its_parent
            delete_removes_the_thread_and_everything_that_hangs_on_it
            delete_removes_the_timers_of_the_thread_whatever_their_status
            delete_takes_the_edits_with_the_thread_and_keeps_the_forks
            delete_that_misses_an_edit_is_a_conflict_and_deletes_nothing
            nested_children_take_the_place_of_a_deleted_parent
            nested_children_keep_the_section_of_a_deleted_parent
            delete_is_the_owners_alone_and_a_second_delete_is_not_found
            a_version_conflict_deletes_nothing
            purges_are_claimed_under_a_lease_and_finished
            a_forgotten_purge_owner_is_gone_from_their_rows_only
            redacted_events_keep_their_place_and_lose_their_words
            a_redaction_takes_the_finished_outbox_rows_of_its_thread
            the_unsettled_threads_of_projects_are_found_in_pages
            the_threads_an_account_stopped_are_found_in_pages
            purge_claimers_never_share_a_row
            a_child_thread_is_made_with_its_first_commit_and_says_whose_child_it_is
            a_session_has_one_child_and_a_second_open_writes_nothing
            a_child_is_one_per_parent_and_session_not_per_session_alone
            concurrent_opens_of_one_session_make_one_thread
            a_child_is_refused_a_foreign_parent_a_child_parent_and_no_parent
            only_open_child_thread_makes_a_child_and_a_fork_of_one_is_none
            child_threads_are_the_parents_children_oldest_first
            child_threads_lists_at_most_a_thousand
            children_are_nested_under_their_parent_in_the_rail
            deleting_a_parent_needs_its_children_named_and_takes_them
            a_child_is_deleted_alone_and_its_parent_stays
            a_delete_and_an_open_that_race_leave_no_orphan
            the_session_events_ledgers_and_observe_rows_round_trip
            a_commit_with_no_events_creates_a_thread
            the_skip_of_unsent_delegates_leaves_observe_rows
            the_skip_of_unsent_delegates_leaves_session_start_and_close_rows a_session_id_is_bounded
            an_answer_report_keeps_the_question_and_the_answer
            the_list_of_answer_reports_is_everybodys_in_pages_and_without_the_text
            one_answer_report_is_read_whole_until_its_ninety_days_are_over
            answer_reports_older_than_ninety_days_are_deleted_and_the_rest_stay
            erasing_a_person_deletes_their_answer_reports_only
            a_safety_stop_is_kept_once_and_listed_newest_first
            safety_stops_go_by_age_and_with_the_person
            a_main_thread_is_one_per_owner_and_agent only_open_main_thread_makes_a_main_thread
            concurrent_opens_of_a_main_thread_make_one
            the_newest_chat_with_an_agent_is_the_owners_and_no_github_run
            forks_and_helpers_of_a_main_thread_nest_under_it_and_are_not_main
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test]
            async fn $case() {
                match $make().await {
                    Some(store) => $crate::testkit::thread_store::$case(store).await,
                    None => eprintln!("skipped: no store available (ORCH_TEST_DATABASE_URL unset)"),
                }
            }
        )*
    };
}

/// Generates the `Wakeup` conformance tests. `$make` is an `async fn() -> Option<W>`.
#[macro_export]
macro_rules! wakeup_conformance {
    ($make:path) => {
        #[tokio::test]
        async fn wakeup_delivers_thread_topic() {
            match $make().await {
                Some(w) => $crate::testkit::wakeup::delivers_thread_topic(w).await,
                None => eprintln!("skipped: no wakeup available (ORCH_TEST_DATABASE_URL unset)"),
            }
        }
        #[tokio::test]
        async fn wakeup_delivers_inbox_topic() {
            match $make().await {
                Some(w) => $crate::testkit::wakeup::delivers_inbox_topic(w).await,
                None => eprintln!("skipped: no wakeup available (ORCH_TEST_DATABASE_URL unset)"),
            }
        }
        #[tokio::test]
        async fn wakeup_delivers_own_tools_topic() {
            match $make().await {
                Some(w) => $crate::testkit::wakeup::delivers_own_tools_topic(w).await,
                None => eprintln!("skipped: no wakeup available (ORCH_TEST_DATABASE_URL unset)"),
            }
        }
        #[tokio::test]
        async fn wakeup_delivers_outbox_topic_to_every_subscriber() {
            match $make().await {
                Some(w) => $crate::testkit::wakeup::delivers_outbox_to_every_subscriber(w).await,
                None => eprintln!("skipped: no wakeup available (ORCH_TEST_DATABASE_URL unset)"),
            }
        }
        #[tokio::test]
        async fn wakeup_delivers_live_text() {
            match $make().await {
                Some(w) => $crate::testkit::wakeup::delivers_live_text(w).await,
                None => eprintln!("skipped: no wakeup available (ORCH_TEST_DATABASE_URL unset)"),
            }
        }
        #[tokio::test]
        async fn wakeup_live_text_reaches_every_subscriber_in_order() {
            match $make().await {
                Some(w) => $crate::testkit::wakeup::live_reaches_every_subscriber(w).await,
                None => eprintln!("skipped: no wakeup available (ORCH_TEST_DATABASE_URL unset)"),
            }
        }
        #[tokio::test]
        async fn wakeup_live_text_does_not_disturb_topics() {
            match $make().await {
                Some(w) => $crate::testkit::wakeup::live_does_not_disturb_topics(w).await,
                None => eprintln!("skipped: no wakeup available (ORCH_TEST_DATABASE_URL unset)"),
            }
        }
        #[tokio::test]
        async fn wakeup_accepts_a_full_piece_of_live_text() {
            match $make().await {
                Some(w) => $crate::testkit::wakeup::live_accepts_a_full_piece(w).await,
                None => eprintln!("skipped: no wakeup available (ORCH_TEST_DATABASE_URL unset)"),
            }
        }
    };
}

/// Generates one `#[tokio::test]` per `AgentClient` conformance case. `$make` is an
/// `async fn() -> Option<F>` returning a fresh, isolated [`AgentFixture`](agent_client::AgentFixture)
/// (`None` skips the suite). Each case gives up after 10 s. The calling crate needs `tokio`
/// (with `macros` and `rt`) as a dev-dependency.
#[macro_export]
macro_rules! agent_client_conformance {
    ($make:path) => {
        $crate::agent_client_conformance!(@cases $make;
            read_card_is_live_and_unreachable_is_transient first_envelope_names_the_task
            a_message_with_no_context_starts_one
            keys_are_unique_within_a_turn get_task_matches_the_live_stream
            follow_up_after_input_required_continues_the_task
            resubscribe_while_running_yields_the_rest_with_the_same_keys
            finished_or_unknown_task_is_not_found a_turn_outlives_its_stream
            cancel_running_then_cancel_finished_is_refused failed_task_carries_its_message
            find_task_by_message_never_names_a_wrong_task
            unreachable_send_has_a_clean_public_detail
            a_steer_is_refused_by_an_agent_that_does_not_list_the_extension
            a_tier_is_refused_by_an_agent_that_does_not_list_the_extension
            a_plain_message_under_a_cap_is_not_sent_to_an_agent_that_lists_tiers
            a_locale_never_holds_a_message_back
            a_pick_is_refused_by_an_agent_that_does_not_offer_it
            attachments_are_carried_or_refused_never_dropped
            parts_are_carried_or_refused_never_dropped
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test]
            async fn $case() {
                match $make().await {
                    Some(fixture) => $crate::testkit::agent_client::$case(fixture).await,
                    None => eprintln!("skipped: no agent available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `ChatModel` conformance case. `$make` is an
/// `async fn() -> Option<F>` returning a fresh, isolated [`ModelFixture`](chat_model::ModelFixture)
/// (`None` skips the suite). Each case gives up after 10 s. The calling crate needs `tokio`
/// (with `macros` and `rt`) as a dev-dependency.
#[macro_export]
macro_rules! chat_model_conformance {
    ($make:path) => {
        $crate::chat_model_conformance!(@cases $make;
            the_answer_is_the_models_text an_endpoint_that_fails_is_transient
            nonsense_is_not_an_answer a_rate_limit_is_rate_limited a_refusal_is_permanent
            a_refused_credential_is_unauthenticated the_credential_is_never_in_an_error
            an_expired_prompt_is_its_own_error an_invalid_prompt_is_its_own_error
            an_unknown_endpoint_is_not_configured
            the_answer_says_the_tokens_the_endpoint_said an_answer_without_tokens_has_none
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test]
            async fn $case() {
                match $make().await {
                    Some(fixture) => $crate::testkit::chat_model::$case(fixture).await,
                    None => eprintln!("skipped: no model available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `ModelForwarder` conformance case. `$make` is an
/// `async fn() -> Option<F>` returning a fresh, isolated
/// [`ForwarderFixture`](model_forwarder::ForwarderFixture) (`None` skips the suite). Each case gives
/// up after 10 s. The calling crate needs `tokio` (with `macros` and `rt`) as a dev-dependency.
#[macro_export]
macro_rules! model_forwarder_conformance {
    ($make:path) => {
        $crate::model_forwarder_conformance!(@cases $make;
            the_body_arrives_as_it_was_given the_answer_comes_back_byte_for_byte
            a_chunk_is_passed_on_before_the_next_exists dropping_the_answer_hangs_up
            a_refusal_is_an_answer_with_its_status an_endpoint_that_is_down_is_transient
            a_redirect_is_never_followed a_call_with_no_whole_signed_prompt_is_not_sent
            an_unknown_endpoint_is_not_configured no_error_shows_the_signed_prompt
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test]
            async fn $case() {
                match $make().await {
                    Some(fixture) => $crate::testkit::model_forwarder::$case(fixture).await,
                    None => eprintln!("skipped: no model server available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `ArtifactStore` conformance case. `$make` is an
/// `async fn() -> Option<S>` returning a fresh store (`None` skips the suite, for a bucket nobody
/// gave the test). Each case gives up after 60 s and uses thread ids of its own. The calling crate
/// needs `tokio` (with `macros` and `rt-multi-thread`) as a dev-dependency.
#[macro_export]
macro_rules! artifact_store_conformance {
    ($make:path) => {
        $crate::artifact_store_conformance!(@cases $make;
            put_then_get_round_trips an_empty_file_round_trips the_meta_is_kept_whole
            putting_twice_is_the_same_as_once the_same_content_under_another_name_is_one_file
            a_missing_key_is_none a_large_file_streams
            concurrent_puts_of_one_key_leave_one_whole_file
            concurrent_puts_of_different_files_keep_each
            delete_removes_the_file_and_only_that_file threads_do_not_share_a_file
            bytes_that_are_not_the_key_are_refused
            a_copy_is_a_file_of_its_own copying_twice_is_the_same_as_once
            concurrent_copies_of_one_file_leave_each_whole
            copying_a_missing_file_is_not_found a_copy_to_another_hash_is_refused
            delete_prefix_removes_every_file_of_the_thread_and_no_other
            delete_prefix_twice_is_the_same_as_once
            delete_prefix_removes_a_thread_of_many_files
            delete_prefix_older_removes_only_the_threads_files_kept_before_the_time
            read_prefix_is_the_start_of_the_file read_prefix_of_a_missing_file_is_none
            a_listing_by_age_names_the_files_kept_before_a_time
            a_listing_pages_in_key_order_after_a_cursor
            a_copy_is_kept_now
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                match $make().await {
                    Some(store) => $crate::testkit::artifact_store::$case(store).await,
                    None => eprintln!("skipped: no artifact store available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per conformance case of a store that **can presign** (ADR 0058):
/// what a presigned `PUT` allows ends up in the store, `head` says what is there, bytes that are
/// not the declared ones are never vouched for, and a presigned `GET` opens its key and makes the
/// answer carry the signed overrides. `$make` is an `async fn() -> Option<PresignFixture<S>>`
/// (`None` skips the suite): the store and the means to send it a request the way an agent does (a
/// `PUT`) and the way a browser does (a `GET`).
/// Each case gives up after 60 s. The calling crate needs `tokio` (with `macros` and
/// `rt-multi-thread`) as a dev-dependency.
#[macro_export]
macro_rules! artifact_presign_conformance {
    ($make:path) => {
        $crate::artifact_presign_conformance!(@cases $make;
            a_store_that_presigns_says_so a_presigned_put_stores_the_declared_file
            head_of_a_missing_file_is_none
            other_bytes_than_declared_are_refused_or_never_vouched_for
            a_slot_is_for_a_file_that_agrees_with_its_key
            a_presigned_get_serves_the_file_with_the_signed_overrides
            a_presigned_get_changes_only_what_it_was_asked_to
            a_presigned_get_opens_that_key_and_no_other
            a_presigned_get_is_for_a_request_that_is_right
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                match $make().await {
                    Some(fixture) => $crate::testkit::artifact_store::$case(fixture).await,
                    None => eprintln!("skipped: no presigning artifact store available"),
                }
            }
        )*
    };
}

/// Generates the conformance case of a store that **cannot presign**: it says so and works as
/// before. `$make` is an `async fn() -> Option<S>` (`None` skips the suite).
#[macro_export]
macro_rules! artifact_no_presign_conformance {
    ($make:path) => {
        #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
        async fn a_store_that_cannot_presign_says_so() {
            match $make().await {
                Some(store) => {
                    $crate::testkit::artifact_store::a_store_that_cannot_presign_says_so(store)
                        .await
                }
                None => eprintln!("skipped: no artifact store available"),
            }
        }
    };
}

/// Generates one `#[tokio::test]` per `AgentRegistry` conformance case. `$make` is an
/// `async fn() -> Option<F>` returning a fresh, isolated
/// [`RegistryFixture`](registry::RegistryFixture) (`None` skips the suite). Each case gives up
/// after 10 s. The calling crate needs `tokio` (with `macros` and `rt`) as a dev-dependency.
#[macro_export]
macro_rules! agent_registry_conformance {
    ($make:path) => {
        $crate::agent_registry_conformance!(@cases $make;
            lists_in_order get_finds_by_id unknown_id_is_none a_change_shows_on_the_next_read
            down_lists_nothing_and_says_so get_while_down_is_unavailable_not_none
            recovers_when_up invalid_entries_never_listed an_id_is_listed_once
            audience_round_trips
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test]
            async fn $case() {
                match $make().await {
                    Some(fixture) => $crate::testkit::registry::$case(fixture).await,
                    None => eprintln!("skipped: no registry available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `ToolServerClient` conformance case. `$make` is an
/// `async fn() -> Option<F>` returning a fresh, isolated
/// [`ToolServerFixture`](tool_server::ToolServerFixture) (`None` skips the suite). Each case gives
/// up after 20 s. The calling crate needs `tokio` (with `macros`, `rt` and `time`) as a
/// dev-dependency.
#[macro_export]
macro_rules! tool_server_conformance {
    ($make:path) => {
        $crate::tool_server_conformance!(@cases $make;
            lists_the_tools_with_their_schemas the_credentials_reach_the_server
            an_echo_round_trip is_error_is_passed_through a_wrong_bearer_is_unauthenticated
            an_unreachable_server_is_unreachable a_slow_call_times_out_within_the_limit
            a_dropped_call_leaves_the_client_usable an_unknown_tool_is_a_remote_error
            a_result_over_the_bound_is_cut no_error_or_debug_text_shows_a_secret
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test]
            async fn $case() {
                match $make().await {
                    Some(fixture) => $crate::testkit::tool_server::$case(fixture).await,
                    None => eprintln!("skipped: no tool server available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `SecretStore` conformance case (ADR 0046, the amendment of
/// 2026-10-11). `$make` is an `async fn() -> Option<S>` returning a fresh store (`None` skips the
/// suite). Each case uses owners of its own and gives up after 60 s. The calling crate needs `tokio`
/// (with `macros` and `rt-multi-thread`) as a dev-dependency.
///
/// One case needs a store that can be **broken**: `secret_store_conformance!(make, breaker = path)`
/// where `path` is an `async fn(&S)` that makes every later call of that store fail as an unreachable
/// store does (a Postgres adapter closes its pool; `MemorySecretStore` is taken down with
/// `set_down(true)`). Without a `breaker` the case `no_error_from_a_broken_store_shows_a_secret` is
/// skipped, and says so: it is the one that looks for the material in the errors that can hold text,
/// so an adapter that can be broken should pass it.
#[macro_export]
macro_rules! secret_store_conformance {
    ($make:path) => {
        $crate::secret_store_conformance!(@common $make);
        #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
        async fn no_error_from_a_broken_store_shows_a_secret() {
            eprintln!(
                "skipped: this adapter supplies no breaker (`secret_store_conformance!(make, \
                 breaker = path)`), so its errors are not looked into for a secret"
            );
        }
    };
    ($make:path, breaker = $breaker:path) => {
        $crate::secret_store_conformance!(@common $make);
        #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
        async fn no_error_from_a_broken_store_shows_a_secret() {
            match $make().await {
                Some(store) => {
                    $crate::testkit::secret_store::no_error_from_a_broken_store_shows_a_secret(
                        store, $breaker,
                    )
                    .await
                }
                None => eprintln!("skipped: no secret store available"),
            }
        }
    };
    (@common $make:path) => {
        $crate::secret_store_conformance!(@cases $make;
            put_then_get_round_trips a_missing_secret_is_none
            material_reads_back_byte_for_byte put_replaces_and_gives_a_newer_version
            putting_identical_material_again_gives_a_new_version
            delete_removes_the_secret_and_is_idempotent
            rotate_with_the_stored_version_replaces
            rotate_with_a_stale_version_is_a_conflict_and_changes_nothing
            rotate_of_a_missing_secret_is_a_conflict
            concurrent_rotates_from_one_version_have_one_winner
            concurrent_puts_of_one_key_leave_one_whole_secret
            a_version_is_never_reused_after_a_delete
            owners_never_see_each_others_material
            a_server_and_its_pending_flow_are_separate_secrets
            a_link_and_its_pending_flow_are_secrets_of_their_own
            no_error_or_debug_text_shows_a_secret
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                match $make().await {
                    Some(store) => $crate::testkit::secret_store::$case(store).await,
                    None => eprintln!("skipped: no secret store available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `UsageLedger` conformance case (ADR 0065). `$make` is an
/// `async fn() -> Option<S>` returning a fresh, isolated store that is both a
/// [`ThreadStore`](crate::ThreadStore) and a [`UsageLedger`](crate::UsageLedger) (`None` skips the
/// suite): the ledger is written by the commits of the store it is read from. The calling crate
/// needs `tokio` (with `macros` and `rt`) as a dev-dependency.
///
/// Four cases play a log older than the ledger (the usage events of a build without it, or from
/// before the migration), so they need a store that can **forget its ledger**:
/// `usage_ledger_conformance!(make, forget = path)` where `path` is an `async fn(&S)` that empties
/// the ledger and marks no thread as gone through (a Postgres adapter deletes the rows of the ledger
/// and zeroes `threads.usage_through`; `MemoryStore` has `forget_usage_ledger`). Without a `forget`
/// those cases are skipped, and say so.
#[macro_export]
macro_rules! usage_ledger_conformance {
    ($make:path) => {
        $crate::usage_ledger_conformance!(@common $make);
        #[tokio::test]
        async fn a_commit_catches_up_with_the_log_the_ledger_has_not_been_through() {
            eprintln!("skipped: this adapter supplies no `forget` hook");
        }
        #[tokio::test]
        async fn backfill_folds_in_what_the_ledger_has_not_been_through_and_again_changes_nothing() {
            eprintln!("skipped: this adapter supplies no `forget` hook");
        }
        #[tokio::test]
        async fn a_commit_to_a_fork_an_older_build_wrote_to_catches_up_from_its_cut() {
            eprintln!("skipped: this adapter supplies no `forget` hook");
        }
        #[tokio::test]
        async fn a_catch_up_of_many_events_gives_what_folding_them_one_by_one_gives() {
            eprintln!("skipped: this adapter supplies no `forget` hook");
        }
    };
    ($make:path, forget = $forget:path) => {
        $crate::usage_ledger_conformance!(@common $make);
        #[tokio::test]
        async fn a_commit_catches_up_with_the_log_the_ledger_has_not_been_through() {
            match $make().await {
                Some(store) => {
                    $crate::testkit::usage_ledger::a_commit_catches_up_with_the_log_the_ledger_has_not_been_through(
                        store, $forget,
                    )
                    .await
                }
                None => eprintln!("skipped: no store available (ORCH_TEST_DATABASE_URL unset)"),
            }
        }
        #[tokio::test]
        async fn backfill_folds_in_what_the_ledger_has_not_been_through_and_again_changes_nothing() {
            match $make().await {
                Some(store) => {
                    $crate::testkit::usage_ledger::backfill_folds_in_what_the_ledger_has_not_been_through_and_again_changes_nothing(
                        store, $forget,
                    )
                    .await
                }
                None => eprintln!("skipped: no store available (ORCH_TEST_DATABASE_URL unset)"),
            }
        }
        #[tokio::test]
        async fn a_commit_to_a_fork_an_older_build_wrote_to_catches_up_from_its_cut() {
            match $make().await {
                Some(store) => {
                    $crate::testkit::usage_ledger::a_commit_to_a_fork_an_older_build_wrote_to_catches_up_from_its_cut(
                        store, $forget,
                    )
                    .await
                }
                None => eprintln!("skipped: no store available (ORCH_TEST_DATABASE_URL unset)"),
            }
        }
        #[tokio::test]
        async fn a_catch_up_of_many_events_gives_what_folding_them_one_by_one_gives() {
            match $make().await {
                Some(store) => {
                    $crate::testkit::usage_ledger::a_catch_up_of_many_events_gives_what_folding_them_one_by_one_gives(
                        store, $forget,
                    )
                    .await
                }
                None => eprintln!("skipped: no store available (ORCH_TEST_DATABASE_URL unset)"),
            }
        }
    };
    (@common $make:path) => {
        $crate::usage_ledger_conformance!(@cases $make;
            calls_add_up_and_a_total_replaces_them
            the_month_is_split_by_the_kind_of_client
            a_thread_created_with_usage_events_is_counted
            agents_and_tasks_are_counted_apart
            a_month_sums_the_threads_and_models_of_a_person
            the_month_is_the_utc_month_of_the_latest_event_that_changed_the_row
            a_row_is_counted_on_a_day_and_has_a_kind
            small_jobs_are_rows_of_their_own_for_the_threads_owner
            a_breakdown_cuts_the_month_four_ways_and_each_cut_adds_up_to_the_month
            a_breakdown_stops_at_its_limit_and_says_there_is_more
            people_are_kept_apart a_refused_commit_counts_nothing
            a_total_carries_its_parts_and_its_sandbox
            erasing_a_thread_keeps_its_usage_and_forgets_the_thread
            usage_after_an_erase_is_counted_on_top_of_what_was_kept
            a_fork_does_not_count_the_events_it_copied
            backfill_leaves_alone_what_the_ledger_is_through
            events_that_are_not_usage_change_nothing
            a_sweep_removes_only_the_months_before_the_limit
            a_sweep_takes_at_most_its_limit_oldest_first
            sweeping_again_changes_nothing
            a_sweep_removes_the_old_rows_of_erased_threads_too
            a_task_that_continues_after_its_row_was_swept_starts_again
            pseudonymising_moves_the_rows_of_erased_threads_and_only_those
            the_keep_sweep_removes_only_what_is_due
            the_month_sweep_removes_old_kept_rows_too
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test]
            async fn $case() {
                match $make().await {
                    Some(store) => $crate::testkit::usage_ledger::$case(store).await,
                    None => eprintln!("skipped: no store available (ORCH_TEST_DATABASE_URL unset)"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `ThreadSearch` conformance case (ADR 0068). `$make` is an
/// `async fn() -> Option<S>` returning a fresh, isolated store that is both a
/// [`ThreadStore`](crate::ThreadStore) and a [`ThreadSearch`](crate::ThreadSearch) (`None` skips the
/// suite): the index is written by the commits of the store it is read from. The calling crate needs
/// `tokio` (with `macros` and `rt`) as a dev-dependency.
///
/// Some cases play a log older than the index, so they need a store that can **forget its index**:
/// `thread_search_conformance!(make, forget = path)` where `path` is an `async fn(&S)` that deletes
/// the index and marks no thread as gone through (a Postgres adapter deletes `message_terms` and
/// clears the columns of `threads`; `MemoryStore` has `forget_search_index`). One more plays an index
/// made under an **older fold version**: `thread_search_conformance!(make, forget = path, age = path)`
/// where the second `async fn(&S)` marks every thread as indexed under a lower
/// [`FOLD_VERSION`](orch_core::search::FOLD_VERSION) (a Postgres adapter lowers `search_fold` and may
/// write keys no query can match; `MemoryStore` has `age_search_index`). Without the hooks those cases
/// are skipped, and say so.
#[macro_export]
macro_rules! thread_search_conformance {
    ($make:path) => {
        $crate::thread_search_conformance!(@common $make);
        $crate::thread_search_conformance!(@skipped
            a_commit_catches_up_with_the_log_the_index_has_not_been_through
            backfill_indexes_old_events_and_is_idempotent
            a_commit_catches_an_old_log_up_in_bounded_steps
            a_catch_up_does_not_index_a_message_a_later_one_replaced
            a_raised_fold_version_makes_a_thread_unindexed_until_it_is_indexed_again
        );
    };
    ($make:path, forget = $forget:path) => {
        $crate::thread_search_conformance!(@common $make);
        $crate::thread_search_conformance!(@forgetting $make, $forget);
        $crate::thread_search_conformance!(@skipped
            a_raised_fold_version_makes_a_thread_unindexed_until_it_is_indexed_again
        );
    };
    ($make:path, forget = $forget:path, age = $age:path) => {
        $crate::thread_search_conformance!(@common $make);
        $crate::thread_search_conformance!(@forgetting $make, $forget);
        #[tokio::test]
        async fn a_raised_fold_version_makes_a_thread_unindexed_until_it_is_indexed_again() {
            match $make().await {
                Some(store) => {
                    $crate::testkit::thread_search::a_raised_fold_version_makes_a_thread_unindexed_until_it_is_indexed_again(
                        store, $age,
                    )
                    .await
                }
                None => eprintln!("skipped: no store available (ORCH_TEST_DATABASE_URL unset)"),
            }
        }
    };
    (@skipped $($case:ident)*) => {
        $(
            #[tokio::test]
            async fn $case() {
                eprintln!("skipped: this adapter supplies no hook for it");
            }
        )*
    };
    (@forgetting $make:path, $forget:path) => {
        $crate::thread_search_conformance!(@with_forget $make, $forget;
            a_commit_catches_up_with_the_log_the_index_has_not_been_through
            backfill_indexes_old_events_and_is_idempotent
            a_commit_catches_an_old_log_up_in_bounded_steps
            a_catch_up_does_not_index_a_message_a_later_one_replaced
        );
    };
    (@with_forget $make:path, $forget:path; $($case:ident)*) => {
        $(
            #[tokio::test]
            async fn $case() {
                match $make().await {
                    Some(store) => $crate::testkit::thread_search::$case(store, $forget).await,
                    None => eprintln!("skipped: no store available (ORCH_TEST_DATABASE_URL unset)"),
                }
            }
        )*
    };
    (@common $make:path) => {
        $crate::thread_search_conformance!(@cases $make;
            search_finds_title_description_and_message
            a_temporary_chat_is_never_a_search_hit
            a_hook_thread_is_never_a_search_hit
            search_is_the_owners
            deleted_thread_leaves_no_hit
            fork_copied_events_do_not_hit_until_parent_deleted
            a_fork_has_the_message_the_parent_later_replaced
            edits_only_with_branches
            archived_filters
            replaced_final_message_hits_once
            partial_and_working_messages_never_hit
            the_newest_three_messages_are_shown_and_all_are_counted
            a_rename_is_searched_from_its_commit
            keys_roundtrip_cyrillic_cjk_digits
            paging_is_stable
            a_limit_of_zero_is_one_and_no_term_matches_nothing
            a_page_that_holds_every_result_has_no_more
            a_persons_second_message_does_not_erase_the_first
            a_title_that_matches_only_some_terms_is_not_a_title_hit
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test]
            async fn $case() {
                match $make().await {
                    Some(store) => $crate::testkit::thread_search::$case(store).await,
                    None => eprintln!("skipped: no store available (ORCH_TEST_DATABASE_URL unset)"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `UserToolServerStore` conformance case (ADR 0046). `$make` is
/// an `async fn() -> Option<S>` returning a fresh store (`None` skips the suite). Each case uses
/// owners of its own and gives up after 60 s. The calling crate needs `tokio` (with `macros` and
/// `rt-multi-thread`) as a dev-dependency.
#[macro_export]
macro_rules! user_tool_server_store_conformance {
    ($make:path) => {
        $crate::user_tool_server_store_conformance!(@cases $make;
            insert_then_get_round_trips a_missing_server_is_none
            a_definition_holds_no_secret_and_starts_added
            list_returns_the_owners_servers_ordered_by_id another_owner_sees_nothing
            the_same_id_can_belong_to_two_owners
            insert_of_an_id_that_exists_is_refused_and_changes_nothing
            replace_with_the_current_revision_replaces_whole
            a_stale_replace_is_a_conflict_and_changes_nothing
            a_stale_set_state_is_a_conflict_and_changes_nothing
            a_write_after_a_delete_is_not_found_and_brings_nothing_back
            revisions_are_new_with_every_write_and_never_given_twice
            there_is_no_limit_on_how_many_a_person_holds
            concurrent_inserts_of_one_id_have_one_winner
            concurrent_replaces_from_one_revision_have_one_winner
            a_replace_racing_a_delete_never_brings_the_server_back
            set_state_changes_the_state_only delete_removes_the_server_and_is_idempotent
            a_delete_by_revision_is_compare_and_delete
            a_delete_by_revision_never_reaches_another_owner
            a_delete_by_revision_racing_an_edit_has_one_winner
            the_last_four_characters_of_a_key_are_stored_with_the_definition
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                match $make().await {
                    Some(store) => $crate::testkit::user_tool_server_store::$case(store).await,
                    None => eprintln!("skipped: no user tool server store available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `PromptStore` conformance case (ADR 0070): what the API relies on from any store of
/// people's prompt libraries. `$make` is an `async fn() -> Option<S>` returning a fresh store (`None` skips the suite).
/// Each case uses owners of its own and gives up after 60 s. The calling crate needs `tokio` (with `macros` and
/// `rt-multi-thread`) as a dev-dependency.
#[macro_export]
macro_rules! prompt_store_conformance {
    ($make:path) => {
        $crate::prompt_store_conformance!(@cases $make;
            insert_then_get_round_trips a_missing_prompt_is_none
            a_private_prompt_is_nobody_elses ids_are_global names_are_unique_per_owner
            a_rename_to_a_taken_name_is_name_taken_and_changes_nothing
            mine_lists_only_own_ordered_by_id pages_follow_the_id
            a_shared_prompt_is_seen_by_its_audience_only everyone_is_everyone
            roles_match_byte_for_byte own_shared_prompts_are_not_in_shared
            nothing_of_the_author_reaches_another_viewer unsharing_hides_at_once
            replace_with_the_current_revision_replaces_whole
            a_stale_replace_is_a_conflict_and_changes_nothing
            a_write_after_a_delete_is_not_found_and_brings_nothing_back
            a_stale_delete_is_a_conflict revisions_are_never_given_twice
            at_most_a_hundred_per_owner the_order_of_refusals
            concurrent_inserts_never_pass_the_limit
            concurrent_inserts_of_one_id_have_one_winner
            concurrent_replaces_from_one_revision_have_one_winner
            a_page_is_never_larger_than_the_page_size every_allowed_text_of_a_variable_is_read_back
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                match $make().await {
                    Some(store) => $crate::testkit::prompt_store::$case(store).await,
                    None => eprintln!("skipped: no prompt store available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `TeamPresetStore` conformance case (ADR 0074): what the API
/// relies on from any store of people's team presets. `$make` is an `async fn() -> Option<S>`
/// returning a fresh store (`None` skips the suite). Each case uses owners of its own and gives up
/// after 60 s. The calling crate needs `tokio` (with `macros`, `rt` and `rt-multi-thread`, or
/// `time`) as a dev-dependency.
#[macro_export]
macro_rules! team_preset_store_conformance {
    ($make:path) => {
        $crate::team_preset_store_conformance!(@cases $make;
            insert_then_get_round_trips a_missing_preset_is_none every_field_round_trips
            bounds_are_refused_with_words another_owner_never_reads_or_writes_it ids_are_global
            names_are_unique_per_owner a_listing_is_the_owners_ordered_by_id pages_follow_the_id
            a_page_is_positive_and_bounded replace_with_the_current_revision_replaces_whole
            a_stale_replace_is_a_conflict_and_changes_nothing
            a_rename_to_a_taken_name_is_name_taken_and_changes_nothing
            delete_removes_the_preset_and_the_second_delete_is_not_found
            a_stale_delete_is_a_conflict
            a_write_after_a_delete_is_not_found_and_brings_nothing_back
            revisions_are_never_given_twice at_most_fifty_per_owner
            concurrent_inserts_never_pass_the_limit
            concurrent_inserts_of_one_id_have_one_winner
            concurrent_replaces_from_one_revision_have_one_winner
            concurrent_inserts_of_one_name_have_one_winner the_order_of_refusals
            a_summary_says_the_lead_and_the_member_count
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                match $make().await {
                    Some(store) => $crate::testkit::teams::$case(store).await,
                    None => eprintln!("skipped: no team preset store available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `TeamBindingStore` conformance case (ADR 0074, slice T1d): what
/// the team's dispatcher relies on from any store of the A2A binding of each member of a team
/// thread. `$make` is an `async fn() -> Option<S>` returning a fresh store that is also a
/// `ThreadStore` (`None` skips the suite). Each case makes threads of its own and gives up after 60 s.
/// The calling crate needs `tokio` (with `macros` and `rt-multi-thread`) as a dev-dependency.
#[macro_export]
macro_rules! team_binding_store_conformance {
    ($make:path) => {
        $crate::team_binding_store_conformance!(@cases $make;
            a_bound_member_is_read_back_and_listed_by_name
            a_thread_that_does_not_exist_takes_no_binding
            binding_again_is_the_binding_it_has_and_a_member_keeps_its_agent
            the_context_is_adopted_once
            an_update_sets_what_it_names_and_leaves_the_rest
            updating_a_member_that_is_not_bound_is_not_found
            two_members_of_a_thread_never_share_a_context
            unbinding_frees_the_name_and_the_context
            the_bindings_of_one_thread_are_not_the_bindings_of_another
            erasing_a_thread_erases_its_bindings
            concurrent_adoptions_of_one_context_have_one_winner
            concurrent_binds_of_one_member_make_one_binding
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                match $make().await {
                    Some(store) => $crate::testkit::team_bindings::$case(store).await,
                    None => eprintln!("skipped: no team binding store available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `AgentCopyStore` conformance case (ADR 0144): what the erase of an
/// agent's own copy of a deleted thread relies on from any store. `$make` is an `async fn() -> Option<S>`
/// returning a **fresh** store that is also a `ThreadStore` (`None` skips the suite).
/// The calling crate needs `tokio` (with `macros` and `rt-multi-thread`) as a dev-dependency.
#[macro_export]
macro_rules! agent_copy_store_conformance {
    ($make:path) => {
        $crate::agent_copy_store_conformance!(@cases $make;
            a_deleted_thread_leaves_one_row_per_agent_and_context
            a_thread_no_agent_answered_leaves_no_row
            a_plain_delete_leaves_no_row
            a_refused_delete_writes_nothing
            a_context_is_noted_for_a_thread_that_exists
            a_claimed_row_comes_due_again_when_its_lease_lapses
            a_deferred_row_waits_and_a_finished_one_is_gone
            the_longest_due_are_claimed_first
            two_claimers_never_get_the_same_row
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                match $make().await {
                    Some(store) => $crate::testkit::agent_copies::$case(store).await,
                    None => eprintln!("skipped: no agent copy store available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `AnswerRatingStore` conformance case: what the rating procedures rely on from
/// any store. `$make` is an `async fn() -> Option<S>` returning a fresh, empty store that is also a `ThreadStore`
/// (`None` skips the suite): the counts are over the whole store. The calling crate needs `tokio` (with `macros`
/// and `rt-multi-thread`) as a dev-dependency.
#[macro_export]
macro_rules! answer_rating_store_conformance {
    ($make:path) => {
        $crate::answer_rating_store_conformance!(@cases $make;
            a_rating_is_kept_changed_and_taken_off
            the_ratings_of_a_thread_are_its_own_and_go_with_it
            a_thread_that_does_not_exist_takes_no_rating
            ratings_are_counted_by_model_from_a_time_on
            shared_texts_are_read_by_id_until_they_are_due
            the_shared_answers_are_listed_newest_first_in_pages
            due_texts_are_deleted_and_their_thumbs_stay
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                match $make().await {
                    Some(store) => $crate::testkit::answer_ratings::$case(store).await,
                    None => eprintln!("skipped: no store of ratings available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `CommentStore` conformance case: what the comment procedures rely on
/// from any store of a thread's comments and pins. `$make` is an `async fn() -> Option<S>` returning a fresh
/// store that is also a `ThreadStore` (`None` skips the suite). Each case makes threads of its own and gives
/// up after 60 s. The calling crate needs `tokio` (with `macros` and `rt-multi-thread`) as a dev-dependency.
#[macro_export]
macro_rules! comment_store_conformance {
    ($make:path) => {
        $crate::comment_store_conformance!(@cases $make;
            a_comment_is_kept_and_read_back_whole
            comments_are_listed_oldest_first_in_pages
            a_reply_names_a_root_and_nothing_deeper
            resolving_closes_the_whole_thread_of_comments_and_a_reply_opens_it_again
            deleting_a_root_deletes_its_replies_and_their_pins
            a_thread_holds_at_most_twenty_pins_and_pinning_twice_is_one
            pins_are_listed_in_the_order_they_were_made
            a_pin_on_a_comment_the_thread_does_not_hold_is_refused
            the_comments_of_one_thread_are_not_the_comments_of_another
            a_thread_that_does_not_exist_takes_no_comment_or_pin
            erasing_a_thread_erases_its_comments_and_pins
            a_thread_holds_at_most_a_thousand_comments
            concurrent_pins_never_pass_the_last_place
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                match $make().await {
                    Some(store) => $crate::testkit::comments::$case(store).await,
                    None => eprintln!("skipped: no comment store available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `NotificationStore` conformance case (ADR 0077): what the
/// dispatcher and the device routes rely on from any store of devices, settings and notifications.
/// `$make` is an `async fn() -> Option<S>` returning a fresh store (`None` skips the suite). Each case
/// uses people, threads and addresses of its own and gives up after 60 s. The calling crate needs
/// `tokio` (with `macros` and `rt-multi-thread`) as a dev-dependency.
#[macro_export]
macro_rules! notification_store_conformance {
    ($make:path) => {
        $crate::notification_store_conformance!(@cases $make;
            a_device_registers_and_is_read_without_an_address
            the_same_digest_is_the_same_device
            a_person_never_reads_or_changes_anothers_device
            at_most_ten_devices_per_person
            concurrent_registrations_never_pass_the_limit
            concurrent_registrations_of_one_digest_make_one_device
            devices_list_oldest_first
            a_device_is_renamed_rotated_marked_and_removed
            nothing_printed_holds_the_digest_or_the_person
            settings_default_round_trip_and_are_the_persons_own
            a_thread_level_inherits_until_set
            a_notification_reads_back_for_its_owner_only
            a_notification_is_none_after_it_expires
            the_same_cause_makes_one_notification
            a_newer_notification_supersedes_the_older_of_its_class
            a_withdrawal_supersedes_and_counts
            a_taken_id_is_refused
            erasing_a_thread_erases_its_notifications
            erasing_a_person_erases_everything_of_theirs
            presence_is_a_lease_of_a_device_on_a_thread
            presence_is_never_of_anothers_device
            presence_is_erased_with_its_device_thread_and_person
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                match $make().await {
                    Some(store) => $crate::testkit::notifications::$case(store).await,
                    None => eprintln!("skipped: no notification store available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `PushSender` conformance case (ADR 0077). `$make` is an
/// `async fn() -> Option<F>` returning a
/// [`PushSenderFixture`](notifications::PushSenderFixture) (`None` skips the suite).
#[macro_export]
macro_rules! push_sender_conformance {
    ($make:path) => {
        $crate::push_sender_conformance!(@cases $make;
            a_sender_serves_a_channel an_accepted_push_reaches_the_service
            a_test_push_has_no_thread a_dead_address_is_gone
            a_busy_service_is_a_retry_with_its_wait a_refusal_is_neither_a_retry_nor_gone
            an_error_never_shows_the_address
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                match $make().await {
                    Some(fixture) => $crate::testkit::notifications::$case(fixture).await,
                    None => eprintln!("skipped: no push sender available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `ScheduleStore` conformance case (issue #414): what the API
/// and the dispatcher rely on from any store of people's schedules. `$make` is an `async fn() ->
/// Option<S>` returning a fresh store (`None` skips the suite). Each case uses owners of its own.
#[macro_export]
macro_rules! schedule_store_conformance {
    ($make:path) => {
        $crate::schedule_store_conformance!(@cases $make;
            insert_then_get_round_trips another_owner_never_reads_or_deletes_it
            a_task_round_trips_and_is_due_as_a_schedule_is
            an_active_schedule_is_found_by_its_id_alone
            a_replaced_schedule_is_the_new_one_and_fires_again
            a_call_is_noted_once_and_only_so_many_an_hour
            the_last_runs_are_kept_for_their_owner
            a_listing_is_the_owners_ordered_by_id_and_filters_by_agent
            an_id_that_exists_is_refused at_most_fifty_per_owner
            due_is_earliest_first_bounded_and_skips_the_future
            a_claim_advances_the_schedule_and_a_stale_claim_changes_nothing
            a_claim_with_no_next_spends_the_schedule
            a_skip_moves_the_slot_on_and_keeps_the_last_firing
            concurrent_claims_have_one_winner the_thread_is_bound_once
            a_deleted_schedule_is_not_claimed
            an_agent_schedule_keeps_its_remote_id_and_is_never_due
            the_credential_reads_back
            a_stopped_schedule_is_never_due_and_never_claimed
            stop_by_credential_stops_that_keys_schedules_of_that_owner_only
            a_stop_racing_claims_leaves_at_most_one_firing_and_none_after
            stop_all_of_stops_every_active_schedule_of_the_owner_only
            a_stopped_agent_schedule_is_listed_for_the_reaper_until_its_copy_is_deleted
            a_refusal_of_the_moment_is_recorded_and_a_claim_leaves_it
            a_claimed_firing_is_in_flight_until_it_ends
            overlapping_firings_of_one_schedule_hold_their_own_marks
            a_schedule_spent_unfired_is_stopped_as_missed
            a_firing_with_no_claim_is_in_flight_until_it_ends
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                match $make().await {
                    Some(store) => $crate::testkit::schedules::$case(store).await,
                    None => eprintln!("skipped: no schedule store available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `MemoryNoteStore` conformance case (ADR 0091): what the API and
/// the memory tools rely on from any store of people's memory notes and grants. `$make` is an
/// `async fn() -> Option<S>` returning a fresh store (`None` skips the suite). Each case uses people
/// of its own and gives up after 60 s. The calling crate needs `tokio` (with `macros`, `rt` and
/// `rt-multi-thread`, or `time`) as a dev-dependency.
#[macro_export]
macro_rules! memory_note_store_conformance {
    ($make:path) => {
        $crate::memory_note_store_conformance!(@cases $make;
            a_note_round_trips_every_field a_new_persons_settings_read_as_off
            a_grant_round_trips_and_replaces
            another_person_never_reads_edits_or_deletes_a_note
            another_persons_grants_are_not_mine
            where_agents_learn_is_kept_for_each_person
            a_read_is_newest_first_and_cut_at_the_limit the_limit_is_clamped
            a_query_is_a_case_insensitive_substring forgetting_is_idempotent
            an_id_the_person_holds_is_exists at_most_two_hundred_per_person
            concurrent_saves_never_pass_the_limit
            concurrent_saves_of_one_id_have_one_winner concurrent_grants_never_pass_the_limit
            deleting_an_account_erases_its_memory_and_nobody_elses
            an_edit_replaces_the_words_and_keeps_the_rest another_person_never_edits_a_note
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                match $make().await {
                    Some(store) => $crate::testkit::memory_notes::$case(store).await,
                    None => eprintln!("skipped: no memory note store available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `AccountLinks` conformance case (ADR 0064). `$make` is an
/// `async fn() -> Option<S>` returning a fresh store (`None` skips the suite). Each case uses people
/// and accounts of its own and gives up after 60 s. The calling crate needs `tokio` (with `macros`
/// and `rt-multi-thread`) as a dev-dependency.
#[macro_export]
macro_rules! account_links_conformance {
    ($make:path) => {
        $crate::account_links_conformance!(@cases $make;
            a_link_reads_back_and_a_stranger_has_none
            an_account_held_by_one_person_is_refused_to_another
            a_new_account_replaces_the_old_one_and_frees_it
            needs_relink_marks_only_a_linked_link_of_that_account
            remove_is_idempotent_and_frees_the_account
            concurrent_puts_of_one_account_have_one_winner
            nothing_printed_names_the_person_the_id_or_the_login
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                match $make().await {
                    Some(store) => $crate::testkit::account_links::$case(store).await,
                    None => eprintln!("skipped: no store of account links available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `ApiKeys` conformance case (ADR 0083). `$make` is an
/// `async fn() -> Option<S>` returning a fresh store (`None` skips the suite). Each case uses people of
/// its own and gives up after 60 s. The calling crate needs `tokio` (with `macros` and
/// `rt-multi-thread`) as a dev-dependency.
#[macro_export]
macro_rules! api_keys_conformance {
    ($make:path) => {
        $crate::api_keys_conformance!(@cases $make;
            a_key_reads_back_and_a_stranger_sees_none
            a_stranger_cannot_revoke_and_a_revoked_key_is_gone
            the_cap_counts_only_keys_still_good
            concurrent_inserts_keep_no_more_than_the_cap
            erase_owner_removes_only_that_owners_keys
            nothing_printed_names_the_owner_or_the_digest
            find_reads_a_good_key_by_its_digest_and_nothing_else
            touch_writes_only_when_the_last_use_is_stale
            the_roles_mode_reads_back_and_a_follow_key_keeps_no_roles
            find_by_id_reads_a_good_key_and_nothing_else
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                match $make().await {
                    Some(store) => $crate::testkit::api_keys::$case(store).await,
                    None => eprintln!("skipped: no store of API keys available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `PersonRoles` conformance case (the roles a person was last seen with).
/// `$make` is an `async fn() -> Option<S>` returning a fresh store (`None` skips the suite). Each case uses
/// people of its own and gives up after 60 s. The calling crate needs `tokio` (with `macros` and
/// `rt-multi-thread`) as a dev-dependency.
#[macro_export]
macro_rules! person_roles_conformance {
    ($make:path) => {
        $crate::person_roles_conformance!(@cases $make;
            a_recorded_set_reads_back_sorted_and_a_stranger_has_none
            a_changed_set_replaces_and_a_removed_role_is_gone
            an_unchanged_set_writes_only_when_the_last_write_is_stale
            an_empty_set_is_never_written
            concurrent_records_of_one_set_write_once
            erase_person_removes_only_that_person
            nothing_printed_names_the_person_or_a_role
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                match $make().await {
                    Some(store) => $crate::testkit::person_roles::$case(store).await,
                    None => eprintln!("skipped: no store of seen roles available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `SignupInvites` conformance case (issue #295). `$make` is an
/// `async fn() -> Option<S>` returning a fresh store (`None` skips the suite). Each case uses people of
/// its own and gives up after 60 s. The calling crate needs `tokio` (with `macros` and
/// `rt-multi-thread`) as a dev-dependency.
#[macro_export]
macro_rules! signup_conformance {
    ($make:path) => {
        $crate::signup_conformance!(@cases $make;
            an_invitation_admits_only_its_person_and_only_once
            concurrent_redemptions_admit_exactly_once
            expired_revoked_and_unknown_invitations_admit_nobody
            a_revoke_ends_the_admission_and_is_recorded
            the_cap_counts_only_open_invitations
            erase_person_removes_only_what_names_that_person
            nothing_printed_names_the_person_or_the_digest
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                match $make().await {
                    Some(store) => $crate::testkit::signup::$case(store).await,
                    None => eprintln!("skipped: no store of invitations available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `SignupProofs` conformance case (issue #295). `$make` is an
/// `async fn() -> Option<S>` returning a fresh store (`None` skips the suite). Each case uses people of
/// its own and gives up after 60 s. The calling crate needs `tokio` (with `macros` and
/// `rt-multi-thread`) as a dev-dependency.
#[macro_export]
macro_rules! signup_proofs_conformance {
    ($make:path) => {
        $crate::signup_proofs_conformance!(@cases $make;
            a_record_proves_its_person_only
            concurrent_records_of_one_person_all_succeed
            erase_person_forgets_that_person_only
            a_printed_store_of_proofs_names_nobody
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                match $make().await {
                    Some(store) => $crate::testkit::signup_proofs::$case(store).await,
                    None => eprintln!("skipped: no store of proofs available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `PersonBlocks` conformance case (issue #295). `$make` is an
/// `async fn() -> Option<S>` returning a fresh store (`None` skips the suite). Each case uses people of
/// its own and gives up after 60 s. The calling crate needs `tokio` (with `macros` and
/// `rt-multi-thread`) as a dev-dependency.
#[macro_export]
macro_rules! blocks_conformance {
    ($make:path) => {
        $crate::blocks_conformance!(@cases $make;
            a_block_stops_its_person_only_and_stands_once
            concurrent_blocks_of_one_person_write_exactly_one
            a_lift_ends_the_block_and_is_recorded
            the_list_is_newest_first
            blocks_of_one_person_say_when_they_were_stopped
            erase_person_removes_every_block_of_that_person
            nothing_printed_names_the_person_or_the_reason
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                match $make().await {
                    Some(store) => $crate::testkit::blocks::$case(store).await,
                    None => eprintln!("skipped: no store of blocks available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `PendingAuthorizations` conformance case (ADR 0046, slice 4c).
/// `$make` is an `async fn() -> Option<S>` returning a fresh store (`None` skips the suite). Each case
/// uses owners, servers and states of its own and gives up after 60 s. The calling crate needs `tokio`
/// (with `macros` and `rt-multi-thread`) as a dev-dependency.
///
/// One case needs a store that can be **broken**: `pending_authorizations_conformance!(make, breaker =
/// path)` where `path` is an `async fn(&S)` that makes every later call of that store fail as an
/// unreachable store does (a Postgres adapter closes its pool; `MemoryPendingAuthorizations` is
/// taken down with `set_down(true)`). Without a `breaker` the case
/// `a_broken_store_is_unavailable_and_names_nothing` is skipped, and says so.
#[macro_export]
macro_rules! pending_authorizations_conformance {
    ($make:path) => {
        $crate::pending_authorizations_conformance!(@common $make);
        #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
        async fn a_broken_store_is_unavailable_and_names_nothing() {
            eprintln!(
                "skipped: this adapter supplies no breaker (`pending_authorizations_conformance!(make, \
                 breaker = path)`), so its errors are not looked into for a state"
            );
        }
    };
    ($make:path, breaker = $breaker:path) => {
        $crate::pending_authorizations_conformance!(@common $make);
        #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
        async fn a_broken_store_is_unavailable_and_names_nothing() {
            match $make().await {
                Some(store) => {
                    $crate::testkit::pending_authorizations::a_broken_store_is_unavailable_and_names_nothing(
                        store, $breaker,
                    )
                    .await
                }
                None => eprintln!("skipped: no store of pending authorizations available"),
            }
        }
    };
    (@common $make:path) => {
        $crate::pending_authorizations_conformance!(@cases $make;
            a_put_state_is_taken_once_with_its_owner_and_server
            another_state_never_matches
            a_state_that_has_ended_takes_nothing
            concurrent_takes_of_one_state_have_one_winner
            a_later_put_for_a_server_replaces_the_earlier_one
            owners_are_kept_apart
            the_same_state_put_again_belongs_to_the_later_put
            a_put_forgets_the_states_that_have_ended
            a_link_is_a_target_of_its_own_beside_the_servers
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                match $make().await {
                    Some(store) => $crate::testkit::pending_authorizations::$case(store).await,
                    None => eprintln!("skipped: no store of pending authorizations available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `CredentialBroker` conformance case (ADR 0046, the amendment
/// of 2026-10-11). `$make` is an `async fn() -> Option<F>` returning a fresh, isolated
/// [`BrokerFixture`](credential_broker::BrokerFixture) (`None` skips the suite): a broker, the
/// stores it is composed over, a clock and an authorization server (see the module's docs for what
/// the server must enforce). Each case uses owners of its own and gives up after 60 s. The calling
/// crate needs `tokio` (with `macros` and `rt-multi-thread`) as a dev-dependency.
#[macro_export]
macro_rules! credential_broker_conformance {
    ($make:path) => {
        $crate::credential_broker_conformance!(@cases $make;
            a_bearer_token_is_stored_then_leased
            an_api_key_is_stored_then_leased_in_its_header
            storing_again_replaces_the_credential
            a_revoked_or_never_given_credential_needs_reauth
            a_missing_server_is_unknown
            a_server_of_kind_none_or_not_oauth_is_unknown
            another_owners_server_is_unknown
            a_credential_is_not_lent_for_another_url
            a_credential_is_not_lent_to_a_definition_made_again
            oauth_tokens_are_not_lent_for_another_url
            oauth_tokens_are_not_lent_after_the_scopes_or_the_client_id_change
            the_oauth_happy_path
            an_expired_access_token_is_refreshed
            a_token_is_refreshed_thirty_seconds_before_it_runs_out
            concurrent_leases_refresh_once
            a_refresh_racing_a_replica_is_settled_by_rotate
            replicas_refreshing_together_present_the_refresh_token_once
            leases_waiting_on_a_failing_refresh_share_its_outcome
            invalid_grant_on_refresh_needs_reauth
            a_failing_authorization_server_is_unavailable_and_keeps_the_grant
            a_wrong_state_is_unknown_and_leaves_the_flow
            a_state_is_used_once
            concurrent_callbacks_spend_the_state_once
            an_expired_flow_is_unknown
            another_owners_state_is_unknown
            begin_oauth_replaces_a_pending_flow
            a_refused_code_needs_reauth_and_spends_the_state
            an_authorization_server_without_s256_is_refused
            a_callback_with_the_issuer_of_the_flow_completes_it
            a_callback_with_another_issuer_is_refused_and_spends_nothing
            a_callback_without_iss_is_refused_when_the_server_advertised_it
            an_iss_the_server_did_not_advertise_must_still_be_the_issuer
            a_server_that_takes_no_part_in_rfc_9207_is_served
            a_code_of_another_authorization_server_is_refused
            a_flow_is_for_the_definition_it_began_with
            a_rename_or_a_reordering_of_the_scopes_does_not_end_a_flow
            revoke_forgets_tokens_and_pending_flow_and_tells_the_authorization_server
            no_error_or_debug_text_shows_a_secret
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                match $make().await {
                    Some(fixture) => $crate::testkit::credential_broker::$case(fixture).await,
                    None => eprintln!("skipped: no credential broker available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `Authenticator` conformance case. `$make` is an
/// `async fn() -> Option<F>` returning a fresh, isolated
/// [`AuthFixture`](authenticator::AuthFixture) (`None` skips the suite). Each case gives up after
/// 10 s. The calling crate needs `tokio` (with `macros` and `rt`) as a dev-dependency.
#[macro_export]
macro_rules! authenticator_conformance {
    ($make:path) => {
        $crate::authenticator_conformance!(@cases $make;
            valid_credentials_name_the_user no_credentials_is_missing
            refused_credentials_are_invalid the_credential_is_never_in_an_error
            unavailable_is_closed_and_distinguishable ready_when_it_can_authenticate
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test]
            async fn $case() {
                match $make().await {
                    Some(fixture) => $crate::testkit::authenticator::$case(fixture).await,
                    None => eprintln!("skipped: no authenticator available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per conformance case of an `Authenticator` that reads signed
/// bearer tokens (the policy of ADR 0033). `$make` is an `async fn() -> Option<F>` returning a
/// fresh, isolated [`TokenFixture`](bearer::TokenFixture) whose authenticator has never fetched
/// the issuer's keys (`None` skips the suite). Each case gives up after 10 s. The calling crate
/// needs `tokio` (with `macros` and `rt`) as a dev-dependency.
#[macro_export]
macro_rules! bearer_token_conformance {
    ($make:path) => {
        $crate::bearer_token_conformance!(@cases $make;
            a_valid_token_names_the_user an_expired_token_is_refused
            a_token_not_yet_valid_is_refused the_issuer_must_match_exactly
            the_audience_must_be_the_configured_one exp_and_iat_are_required
            alg_none_is_refused hs256_signed_with_a_public_key_is_refused
            a_token_from_an_unpublished_key_is_refused
            an_unknown_kid_refetches_at_most_once_per_interval
            a_rotated_key_is_found_once_published
            the_issuer_down_is_unavailable_and_closed
            a_missing_or_malformed_bearer_is_unauthenticated
            email_verified_false_is_refused the_user_claim_is_the_configured_one
            roles_come_from_the_roles_claim the_token_is_never_in_an_error
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test]
            async fn $case() {
                match $make().await {
                    Some(fixture) => $crate::testkit::bearer::$case(fixture).await,
                    None => eprintln!("skipped: no token issuer available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per [`RunLeases`](crate::RunLeases) conformance case (ADR 0084).
/// `$make` is an `async fn() -> Option<F>` returning a fresh broker whose deployment token for
/// `glm-5.3` is [`run_leases::token`](crate::testkit::run_leases::token); `None` skips the suite. The
/// tombstone bound is the default (24 hours).
///
/// `$make_unkept` is the same, **built with a tombstone bound of zero** (ADR 0108 decision 6: where no
/// meter can read it, an ended run keeps nothing): the case
/// [`an_ended_run_is_not_found_after_the_bound`](crate::testkit::run_leases::an_ended_run_is_not_found_after_the_bound)
/// runs on it, so an adapter cannot forget the bound.
/// The calling crate needs `tokio` (with `macros` and `rt`) as a dev-dependency.
#[macro_export]
macro_rules! run_leases_conformance {
    ($make:path, $make_unkept:path) => {
        #[tokio::test]
        async fn binds_then_leases_to_the_injector() {
            match $make().await {
                Some(b) => $crate::testkit::run_leases::binds_then_leases_to_the_injector(&b).await,
                None => eprintln!("skipped: no run-lease broker available"),
            }
        }
        #[tokio::test]
        async fn refuses_every_agent_its_own_run_included() {
            match $make().await {
                Some(b) => {
                    $crate::testkit::run_leases::refuses_every_agent_its_own_run_included(&b).await
                }
                None => eprintln!("skipped: no run-lease broker available"),
            }
        }
        #[tokio::test]
        async fn leases_to_the_orchestrator_too() {
            match $make().await {
                Some(b) => $crate::testkit::run_leases::leases_to_the_orchestrator_too(&b).await,
                None => eprintln!("skipped: no run-lease broker available"),
            }
        }
        #[tokio::test]
        async fn refuses_an_unknown_run() {
            match $make().await {
                Some(b) => $crate::testkit::run_leases::refuses_an_unknown_run(&b).await,
                None => eprintln!("skipped: no run-lease broker available"),
            }
        }
        #[tokio::test]
        async fn refuses_an_expired_binding() {
            match $make().await {
                Some(b) => $crate::testkit::run_leases::refuses_an_expired_binding(&b).await,
                None => eprintln!("skipped: no run-lease broker available"),
            }
        }
        #[tokio::test]
        async fn unbinds() {
            match $make().await {
                Some(b) => $crate::testkit::run_leases::unbinds(&b).await,
                None => eprintln!("skipped: no run-lease broker available"),
            }
        }
        #[tokio::test]
        async fn binds_once() {
            match $make().await {
                Some(b) => $crate::testkit::run_leases::binds_once(&b).await,
                None => eprintln!("skipped: no run-lease broker available"),
            }
        }
        #[tokio::test]
        async fn refuses_a_binding_with_no_model() {
            match $make().await {
                Some(b) => $crate::testkit::run_leases::refuses_a_binding_with_no_model(&b).await,
                None => eprintln!("skipped: no run-lease broker available"),
            }
        }
        #[tokio::test]
        async fn refuses_a_model_with_no_credential() {
            match $make().await {
                Some(b) => {
                    $crate::testkit::run_leases::refuses_a_model_with_no_credential(&b).await
                }
                None => eprintln!("skipped: no run-lease broker available"),
            }
        }
        #[tokio::test]
        async fn a_lease_never_outlives_its_binding() {
            match $make().await {
                Some(b) => {
                    $crate::testkit::run_leases::a_lease_never_outlives_its_binding(&b).await
                }
                None => eprintln!("skipped: no run-lease broker available"),
            }
        }
        #[tokio::test]
        async fn answers_the_account_to_the_meter_alone() {
            match $make().await {
                Some(b) => {
                    $crate::testkit::run_leases::answers_the_account_to_the_meter_alone(&b).await
                }
                None => eprintln!("skipped: no run-lease broker available"),
            }
        }
        #[tokio::test]
        async fn one_sub_under_two_runs_is_one_account_byte_for_byte() {
            match $make().await {
                Some(b) => {
                    $crate::testkit::run_leases::one_sub_under_two_runs_is_one_account_byte_for_byte(&b).await
                }
                None => eprintln!("skipped: no run-lease broker available"),
            }
        }
        #[tokio::test]
        async fn never_answers_an_email_person() {
            match $make().await {
                Some(b) => {
                    $crate::testkit::run_leases::never_answers_an_email_person(&b).await
                }
                None => eprintln!("skipped: no run-lease broker available"),
            }
        }
        #[tokio::test]
        async fn a_run_that_ended_is_answered_to_the_meter_and_never_leased() {
            match $make().await {
                Some(b) => {
                    $crate::testkit::run_leases::a_run_that_ended_is_answered_to_the_meter_and_never_leased(&b).await
                }
                None => eprintln!("skipped: no run-lease broker available"),
            }
        }
        #[tokio::test]
        async fn an_ended_run_is_not_rebound_to_another_person_or_agent() {
            match $make().await {
                Some(b) => {
                    $crate::testkit::run_leases::an_ended_run_is_not_rebound_to_another_person_or_agent(&b).await
                }
                None => eprintln!("skipped: no run-lease broker available"),
            }
        }
        #[tokio::test]
        async fn an_ended_run_is_revived_by_the_same_agent_and_person_with_another_model() {
            match $make().await {
                Some(b) => {
                    $crate::testkit::run_leases::an_ended_run_is_revived_by_the_same_agent_and_person_with_another_model(&b).await
                }
                None => eprintln!("skipped: no run-lease broker available"),
            }
        }
        #[tokio::test]
        async fn an_ended_run_is_not_found_after_the_bound() {
            match $make_unkept().await {
                Some(b) => {
                    $crate::testkit::run_leases::an_ended_run_is_not_found_after_the_bound(&b).await
                }
                None => eprintln!("skipped: no run-lease broker available"),
            }
        }
    };
}

/// Generates one `#[tokio::test]` per `VaultStore` conformance case (ADR 0083, amended 2026-11-21;
/// decision row 114 of 2026-11-22). `$make` is an `async fn() -> Option<(S, FixedClock)>` returning
/// a fresh store **and the clock its 24-hour grace runs on** (`None` skips the suite). The clock is
/// the fixture's so a case proves the grace by moving it: no case sleeps. Each case uses owners and
/// names of its own and gives up after 60 s. The calling crate needs `tokio` (with `macros` and
/// `rt-multi-thread`) as a dev-dependency.
#[macro_export]
macro_rules! vault_store_conformance {
    ($make:path) => {
        $crate::vault_store_conformance!(@cases $make;
            put_then_get_round_trips a_name_is_written_at_v1_and_the_next_write_at_v2
            material_reads_back_byte_for_byte a_reference_the_store_does_not_hold_is_unknown
            a_superseded_version_reads_for_the_grace_and_is_refused_after
            the_current_version_never_expires purge_removes_only_the_versions_past_the_grace
            concurrent_puts_take_two_versions_and_lose_nothing owners_never_see_each_others_vault
            no_error_or_debug_text_shows_a_secret
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                match $make().await {
                    Some((store, clock)) => $crate::testkit::vault_store::$case(store, clock).await,
                    None => eprintln!("skipped: no vault store available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `AgentProvisioner` conformance case. `$make` is an
/// `async fn() -> Option<F>` returning a fresh, isolated
/// [`ProvisionerFixture`](provisioner::ProvisionerFixture) (`None` skips the suite). Each case gives
/// up after 30 s. The calling crate needs `tokio` (with `macros`, `rt` and `time`) as a
/// dev-dependency.
#[macro_export]
macro_rules! agent_provisioner_conformance {
    ($make:path) => {
        $crate::agent_provisioner_conformance!(@cases $make;
            the_first_call_makes_the_agent_and_returns_it_ready
            two_first_calls_at_once_make_one_agent
            a_second_call_makes_nothing_more
            a_suspended_agent_is_resumed_and_the_call_waits_for_ready
            another_owners_agent_is_never_touched
            state_never_makes_an_agent
            suspend_and_delete_of_an_absent_agent_change_nothing
            a_deleted_agent_is_made_again
            route_stays_with_its_backend_and_owner
            a_dropped_call_leaves_the_agent_coming_up_and_the_next_call_finds_it
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test]
            async fn $case() {
                match $make().await {
                    Some(fixture) => {
                        tokio::time::timeout(
                            ::std::time::Duration::from_secs(30),
                            $crate::testkit::provisioner::$case(fixture),
                        )
                        .await
                        .expect("conformance case timed out");
                    }
                    None => eprintln!("skipped: no provisioner available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `AccountErase` conformance case (ADR 0098). `$make` is an
/// `async fn() -> Option<W>` returning a fresh [`EraseWorld`](account_erase::EraseWorld): the adapter and
/// the means to seed and read the records it erases (`None` skips the suite). Each case uses people of
/// its own and gives up after 60 s. The calling crate needs `tokio` (with `macros` and
/// `rt-multi-thread`) as a dev-dependency.
#[macro_export]
macro_rules! account_erase_conformance {
    ($make:path) => {
        $crate::account_erase_conformance!(@cases $make;
            everything_of_the_person_is_gone_and_nothing_of_another_is_touched
            a_person_with_a_running_job_is_refused_and_nothing_changes
            a_neighbours_running_job_does_not_block_the_erase
            only_the_minimal_kept_records_remain
            a_person_without_usage_has_no_kept_until
            a_late_result_for_an_erased_thread_is_dropped_and_counted
            a_second_erase_is_not_found_and_touches_nobody
            a_keep_of_zero_days_is_refused_and_changes_nothing
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                match $make().await {
                    Some(world) => $crate::testkit::account_erase::$case(world).await,
                    None => eprintln!("skipped: no account-erase adapter available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `EntitlementSource` conformance case. `$make` is an
/// `async fn() -> Option<F>` returning a fresh, isolated
/// [`EntitlementFixture`](entitlement::EntitlementFixture) (`None` skips the suite). Each case gives
/// up after 10 s. The calling crate needs `tokio` (with `macros`, `rt` and `time`) as a
/// dev-dependency.
#[macro_export]
macro_rules! entitlement_conformance {
    ($make:path) => {
        $crate::entitlement_conformance!(@cases $make;
            an_active_person_is_active
            a_lapsed_person_is_lapsed_since_the_moment
            a_person_the_source_never_heard_of_is_unknown
            a_forgotten_person_is_unknown_again
            a_lapse_and_a_renewal_show_on_the_next_read
            a_read_asks_about_that_person_and_no_other
            an_unavailable_source_is_transient_and_names_nobody
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test]
            async fn $case() {
                match $make().await {
                    Some(fixture) => {
                        tokio::time::timeout(
                            ::std::time::Duration::from_secs(10),
                            $crate::testkit::entitlement::$case(fixture),
                        )
                        .await
                        .expect("conformance case timed out");
                    }
                    None => eprintln!("skipped: no entitlement source available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `ProjectPayer` conformance case. `$make` is an
/// `async fn() -> Option<F>` returning a fresh, isolated
/// [`ProjectPayerFixture`](project_payer::ProjectPayerFixture) (`None` skips the suite). Each case gives
/// up after 10 s. The calling crate needs `tokio` (with `macros`, `rt` and `time`) as a
/// dev-dependency.
#[macro_export]
macro_rules! project_payer_conformance {
    ($make:path) => {
        $crate::project_payer_conformance!(@cases $make;
            a_statement_arrives_whole
            each_failure_has_its_class
            nothing_used_is_an_empty_list
            a_bill_is_one_owners_one_currencys_and_one_months
            an_outage_is_no_empty_bill
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test]
            async fn $case() {
                match $make().await {
                    Some(fixture) => {
                        tokio::time::timeout(
                            ::std::time::Duration::from_secs(10),
                            $crate::testkit::project_payer::$case(fixture),
                        )
                        .await
                        .expect("conformance case timed out");
                    }
                    None => eprintln!("skipped: no payer available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `PlatformClientCertificates` conformance case. `$make` is an
/// `async fn() -> Option<F>` returning a fresh, isolated
/// [`PlatformClientCertificatesFixture`](platform_client_certificates::PlatformClientCertificatesFixture)
/// (`None` skips the suite). Each case gives up after 10 s. The calling crate needs `tokio` (with
/// `macros`, `rt` and `time`) as a dev-dependency.
#[macro_export]
macro_rules! platform_client_certificates_conformance {
    ($make:path) => {
        $crate::platform_client_certificates_conformance!(@cases $make;
            a_certificate_is_valid_now_and_complete
            an_error_means_no_identity_and_is_classified
            a_certificate_that_has_lapsed_is_never_answered
            a_renewal_is_a_new_certificate
            a_certificate_shows_no_key
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test]
            async fn $case() {
                match $make().await {
                    Some(fixture) => {
                        tokio::time::timeout(
                            ::std::time::Duration::from_secs(10),
                            $crate::testkit::platform_client_certificates::$case(fixture),
                        )
                        .await
                        .expect("conformance case timed out");
                    }
                    None => eprintln!("skipped: no certificate source available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `CloudAgents` conformance case (ADR 0131). `$make` is a
/// `fn() -> C` that returns a fresh implementation with no agent and no limit of its own.
#[macro_export]
macro_rules! cloud_agents_conformance {
    ($make:path) => {
        $crate::cloud_agents_conformance!(@cases $make;
            a_created_agent_is_listed_with_its_form an_owner_lists_only_their_own
            an_owner_cannot_delete_another_owners_agent the_limit_refuses_and_a_delete_frees_a_place
            no_limit_refuses_nothing an_existing_id_is_kept_and_an_absent_one_is_not_found
            an_update_changes_the_form_and_keeps_the_id);
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test]
            async fn $case() {
                $crate::testkit::cloud_agents::$case($make()).await;
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `AgentStarts` conformance case (ADR 0155). `$make` is a
/// `fn() -> S` that returns a fresh implementation whose platform has no agent.
#[macro_export]
macro_rules! agent_starts_conformance {
    ($make:path) => {
        #[tokio::test]
        async fn a_start_is_said_phase_by_phase_until_the_agent_runs() {
            $crate::testkit::agent_starts::a_start_is_said_phase_by_phase_until_the_agent_runs(
                $make(),
            )
            .await;
        }
        #[tokio::test]
        async fn an_absent_agent_and_another_one_do_not_start() {
            $crate::testkit::agent_starts::an_absent_agent_and_another_one_do_not_start($make())
                .await;
        }
    };
}

/// Generates one `#[tokio::test]` per `CloudAgentStore` conformance case (ADR 0131). `$make` is a
/// `fn() -> S` that returns a fresh, empty store.
#[macro_export]
macro_rules! cloud_agent_store_conformance {
    ($make:path) => {
        $crate::cloud_agent_store_conformance!(@cases $make;
            a_row_reads_back_for_its_owner_alone an_id_that_exists_is_refused
            a_delete_is_the_owners_alone the_lock_is_one_at_a_time_per_person
            a_waiting_lock_takes_the_place_when_the_first_ends
            an_update_replaces_the_form_of_the_owners_row_alone
            a_forms_skills_are_kept_whole_and_replaced_by_an_update
            the_digest_of_the_last_write_is_kept_beside_the_form
            find_answers_the_owner_and_the_form_of_an_id the_people_are_the_owners_of_the_rows_each_once);
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test]
            async fn $case() {
                $crate::testkit::cloud_agent_store::$case($make()).await;
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `CloudAgentSharing` conformance case. `$make` is a `fn() -> S` that
/// returns a fresh, empty store of cloud agents and their invitations.
#[macro_export]
macro_rules! cloud_agent_sharing_conformance {
    ($make:path) => {
        $crate::cloud_agent_sharing_conformance!(@cases $make;
            an_accepted_invitation_makes_a_member an_invitation_is_good_for_one_person
            what_cannot_be_accepted_is_one_answer a_member_does_not_spend_another_invitation
            a_revoked_member_is_out only_the_creator_invites_and_lists
            an_agent_has_so_many_invitations a_deleted_agent_has_no_members
            an_erase_ends_the_memberships_of_one_person the_chosen_members_use_an_agent
            everyone_of_the_account_uses_an_agent only_the_maker_opens_an_agent
            what_is_erased_is_open_to_nobody);
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test]
            async fn $case() {
                $crate::testkit::cloud_agent_sharing::$case($make()).await;
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `ChatDocuments` conformance case. `$make` is a `fn() -> U` that returns a
/// [`ChatDocumentsUnderTest`](crate::testkit::chat_documents::ChatDocumentsUnderTest) with no documents.
#[macro_export]
macro_rules! chat_documents_conformance {
    ($make:path) => {
        $crate::chat_documents_conformance!(@cases $make;
            a_kept_file_is_found_in_its_chat_alone a_file_can_be_handed_over_again
            a_file_that_cannot_be_read_is_said_so a_file_with_a_payer_is_kept an_erase_takes_one_chats_documents
            a_service_that_is_away_is_an_error);
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test]
            async fn $case() {
                $crate::testkit::chat_documents::$case($make()).await;
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `ProjectDocuments` conformance case. `$make` is a `fn() -> U` that returns a
/// [`DocumentsUnderTest`](crate::testkit::project_documents::DocumentsUnderTest) with no documents.
#[macro_export]
macro_rules! project_documents_conformance {
    ($make:path) => {
        $crate::project_documents_conformance!(@cases $make;
            an_erase_takes_one_projects_documents an_erase_can_be_asked_again
            a_service_that_is_away_is_an_error);
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test]
            async fn $case() {
                $crate::testkit::project_documents::$case($make()).await;
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `ProjectStore` conformance case. `$make` is a `fn() -> S` that returns a
/// fresh, empty store.
#[macro_export]
macro_rules! project_store_conformance {
    ($make:path) => {
        $crate::project_store_conformance!(@cases $make;
            a_project_reads_back_whole a_refused_change_keeps_nothing
            a_person_has_the_projects_they_are_in a_digest_finds_its_project
            a_deleted_project_is_gone one_of_many_takes_an_invitation
            an_erase_leaves_no_row_of_the_person a_project_of_an_account_is_found_by_it);
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test]
            async fn $case() {
                $crate::testkit::project_store::$case($make()).await;
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `ModelKeyStore` conformance case. `$make` is a `fn() -> S` that returns a
/// fresh, empty store.
#[macro_export]
macro_rules! model_key_store_conformance {
    ($make:path) => {
        $crate::model_key_store_conformance!(@cases $make;
            a_row_reads_back_for_its_owner_alone
            a_put_replaces_the_row_and_keeps_the_cap_and_the_last_use
            a_change_reaches_the_owners_row_alone
            a_delete_is_the_owners_alone_and_the_trail_stays
            the_trail_is_the_owners_and_oldest_first
            an_erase_removes_the_owners_rows_and_trail_alone
            a_vault_id_is_made_once_and_is_the_owners_alone
            an_erase_forgets_the_vault_id an_erase_with_no_key_service_takes_only_what_never_held_a_key the_lock_is_one_at_a_time_per_person
            a_debt_has_an_id_and_only_the_ids_named_are_cleared);
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test]
            async fn $case() {
                $crate::testkit::model_keys::$case($make()).await;
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `AccountSharing` conformance case (ADR 0152). `$make` is an
/// `async fn() -> Option<S>` returning a fresh, isolated store (`None` skips the suite).
#[macro_export]
macro_rules! account_sharing_conformance {
    ($make:path) => {
        $crate::account_sharing_conformance!(@cases $make;
            an_account_nobody_set_says_nothing
            the_last_setting_of_an_account_stands_and_is_its_own
            concurrent_sets_of_one_account_leave_one
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                match $make().await {
                    Some(store) => $crate::testkit::account_sharing::$case(store).await,
                    None => eprintln!("skipped: no store of what accounts allow available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `ProfileAssignments` conformance case (issue #282). `$make` is an
/// `async fn() -> Option<S>` returning a fresh, isolated store (`None` skips the suite).
#[macro_export]
macro_rules! profiles_conformance {
    ($make:path) => {
        $crate::profiles_conformance!(@cases $make;
            an_assignment_is_the_persons_only_and_assigning_again_replaces_it
            concurrent_assigns_of_one_person_leave_one_row
            unassign_takes_the_profile_away_once
            the_assignment_list_is_newest_first
            erase_person_removes_the_row_of_that_person_only
            nothing_printed_names_the_person
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                match $make().await {
                    Some(store) => $crate::testkit::profiles::$case(store).await,
                    None => eprintln!("skipped: no store of profile assignments available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `KeyPledges` conformance case (ADR 0141). `$make` is an
/// `async fn() -> Option<_>` (`None` skips the suite).
#[macro_export]
macro_rules! key_pledges_conformance {
    ($make:path) => {
        $crate::key_pledges_conformance!(@cases $make;
            a_pledge_reads_back_whole_and_only_for_its_owner
            the_highest_revision_wins
            writers_at_once_leave_the_highest_revision
            a_person_keeps_so_many_and_no_more
            remove_takes_one_key_of_one_person
            erase_person_takes_that_persons_only
            nothing_printed_holds_a_statement
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                match $make().await {
                    Some(made) => $crate::testkit::key_pledges::$case(made).await,
                    None => eprintln!("skipped: no store of pledges available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `KeyPayer` conformance case (ADR 0141). `$make` is an `async fn() -> Option<F>`
/// returning a fresh, isolated [`KeyPayerFixture`](key_payer::KeyPayerFixture) (`None` skips the suite).
#[macro_export]
macro_rules! key_payer_conformance {
    ($make:path) => {
        $crate::key_payer_conformance!(@cases $make;
            a_statement_arrives_whole
            a_check_says_whether_a_statement_holds
            each_failure_has_its_class
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                match $make().await {
                    Some(made) => $crate::testkit::key_payer::$case(made).await,
                    None => eprintln!("skipped: no payer available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `SkillLibrary` conformance case (ADR 0140). `$make` is an
/// `async fn() -> Option<S>` (`None` skips the suite).
#[macro_export]
macro_rules! skill_library_conformance {
    ($make:path) => {
        $crate::skill_library_conformance!(@cases $make;
            a_saved_skill_reads_back_whole_and_only_for_its_owner
            the_room_and_the_name_are_kept
            writers_at_once_keep_to_the_room
            a_change_needs_the_revision_that_was_read
            a_page_is_ordered_filtered_and_counted
            erase_person_removes_the_skills_of_that_person_only
            nothing_printed_holds_a_word_of_a_skill
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                match $make().await {
                    Some(store) => $crate::testkit::skill_library::$case(store).await,
                    None => eprintln!("skipped: no skill library available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per `Meter` conformance case (issue #282). `$make` is an
/// `async fn() -> Option<S>` returning a fresh, isolated store that is a `ThreadStore` (`None` skips the suite).
#[macro_export]
macro_rules! meters_conformance {
    ($make:path) => {
        $crate::meters_conformance!(@cases $make;
            the_messages_meter_counts_the_persons_messages_in_the_window
            the_tokens_meter_sums_the_persons_tokens_of_the_month
            the_sandbox_time_meter_sums_the_persons_seconds_of_the_day_and_the_month
            the_runs_meter_is_enforced_by_the_store_and_reads_nothing
            every_meter_knows_one_resource the_threads_meter_counts_the_persons_threads
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                match $make().await {
                    Some(store) => $crate::testkit::meters::$case(store).await,
                    None => eprintln!("skipped: no store available"),
                }
            }
        )*
    };
}

/// Generates one `#[tokio::test]` per [`RateLimiter`](crate::RateLimiter) conformance case. `$make` is an
/// `async fn() -> Option<L>` returning a limiter over a store that other cases may share (the cases make keys of their
/// own); `None` skips the suite. The calling crate needs `tokio` (with `macros` and `rt`) as a dev-dependency.
#[macro_export]
macro_rules! rate_limiter_conformance {
    ($make:path) => {
        $crate::rate_limiter_conformance!(@cases $make;
            a_new_key_starts_full_and_then_refuses a_refusal_takes_no_token a_bucket_refills_with_time
            a_bucket_never_holds_more_than_its_rate an_earlier_instant_mints_no_token keys_are_independent
            racing_takes_allow_exactly_the_bucket a_bad_key_is_refused
            a_take_of_several_tokens_is_all_or_nothing a_bucket_refills_at_its_own_rate_up_to_its_capacity
            a_refusal_of_a_big_take_waits_for_all_its_tokens a_debt_is_always_taken_and_bounded_by_the_capacity
            a_refusal_in_debt_waits_for_the_debt a_refund_gives_tokens_back_up_to_the_capacity
            a_bucket_or_a_take_that_cannot_be_served_is_refused racing_charges_lose_nothing
        );
    };
    (@cases $make:path; $($case:ident)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                match $make().await {
                    Some(limiter) => $crate::testkit::rate_limit::$case(limiter).await,
                    None => eprintln!("skipped: no rate limiter available"),
                }
            }
        )*
    };
}
