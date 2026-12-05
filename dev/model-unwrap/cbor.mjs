// A reader of the CBOR a signed message is made of (RFC 8949), only as far as the shim needs: it returns the JavaScript value of one
// item. Byte strings are Buffers, maps are Maps, a tag is skipped (the value of a tagged item is the item's own).

export function decode(bytes) {
  const state = { b: Buffer.from(bytes), at: 0 };
  const value = item(state);
  return value;
}

function take(s, n) {
  if (s.at + n > s.b.length) throw new Error("cbor: cut short");
  const out = s.b.subarray(s.at, s.at + n);
  s.at += n;
  return out;
}

function argument(s, info) {
  if (info < 24) return info;
  if (info === 24) return take(s, 1).readUInt8();
  if (info === 25) return take(s, 2).readUInt16BE();
  if (info === 26) return take(s, 4).readUInt32BE();
  if (info === 27) {
    const n = take(s, 8).readBigUInt64BE();
    if (n > BigInt(Number.MAX_SAFE_INTEGER)) throw new Error("cbor: a length that large is not read");
    return Number(n);
  }
  throw new Error("cbor: an indefinite length is not read");
}

function item(s) {
  const head = take(s, 1).readUInt8();
  const major = head >> 5;
  const info = head & 31;
  switch (major) {
    case 0:
      return argument(s, info);
    case 1:
      return -1 - argument(s, info);
    case 2:
      return Buffer.from(take(s, argument(s, info)));
    case 3:
      return take(s, argument(s, info)).toString("utf8");
    case 4: {
      const n = argument(s, info);
      return Array.from({ length: n }, () => item(s));
    }
    case 5: {
      const n = argument(s, info);
      const map = new Map();
      for (let i = 0; i < n; i += 1) {
        const k = item(s);
        map.set(k, item(s));
      }
      return map;
    }
    case 6:
      argument(s, info);
      return item(s);
    default:
      if (info < 24) return info === 20 ? false : info === 21 ? true : null;
      argument(s, info - (info >= 25 ? 0 : 0));
      return null;
  }
}
