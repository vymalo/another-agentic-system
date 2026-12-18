# Run the site

Part of [Writing docs](../writing-docs.md). From the repository root:

```sh [terminal]
npm --prefix docs ci
npm --prefix docs run dev
```

Before a pull request: `npm --prefix docs run build` and `npm --prefix docs run check:links`.
