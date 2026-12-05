/*
 * Stands in for `@cratestack/cbor` (tsconfig `paths`, Next's `turbopack.resolveAlias`, vitest's `resolve.alias`).
 *
 * The generated RPC runtime (`generated/*\/src/runtime.ts`) imports that package's `createCborCodec` and calls it only
 * when a client is made with no `codec`. The web always passes one (`./stream-codec.ts`): the package's browser build is
 * WebAssembly, which the page's content security policy (`script-src 'self'`, no `'wasm-unsafe-eval'`, ADR 0047) would
 * refuse to compile, and its Node build is a native add-on the tests do not need. So the package is not installed, and
 * a client made without a codec says so here instead of loading it.
 */
export async function createCborCodec(): Promise<never> {
  throw new Error("pass a codec: this build has no @cratestack/cbor (see lib/api/stream-codec.ts)");
}
