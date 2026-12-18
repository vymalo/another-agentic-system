# The orchestrator's configuration file: Every key (continued) (7 of 16)

[All parts](../every-key-continued-2.md)

**artifacts.s3.downloads (more):** **Opt-in, and a departure from A1** (which redirects whenever `publicEndpoint` is set). The web fetches a file with `fetch` and its `connect-src` does not list the files host. So a redirect switched on by `publicEndpoint` alone, which uploads need, would break every file in the stock web. Turn it on together with the files host's CORS and the web's policy. **A control plane that starts with `redirect` logs one warning saying so.** The web's `connect-src` and `img-src` must list the files host. The files host must add `nosniff`, `Content-Security-Policy: default-src 'none'; sandbox` and CORS. The chart's `rustfs.ingress` (step 6c) adds them to the files host it renders. Nothing here can check either. `redirect` without `publicEndpoint` is exit 78 naming the key. A store that cannot presign streams whatever is set
