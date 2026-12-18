# A2A extension: UI catalog (v1): The plan (10 of 13)

[All parts](../the-plan.md)

##### Tests of the page

The numbers this page states about version 8 are tied to the code by a test that reads the page: 4 ids to a question, 8 to a form, 200 characters
of a note, the seven components, the 0.8 s and 5 s of the announcer, and which components write `weight`.

The web's tests read this page: its vectors run through the validator of the web (`prepareSurface`) and its own reading of a
checklist, the transcript model of the `copies` through the functions that place and pin a plan, the page's schemas are compared
with `catalog.json`, and **a test takes the additions of version 8 away from the catalog and recomputes the digest of version 7**
(`sha256:6df9a37d0ae6fa53b8d22145dc1b5674b6d3f228d1c1b83b2ec640d7b3093d49`), so that the page cannot say what the code does not, nor
the code add what the page does not say.
