# The message with files

Part of [file refs](../file-refs-v1.md). The extension needs no activation. A message with a part holds, in order:

1. the text part;
2. one data part per file, of media type `application/vnd.vymalo.file-ref+json`;
3. one data part per data part of the person, of the type the person gave.

## What the card must list

| Part | The card MUST list |
|---|---|
| a data part | its media type in `defaultInputModes` |
| a question set's answer (`application/vnd.vymalo.questions-answer+json`) | `questions/v1`, whatever its input modes ([section 6](../questions-v1/2-answers-and-helpers.md#6-the-answer)) |
| a file | its media type in `defaultInputModes` **and** `file-refs/v1` |

`defaultInputModes` lists a type when it holds the type, `type/*` or `*/*`. Case and `;` parameters do not count.

A file reference:

| Member | Meaning |
|---|---|
| `fileId` | `file-<thread>-<sha256>`: the thread uploaded into, and the content's SHA-256 in 64 lower-case hex digits |
| `mediaType` | The type the server read from the bytes |
| `size` | Bytes |
| `filename` | The person's name for it; absent when none |

A2A 1.0 carries a data part as a protobuf `Struct`, so `size` arrives as a float such as `2048.0`. An agent MUST read it as a number, not an integer.

## A steer

A steer carries the same parts; the application reads the live card **before it writes** a message with parts. A steer the agent cannot take is refused with `422` and nothing is written. A **Stop & send** carries words only: one that names parts is `422` ([message parts](../message-parts-v1.md#refusals)).
