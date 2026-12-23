# Locale: checked against

Part of [the locale extension (v1)](../locale-v1.md).

**The A2A specification** ([steps](../steps-v1/checked-against.md)): an extension is declared in the card's `AgentCapabilities` with `uri`, `description`, `required` and optional `params`. A client activates it with the `A2A-Extensions` header, a comma-separated list of URIs. `Message.extensions` lists the URIs present, and extension data goes in the `metadata` map.

**RFC 5646.** The grammar in section 3 is the `langtag` and `privateuse` productions of its section 2.1:

- a language of `2*3ALPHA` with up to three `3ALPHA` extlangs, or `4ALPHA` or `5*8ALPHA`;
- an optional `4ALPHA` script and an optional `2ALPHA` or `3DIGIT` region;
- variants of `5*8alphanum` or `DIGIT 3alphanum`, each at most once;
- extensions of a singleton other than `x` with one or more `2*8alphanum` subtags;
- a private-use part of `x` with one or more `1*8alphanum` subtags.

Every subtag has at most eight characters, and case carries no meaning (2.1.1). Section 4.4.1 says protocols that limit tag buffers MUST allow at least 35 characters. That is `MAX_LOCALE_LEN`. The deployment's four tags (`en-GB`, `fr-FR`, `gsw-CH`, `fur-IT`) are well formed.

**Not run here:** that an adam agent answers in the tag. `cargo xtask dev e2e locale-real` proves it. It does not matter whether a plain A2A agent rejects an unasked metadata key. Nothing is sent to a card that does not list the URI.
