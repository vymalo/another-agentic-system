# Library: KaTeX

Part of the [third-party notices](../third-party-notices.md). Bundled in the web's build output for code and math, pinned exactly in `web/package.json`. *Verified 2026-11-14* in the installed packages' `package.json` and licence files, and, for licence texts the npm tarballs do not carry, in the upstream repository's licence file (fetched that day).

- **Package:** [`katex`](https://github.com/KaTeX/KaTeX)
- **Version:** 0.16.47 (the version `rehype-katex` renders with; the stylesheet and the fonts of the same version)
- **Licence:** MIT, (c) 2013-2020 Khan Academy and other contributors; **the fonts are SIL Open Font License 1.1**, (c) 2009-2010 Design Science, Inc. and (c) 2014-2018 Khan Academy
- **Notice:** [`third-party-licenses/katex-MIT.txt`](../third-party-licenses/katex-MIT.txt) (the package's `LICENSE`) and [`third-party-licenses/katex-fonts-OFL-1.1.txt`](../third-party-licenses/katex-fonts-OFL-1.1.txt)
- **What of it ships:** the renderer, its stylesheet and its fonts as woff2, woff and ttf (the page's own origin serves them; the content security policy has `font-src 'self'`), unmodified. The fonts' licence is *verified 2026-11-14* in the `name` table of each of the 20 font files (copyright, licence description and URL); the package carries no text of the OFL, so the text shipped is the OFL 1.1 of the Rust toolchain's documentation licences, *unverified* against the upstream copy at scripts.sil.org
