# The person section in the chart

`orchestrator.person` renders `person` of the orchestrator's configuration (ADR 0064, [the keys](../../docs/api/config/people/person.md)).

Off by default: no `person` key and no property asked of the AWS secret. Every key is an AWS property, mounted as a file and written as `{ file }`. Never a value.

| Value | Renders |
|---|---|
| `issuer` | `issuer`. Empty: the thread-tools URL |
| `subjectKeyProperty` | `subjectKey` |
| `signing.keys` (`id`, `property`), `signing.current` | `signing` |
| `assertionTtlSecs` | `assertionTtlSecs`. `null` is not written |
| `agents.<id>` | An id of the chart's `agents`. Another id stops the render |
| `agents.<id>.claims` | `agents.<id>.claims`. Only `github` |
| `agents.<id>.leaseKeyProperty` | `agents.<id>.leaseKey`. Needs `links.github` |

Layer `tests/person.values.yaml` to try it.
