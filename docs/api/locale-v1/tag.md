# Locale: the tag

Part of [A2A extension: locale (v1)](../locale-v1.md).

## 3. The tag

A **BCP 47 language tag** ([RFC 5646](https://www.rfc-editor.org/rfc/rfc5646)). The orchestrator validates its **shape** and refuses anything else with **400**, before any write. The tag is carried as the client wrote it; subtags match case-insensitively.

**Accepted:** a language of 2 to 8 letters, then up to three extlangs, an optional script and region, variants, extensions and a private-use part. Examples: `en-GB`, `fr-FR`, `gsw-CH`, `de-DE`, `es-419`, `zh-Hant-TW`, `sr-Latn-RS`, `de-CH-1901`, `en-x-twain`, and a private-use-only tag (`x-twain`).

**Refused:**

- an empty tag, or one over 35 bytes;
- a non-ASCII letter;
- a separator other than `-` (`en_GB`);
- an empty subtag (`en--GB`, `en-`);
- a subtag longer than its production allows;
- a repeated variant or extension singleton;
- an empty private-use part (`en-GB-x`);
- a first subtag that is not a language;
- the irregular grandfathered tags (`i-klingon`).


## The languages are configuration

The code holds no list. The deployment names the languages its interface offers under `ui.languages` of [`GET /api/config`](../config/every-key-continued-3/get-apiconfig.md#get-apiconfig), ADR 0085's four when it names none. Each entry is a language, optional script and optional region. That is narrower than the tag a message may carry, so a deployment cannot offer a tag the client would never send. The web draws a picker for exactly those. A tag the agent cannot write is not refused here: the agent says so in words.
