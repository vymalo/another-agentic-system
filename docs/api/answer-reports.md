# Answer reports

A person can report an answer they found bad. The report carries the question and the answer text, so the support staff can judge it without asking the person for the text. It is kept 90 days and then deleted.

## What a report holds

| Member | Meaning |
|---|---|
| `questionText`, `answerText` | Always sent, at most 64 KiB each. The person sees both before they send. |
| `kind` | The reason chip: `wrong`, `harmful`, `unhelpful` or `other`. |
| `note` | Optional, at most 500 characters. |
| `home` | `cloud` for a thread of the orchestrator, `device` for a thread on the person's own computer. |
| `threadId` | Required for `cloud`, and the caller must own the thread. Absent for `device`. |
| `seq`, `runId`, `model`, `billingId` | Optional ids that name the answer, each at most 200 characters. |

The procedure is `reportAnswer`. It needs `thread.read` and answers 201 with `{id}`.

| Answer | When |
|---|---|
| 404 | A `cloud` thread that is not the caller's, or does not exist. |
| 422 | A note over 500 characters, a text that is empty or too long, an unknown `home` or `kind`, a `cloud` report with no thread, or a `device` report that names one. |
| 400 | A body that is not JSON, lacks a text member or has an unknown member. |

## What happens to a report

- It is kept 90 days from its creation, then removed by the inbox sweep's pass. That pass already runs on a timer, so this adds none. The age is fixed. `retention.inboxDays` does not change it.
- Erasing the person's account deletes their reports at once.
- Nothing reads the text except the support staff, through the staff console, and each read is audited there. It is not training data and not an analytics event.
- The counter `answer_reports_total{home,kind}` counts reports and nothing else. The counter `retention_removed_total{class="answer_reports"}` counts the removals.
