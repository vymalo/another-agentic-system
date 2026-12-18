# A2A extension: UI catalog (v1): The plan (8 of 13)

[All parts](../the-plan.md)

**What an agent sends.** The whole surface each time: a `createSurface` and an `updateComponents` with the changed components (or all of
them), under one id. The size of what the client reads is that of the last copy ([rule 2](../a-surface-sent-again/1-the-catalog-continued.md#a-surface-sent-again)). The orchestrator's
replay of a surface is capped at 256 KiB of the operations that are **alive** ([`agui.md`](../../agui/a2ui-generative-ui/the-envelope-check-2.md#surfaces-in-the-projection)): the copies a
later `createSurface` made dead are dropped, so a plan that is sent very many times is still replayed as its newest copy. Only one copy that
itself is over 256 KiB stops, which a payload of at most 64 KiB makes hard to reach without many `updateDataModel` or `updateComponents`
since the last `createSurface`. A surface that stopped is shown again by the next `createSurface` whose copy fits.
