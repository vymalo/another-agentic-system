# Answer reports

A person can report an answer they found bad. The report carries the question and the answer text. It is kept 90 days, then deleted.

## What a report holds

| Member | Meaning |
|---|---|
| `questionText`, `answerText` | Always sent, at most 64 KiB each. The person sees both first. |
| `kind` | `wrong`, `harmful`, `unhelpful` or `other`. |
| `note` | Optional, at most 500 characters. |
| `home` | `cloud` (a thread of the orchestrator) or `device` (a thread on the person's computer). |
| `threadId` | Required for `cloud`, and the caller must own it. Absent for `device`. |
| `seq`, `runId`, `model`, `billingId` | Optional ids naming the answer, each at most 200 characters. |

The procedure is `reportAnswer`. It needs `thread.read` and answers 201 with `{id}`.

| Answer | When |
|---|---|
| 404 | A `cloud` thread that is not the caller's or does not exist. |
| 422 | A note over 500 characters, an empty or too long text, an unknown `home` or `kind`, a `cloud` report with no thread, a `device` report that names one. |
| 400 | A body that is not JSON, lacks a text member or has an unknown member. |

## What happens to a report

- It is removed 90 days after creation by the inbox sweep, which already runs on a timer. The age is fixed; `retention.inboxDays` does not change it.
- Erasing the account deletes the person's reports at once.
- Only the support staff read the text, through the staff console, and each read is audited.
- A service may read [the list, and open one report](answer-reports/service.md).
- `answer_reports_total{home,kind}` counts reports; `retention_removed_total{class="answer_reports"}` counts removals.
