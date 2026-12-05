import { decode } from "cborg";

/*
 * The codec of the `@stream` procedures. A call is made in JSON, as every other call of the app is (a request a person can read
 * in the network panel, and the tests read): `encode` is JSON. What comes back is a sequence of CBOR items
 * (`application/cbor-seq`), read one at a time as they arrive, so `decode` reads CBOR; an answer that is JSON (a refusal of the
 * edge, a caller that does not stream) is read too. The two cannot be confused here: an item is a CBOR map (first byte
 * `0xa0`..`0xbf`), a JSON document of ours an object or an array (`{` and `[`, `0x7b` and `0x5b`, which a CBOR map never starts with).
 *
 * Pure JavaScript (cborg), no WebAssembly: the page's content security policy stays as it is (`./cratestack-cbor.ts` says why).
 *
 * The shape is the generated runtime's `CratestackRpcCodec` (`contentType`, `encode`, `decode`).
 */
export const streamCodec = {
  contentType: "application/json",
  encode(value: unknown): BodyInit {
    return JSON.stringify(value ?? null);
  },
  decode(bytes: Uint8Array): unknown {
    if (bytes.length === 0) return undefined;
    const first = bytes[0];
    if (first === 0x7b || first === 0x5b) return JSON.parse(new TextDecoder().decode(bytes));
    // cborg wants a `Uint8Array` of this realm (a test's jsdom is another realm than the bytes of a Node stream)
    return decode(
      bytes instanceof Uint8Array ? bytes : Uint8Array.from(bytes as ArrayLike<number>),
    );
  },
} as const;
