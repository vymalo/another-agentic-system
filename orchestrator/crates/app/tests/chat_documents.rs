//! The files people send in a chat, for agents that read them with tools (ADR 0142): a document goes to the document service
//! and the agent gets a line that names it; everything else goes as before; and what the service has goes with the chat.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::sync::Arc;
use std::time::Duration;

use orch_app::{
    App, AppConfig, ChatDocumentService, Dispatcher, Inbound, NewThread, Permission, Policy,
    RoleGrant,
};
use orch_core::{
    AgentId, AgentTarget, Input, KnownExtension, MessagePart, ThreadId, ThreadState, UserId,
};
use orch_ports::memory::{
    Call, MemoryChatDocuments, MemoryPersonFiles, MemoryStore, MemoryWakeup, ScriptedAgent,
    ScriptedModel, SeqIds,
};
use orch_ports::{FixedRegistry, PortSet, Principal, Role, SystemClock};
use support::*;
use tokio_util::sync::CancellationToken;

type Ports = PortSet<
    MemoryStore,
    MemoryWakeup,
    ScriptedAgent,
    SystemClock,
    SeqIds,
    ScriptedModel,
    FixedRegistry,
    orch_ports::RefuseAll,
    orch_ports::NoArtifacts,
    orch_ports::NoUserTools,
    MemoryPersonFiles,
>;

const CHAT: ThreadId = ThreadId(uuid::Uuid::from_u128(0xd0c5));
const PDF: &[u8] = b"%PDF-1.7 one\x0ctwo\x0c ";
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n0000";
const WORD: &[u8] = b"PK\x03\x04\0\xff";

struct Rig {
    w: World,
    app: Arc<App<Ports>>,
    documents: MemoryChatDocuments,
}

impl Rig {
    fn new(extensions: &[KnownExtension]) -> Self {
        Self::with(extensions, true)
    }

    fn with(extensions: &[KnownExtension], on: bool) -> Self {
        Self::reading(extensions, on, false)
    }

    /// With `pictures`, a model of the service reads pictures.
    fn reading(extensions: &[KnownExtension], on: bool, pictures: bool) -> Self {
        let w = World::new();
        w.agent.set_extensions("plain", extensions);
        let documents = MemoryChatDocuments::new();
        let mut grant = RoleGrant::user();
        grant.permissions.insert(Permission::ThreadDelete);
        let role = Role::new("user");
        let cfg = AppConfig {
            stream_poll: Duration::from_millis(100),
            policy: Policy::new([(role.clone(), grant)].into(), Some(role)).unwrap(),
            chat_documents: on
                .then(|| ChatDocumentService::new(documents.clone()).with_pictures(pictures)),
            ..AppConfig::default()
        };
        let ports = PortSet {
            artifacts: orch_ports::NoArtifacts,
            store: w.store.clone(),
            wakeup: w.wakeup.clone(),
            agents: w.agent.clone(),
            clock: SystemClock,
            ids: w.ids.clone(),
            model: w.model.clone(),
            auth: orch_ports::RefuseAll,
            registry: directory().fixed_registry(),
            user_tools: orch_ports::NoUserTools::off(),
            files: MemoryPersonFiles::new(),
        };
        let app = Arc::new(App::new(ports, directory(), cfg).expect("a valid gate"));
        Rig { w, app, documents }
    }

    async fn upload(&self, name: &str, bytes: &[u8]) -> MessagePart {
        let kept = self
            .app
            .store_person_file(&alice_p(), CHAT, Some(name), None, bytes)
            .await
            .unwrap();
        MessagePart::File {
            sha256: kept.sha256,
            size: kept.size,
            media_type: kept.media_type,
            filename: kept.filename,
        }
    }

    /// Alice starts the chat with these files, and the agent answers. The words and the names of the files it got.
    async fn send(&self, files: &[(&str, &[u8])]) -> (String, Vec<String>) {
        let mut parts = Vec::new();
        for (name, bytes) in files {
            parts.push(self.upload(name, bytes).await);
        }
        let new = NewThread {
            title: None,
            target: AgentTarget {
                agent_id: AgentId::new("plain"),
                release: None,
            },
            text: "look at this".to_owned(),
        };
        let inbound = Inbound {
            parts,
            ..Inbound::default()
        };
        self.app
            .create_thread_as(&alice_p(), CHAT, new, inbound)
            .await
            .unwrap();
        self.run().await;
        self.last_send()
    }

    async fn run(&self) {
        let token = CancellationToken::new();
        let running =
            tokio::spawn(Dispatcher::new(Arc::clone(&self.app), fast(), "d1").run(token.clone()));
        eventually("the turn is over", || async {
            let state = self.app.get_thread(&alice(), CHAT).await.unwrap().state;
            matches!(state, ThreadState::Done | ThreadState::Failed).then_some(())
        })
        .await;
        token.cancel();
        running.await.unwrap();
    }

    fn last_send(&self) -> (String, Vec<String>) {
        let sends = self.w.agent.sends().into_iter();
        sends
            .rev()
            .find_map(|call| match call {
                Call::Send(call) => {
                    let names = call.files.iter().map(|f| f.filename.clone().unwrap());
                    Some((call.text, names.collect()))
                }
                _ => None,
            })
            .expect("a send")
    }
}

fn alice_p() -> Principal {
    Principal {
        subject: None,
        roles: [Role::new("user")].into(),
        ..Principal::of(UserId::new("alice@example.com"))
    }
}

const TOOLS: &[KnownExtension] = &[KnownExtension::ThreadTools];

#[tokio::test]
async fn a_document_goes_to_the_service_and_the_agent_is_told_how_to_read_it() {
    let r = Rig::new(TOOLS);
    let (text, files) = r
        .send(&[
            ("Übersicht \"1\".pdf", PDF),
            ("photo.png", PNG),
            ("a.docx", WORD),
        ])
        .await;
    // the person's own words first, then a line for each document, and none of its text
    assert!(text.starts_with("look at this\n\n<document "), "{text}");
    assert!(
        text.contains("<document file=\"Übersicht _1_.pdf\" pages=\"3\" pages-without-text=\"1\">"),
        "{text}"
    );
    assert!(
        text.contains("chat-documents tools: overview first"),
        "{text}"
    );
    assert!(!text.contains("one"), "{text}");
    // one the service cannot read is said so, and is no failure of the message
    assert!(
        text.contains("<document file=\"a.docx\">\nThe document tools cannot read"),
        "{text}"
    );
    // a picture is no document
    assert_eq!(files, ["photo.png"]);
    assert_eq!(r.documents.names(CHAT), ["Übersicht \"1\".pdf"]);
}

#[tokio::test]
async fn an_agent_without_the_tools_and_a_deployment_without_the_service_get_the_file() {
    for r in [Rig::new(&[]), Rig::with(TOOLS, false)] {
        let sent = r.send(&[("a.pdf", PDF)]).await;
        assert_eq!(sent, ("look at this".to_owned(), vec!["a.pdf".to_owned()]));
        assert_eq!(r.documents.hand_overs(), 0);
    }
}

#[tokio::test]
async fn a_person_may_attach_what_the_agent_takes_and_what_it_reads_with_the_tools() {
    let docx = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
    let types = async |r: Rig| {
        let (alice, plain) = (alice_p(), AgentId::new("plain"));
        let agent = r.app.describe_agent(&alice, &plain).await;
        let card = agent.unwrap().unwrap().card.unwrap();
        r.app.file_types_for(&card)
    };
    let refs = KnownExtension::FileRefs;
    let own = Rig::with(&[refs], true);
    own.w.agent.set_input_modes("plain", &["image/png"]);
    let takes = types(own).await.unwrap();
    assert_eq!(takes, ["image/png"]);

    let both = Rig::new(&[refs, KnownExtension::ThreadTools]);
    both.w.agent.set_input_modes("plain", &["image/png"]);
    let both = types(both).await.unwrap();
    assert_eq!(both[..takes.len()], takes);
    assert_eq!(both.iter().filter(|t| *t == docx).count(), 1);
    // an agent that takes no file reads documents, and is sent no picture
    let read = types(Rig::new(&[KnownExtension::ThreadTools])).await;
    let read = read.unwrap();
    assert!(read.iter().any(|t| t == docx) && !read.iter().any(|t| t.starts_with("image/")));
    assert_eq!(
        types(Rig::with(&[KnownExtension::ThreadTools], false)).await,
        None
    );
}

#[tokio::test]
async fn a_service_that_is_away_never_fails_the_message() {
    let r = Rig::new(&[KnownExtension::ThreadTools, KnownExtension::FileRefs]);
    r.w.agent.set_input_modes("plain", &["application/pdf"]);
    r.documents.set_unavailable(true);
    let (text, files) = r.send(&[("a.pdf", PDF), ("b.docx", WORD)]).await;
    // the agent takes a PDF itself; a Word file it cannot take is named
    assert_eq!(files, ["a.pdf"]);
    assert!(text.contains("<document file=\"b.docx\">"), "{text}");
    assert!(text.contains("to try again"), "{text}");
    // the next time an agent asks, both are handed over
    r.documents.set_unavailable(false);
    let thread = r.app.thread_for_tools(CHAT).await.unwrap().unwrap();
    assert!(r.app.has_chat_documents(&thread).await.unwrap());
    r.app.hand_over_documents(&thread).await.unwrap();
    assert_eq!(r.documents.names(CHAT), ["a.pdf"]);
    // and what is there is not sent again
    let before = r.documents.hand_overs();
    r.app.hand_over_documents(&thread).await.unwrap();
    // the Word file alone: the service cannot read it, so it never has it
    assert_eq!(r.documents.hand_overs(), before + 1);
}

#[tokio::test]
async fn a_second_message_brings_its_own_document_and_a_chat_of_words_has_no_tools() {
    let r = Rig::new(TOOLS);
    let (text, _) = r.send(&[]).await;
    assert_eq!(text, "look at this");
    let thread = r.app.thread_for_tools(CHAT).await.unwrap().unwrap();
    assert!(!r.app.has_chat_documents(&thread).await.unwrap());

    let part = r.upload("notes.md", b"# Plan").await;
    let input = Input::UserMessage {
        parts: vec![part],
        user: UserId::new("alice@example.com"),
        text: "and this".to_owned(),
        message_id: None,
        run_id: None,
        origin: orch_core::Origin::Agui,
        catalog: None,
        mentions: Vec::new(),
        tier: None,
        tier_cap: None,
        network: orch_core::NetworkPin::default(),
        locale: None,
        pick: None,
        signed_prompt: None,
        client: None,
        subject: None,
        edge: None,
    };
    r.app.submit(&alice_p(), CHAT, input, None).await.unwrap();
    r.run().await;
    let (text, files) = r.last_send();
    assert!(
        text.starts_with("and this\n\n<document file=\"notes.md\" pages=\"1\">"),
        "{text}"
    );
    assert!(files.is_empty());
    let thread = r.app.thread_for_tools(CHAT).await.unwrap().unwrap();
    assert!(r.app.has_chat_documents(&thread).await.unwrap());
}

#[tokio::test]
async fn what_the_service_has_goes_with_the_files_and_with_the_chat() {
    let r = Rig::new(TOOLS);
    r.send(&[("a.pdf", PDF)]).await;
    assert_eq!(r.documents.names(CHAT), ["a.pdf"]);
    // a service that is away does not lose the erase: the person is told, and asks again
    r.documents.set_unavailable(true);
    assert!(r.app.delete_person_files(&alice_p(), CHAT).await.is_err());
    r.documents.set_unavailable(false);
    r.app.delete_person_files(&alice_p(), CHAT).await.unwrap();
    assert!(r.documents.names(CHAT).is_empty());

    r.upload("a.pdf", PDF).await;
    let thread = r.app.thread_for_tools(CHAT).await.unwrap().unwrap();
    r.app.hand_over_documents(&thread).await.unwrap();
    assert_eq!(r.documents.names(CHAT), ["a.pdf"]);
    r.app.delete_thread(&alice_p(), CHAT).await.unwrap();
    assert!(r.documents.names(CHAT).is_empty());
    // one that was being handed over while the chat was deleted leaves nothing
    r.upload("a.pdf", PDF).await;
    r.app.hand_over_documents(&thread).await.unwrap();
    assert!(r.documents.names(CHAT).is_empty());
}

/// A picture that is also UTF-8, which is all the service in memory reads.
const WEBP: &[u8] = b"RIFF\x04\0\0\0WEBPVP8 ";

#[tokio::test]
async fn a_picture_goes_to_the_agent_and_to_the_service_where_it_has_them_read() {
    let r = Rig::reading(TOOLS, true, true);
    let (text, files) = r.send(&[("photo.webp", WEBP), ("a.pdf", PDF)]).await;
    // the agent sees the picture itself, and its message says nothing of the service
    assert_eq!(files, ["photo.webp"]);
    assert!(!text.contains("photo"), "{text}");
    eventually("the picture is handed over", || async {
        (r.documents.names(CHAT).len() == 2).then_some(())
    })
    .await;
    // whoever sent them pays
    let alice = Some(UserId::new("alice@example.com"));
    assert_eq!(r.documents.payers(), [alice.clone(), alice]);

    // where no model reads them, a picture stays with the agent and nobody is named
    let off = Rig::new(TOOLS);
    off.send(&[("photo.webp", WEBP), ("a.pdf", PDF)]).await;
    let thread = off.app.thread_for_tools(CHAT).await.unwrap().unwrap();
    off.app.hand_over_documents(&thread).await.unwrap();
    assert_eq!(off.documents.names(CHAT), ["a.pdf"]);
    assert_eq!(off.documents.payers(), [None]);
}

#[tokio::test]
async fn a_picture_the_service_did_not_take_never_holds_the_message_and_goes_later() {
    let r = Rig::reading(TOOLS, true, true);
    r.documents.set_unavailable(true);
    let (text, files) = r.send(&[("photo.webp", WEBP)]).await;
    assert_eq!((text.as_str(), files.len()), ("look at this", 1));
    r.documents.set_unavailable(false);
    // its agents have the tools, and asking for the overview hands it over
    let thread = r.app.thread_for_tools(CHAT).await.unwrap().unwrap();
    assert!(r.app.has_chat_documents(&thread).await.unwrap());
    r.app.hand_over_documents(&thread).await.unwrap();
    assert_eq!(r.documents.names(CHAT), ["photo.webp"]);
}

/// The next message of the chat, in words alone, and what the agent got with it.
async fn goes_on(r: &Rig, words: &str) -> (String, Vec<String>) {
    let input = Input::UserMessage {
        parts: Vec::new(),
        user: UserId::new("alice@example.com"),
        text: words.to_owned(),
        message_id: None,
        run_id: None,
        origin: orch_core::Origin::Agui,
        catalog: None,
        mentions: Vec::new(),
        tier: None,
        tier_cap: None,
        network: orch_core::NetworkPin::default(),
        locale: None,
        pick: None,
        signed_prompt: None,
        client: None,
        subject: None,
        edge: None,
    };
    r.app.submit(&alice_p(), CHAT, input, None).await.unwrap();
    r.run().await;
    r.last_send()
}

fn hash_of(part: &MessagePart) -> String {
    part.file_sha256().unwrap().to_owned()
}

/// Uploads a newer version and puts it in the place of `old`.
async fn replaces(r: &Rig, old: &str, name: &str, bytes: &[u8]) -> String {
    let new = hash_of(&r.upload(name, bytes).await);
    let id = format!("file-{CHAT}-{new}").parse().unwrap();
    r.app.replace_my_file(&alice_p(), old, id).await.unwrap();
    new
}

#[tokio::test]
async fn the_next_message_brings_the_newer_version_of_a_replaced_document() {
    let r = Rig::new(TOOLS);
    r.send(&[("plan.pdf", PDF)]).await;
    let old = hash_of(&r.upload("plan.pdf", PDF).await);
    let new = replaces(&r, &old, "plan 2.pdf", b"%PDF-1.7 three\x0c ").await;

    let thread = r.app.thread_for_tools(CHAT).await.unwrap().unwrap();
    let named: Vec<String> = r
        .app
        .chat_files(&thread)
        .await
        .unwrap()
        .files
        .into_iter()
        .map(|file| file.sha256)
        .collect();
    assert_eq!(named, [new], "the chat shows the newer version alone");
    assert!(
        r.documents.names(CHAT).is_empty(),
        "the text of the older one is erased"
    );

    let (text, files) = goes_on(&r, "and now?").await;
    assert!(
        text.starts_with("and now?\n\n<replaced-file file=\"plan 2.pdf\">"),
        "{text}"
    );
    assert!(
        text.contains("<document file=\"plan 2.pdf\" pages="),
        "{text}"
    );
    assert!(files.is_empty());
    assert_eq!(r.documents.names(CHAT), ["plan 2.pdf"]);
}

#[tokio::test]
async fn the_next_message_brings_a_replaced_picture_itself() {
    let r = Rig::new(&[KnownExtension::ThreadTools, KnownExtension::FileRefs]);
    r.send(&[("chart.png", PNG)]).await;
    let old = hash_of(&r.upload("chart.png", PNG).await);
    let second = [PNG, b"2".as_slice()].concat();
    replaces(&r, &old, "chart.png", &second).await;
    let (text, files) = goes_on(&r, "better?").await;
    assert!(
        text.contains("<replaced-file file=\"chart.png\">"),
        "{text}"
    );
    assert_eq!(files, ["chart.png"]);
}

#[tokio::test]
async fn a_service_that_is_away_keeps_the_file_so_that_it_can_be_removed_later() {
    let r = Rig::new(TOOLS);
    r.send(&[("a.pdf", PDF)]).await;
    let sha256 = hash_of(&r.upload("a.pdf", PDF).await);
    r.documents.set_unavailable(true);
    assert!(r.app.delete_my_file(&alice_p(), &sha256).await.is_err());
    r.documents.set_unavailable(false);
    assert_eq!(r.app.delete_my_file(&alice_p(), &sha256).await.unwrap(), 1);
    assert!(r.documents.names(CHAT).is_empty());
    assert_eq!(r.app.delete_my_file(&alice_p(), &sha256).await.unwrap(), 0);
}
