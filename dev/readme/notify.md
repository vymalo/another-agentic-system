# The notification scenario

Part of [Local development](../README.md). `cargo xtask dev e2e notify` proves a push notification from a thread's log to a device on the local stack (`notify` in `cargo xtask dev e2e-all`). The stack has a push service of its own, `mock-push`, which speaks https with a throwaway CA. What it checks and how to read the mock by hand: [`mock-push/README.md`](../mock-push/README.md).
