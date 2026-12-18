# Constants of thread search


| Name | Value | Meaning |
|---|---|---|
| `MAX_QUERY_LENGTH` | 200 | longest trimmed query, in code points |
| `MAX_TERMS` | 8 | most terms used |
| `MIN_TERM` | 2 | a shorter term is dropped |
| `MAX_KEY` | 64 | longest key; a longer word is not indexed |
| `MAX_WORDS` | 3000 | most words of a document searched |
| `MAX_MESSAGE_HITS` | 3 | most message hits per thread |
| `CONTEXT_WORDS` | 6 | most words before the first match in a snippet |
| `CONTEXT_UNITS` | 100 | furthest a snippet reaches back (UTF-16 units) |
| `WINDOW_UNITS` | 200 | length of a snippet (UTF-16 units) |
| `EDGE_UNITS` | 20 | text kept at a document's start or end |

Errors: `query_empty`, `query_too_long` ([the query](query.md)).
