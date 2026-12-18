# The plan's announcer

The plan in the conversation holds a polite status region (`role="status"`) that says **"Plan updated: 2 of 5 done"**. "N of M" is the **sum** over every `Checklist` of the surface: the items done, and the items not dropped. It says "Plan updated" when there is none.

It speaks after the plan has changed and has been **quiet for 0.8 s**, and at the latest **5 s** after the burst began. So a burst is one announcement with the last state, and a plan updated more often than every 0.8 s is still announced. Only the newest drawing is announced. A plan that changes within **1 s** of the client first drawing it is still arriving. That happens in a replay, or in a transcript not yet switched to the thread. Nothing is said then.

It says nothing for the first copy the client draws. A thread opened later, or a client not showing the plan when the first copies came, draws it as it is. It says nothing for the words the agent streams, because the region reads the plan only. It says nothing when a copy changes nothing. What the client remembers to know that a plan changed is keyed by the thread and the plan's `surfaceId`. It belongs to the page, not the component. The message that draws a plan may be drawn again, when its run ends say, and a waiting announcement must survive.

![A plan updated twice, then a message of the person](../figures/plan.svg)
