# Test hooks

`SqliteStore::forget_usage_ledger`, `forget_search_index` and `age_search_index` make the store behave as if the log predated the ledger or the index. They can also make it behave as if every thread had been indexed under an older fold version.

They are test hooks, not production paths: only the `forget` and `age` arguments of the conformance macros call them. Without them the cases that play an older log are skipped, and a skipped case is not a passing one.
