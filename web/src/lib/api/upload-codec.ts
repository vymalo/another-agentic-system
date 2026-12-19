import { decode, encode } from "cborg";

/*
 * The codec of an upload (docs/api/attachments/request.md): the request is CBOR, because a file is `Bytes` and JSON writes bytes
 * as integers, about four times the size. What comes back is read as CBOR, or as JSON for an answer of the edge. Pure JavaScript
 * (cborg), as `./stream-codec.ts`, so the page's content security policy stays as it is.
 */
export const uploadCodec = {
  contentType: "application/cbor",
  encode(value: unknown): BodyInit {
    const bytes = encode(value ?? null);
    // `BodyInit` wants an `ArrayBuffer`-backed view; cborg's own buffer is not typed as one
    return new Uint8Array(bytes);
  },
  decode(bytes: Uint8Array): unknown {
    if (bytes.length === 0) return undefined;
    const first = bytes[0];
    if (first === 0x7b || first === 0x5b) return JSON.parse(new TextDecoder().decode(bytes));
    return decode(
      bytes instanceof Uint8Array ? bytes : Uint8Array.from(bytes as ArrayLike<number>),
    );
  },
} as const;
