# orch-app: utility calls and small jobs

A thread's title, description and suggestions are asked of the model with the signed prompt of the thread's latest message (`App::post_message` and `stop_and_send` take it as a trailing `Option<SignedPrompt>`). A thread with none makes no call (one debug line); an expired prompt is skipped silently; a refused one logs one warning (ADR 0123).

## Small jobs count for the person (ADR 0065)

- The title and description calls use `ChatModel::answer` and sum the tokens of every answer that came back (`Meter`).
- Before the job's own commit, `Dispatcher::count_small_job` applies one `Input::UtilityUsage` of kind `title` or `description`, job id `<kind>:<outbox row id>`, key `usage:<kind>:<outbox row id>`. The ledger then holds a row of that kind for the thread's owner.
- A job is counted once; a failed call counts nothing; a declined answer counts; a model reporting no tokens writes nothing. Suggestions are not counted (not a ledger kind).
- A crash between the usage commit and the job's commit leaves tokens counted and the retried row's second call uncounted: the count errs low. Test: `tests/small_jobs_usage.rs`.
