# A2A extension: UI catalog (v1): 4. In the log (14 of 16)

[All parts](../4-in-the-log.md)

## 8. What the web does with a surface

`prepareSurface` (the validator of ADR 0013) is given the web's own catalog and, when known, the thread's version and the
files the thread holds:

1. The surface's catalog is the first `createSurface.catalogId` (absent: the basic catalog, as today).
