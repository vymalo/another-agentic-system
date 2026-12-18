# 5. To the agent: the message

**The message**, only when the extension is listed and the thread has a catalog to deliver:

- metadata `"https://agents.vymalo.com/a2a/extensions/ui-catalog/v1": {"catalogId", "version", "digest", "inline"}` on every such message; `inline` says whether this message carries the catalog;
- the A2UI client capabilities list our `catalogId` **first** in `supportedCatalogIds`, then the basic ids. They do so on every such message, so an agent never thinks the screen lost it;
- `inlineCatalogs: [<the catalog>]` only when the delivery is inline **and** the agent accepts inline catalogs; otherwise `inline` is `false` and the agent refetches;
- the URI is added to the `A2A-Extensions` header and `message.extensions` (ADR 0013).

A card without the URI gets basic capabilities only.

**Numbers in the metadata.** An A2A server holds metadata numbers as doubles (a protobuf `Struct`): `maxLength: 256` arrives as `256.0`. An agent that recomputes a received catalog's digest writes every whole number as an integer first (RFC 8785 writes `256.0` as `256`).

**What the agent does.** It turns the catalog into model calls, emits surfaces whose `createSurface` names our `catalogId`, and treats a differing `digest` as a stale copy. It never invents a component the catalog lacks; the web refuses it.
