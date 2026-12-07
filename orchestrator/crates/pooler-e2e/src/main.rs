//! The command line of [`orch_pooler_e2e`]: one call, its assertions, and a line on stdout.
//! The environment names the orchestrator (`POOLER_E2E_URL`) and the person's token
//! (`POOLER_E2E_TOKEN`). The token is never printed.

use std::process::ExitCode;

use orch_pooler_e2e::{Fail, Url, bearer, execute};

fn env(name: &str) -> Result<String, Fail> {
    std::env::var(name).map_err(|_| format!("{name} is not set"))
}

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let outcome = async {
        let base =
            Url::parse(&env("POOLER_E2E_URL")?).map_err(|e| format!("POOLER_E2E_URL: {e}"))?;
        execute(&args, base, bearer(&env("POOLER_E2E_TOKEN")?)).await
    }
    .await;
    match outcome {
        Ok(line) => {
            println!("{line}");
            ExitCode::SUCCESS
        }
        Err(reason) => {
            eprintln!("pooler-e2e-client: {reason}");
            ExitCode::FAILURE
        }
    }
}
