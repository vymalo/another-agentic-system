//! The scripted model server passes the `ModelForwarder` suite the real adapter passes.
#![allow(missing_docs)]

use bytes::Bytes;
use orch_ports::memory::{ForwardStep, ScriptedForwarder};
use orch_ports::testkit::model_forwarder::ForwarderFixture;

struct Scripted(ScriptedForwarder);

impl ForwarderFixture for Scripted {
    type Forwarder = ScriptedForwarder;

    fn forwarder(&self) -> &ScriptedForwarder {
        &self.0
    }

    fn endpoint(&self) -> &str {
        "default"
    }

    fn will(&self, step: ForwardStep) {
        self.0.then(step);
    }

    fn release(&self) {
        self.0.release();
    }

    fn received(&self) -> Vec<Bytes> {
        self.0.calls().into_iter().map(|c| c.body).collect()
    }

    fn is_answering(&self) -> bool {
        self.0.open() > 0
    }
}

async fn make() -> Option<Scripted> {
    Some(Scripted(ScriptedForwarder::new("default")))
}

orch_ports::model_forwarder_conformance!(make);
