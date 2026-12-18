# Sections and groups

Part of [the structure](../STRUCTURE.md).

| # | Section | Holds |
|---|---|---|
| 1 | Overview | What the product is, where it stands, a picture (vision, MVP, requirements, open questions), and the group **Plans and checks** |
| 2 | Get started | Run it locally; the first success |
| 3 | Guides | One task per page, in four fixed groups |
| 4 | Reference | The contracts, in fixed groups |
| 5 | Architecture | Opens with **Concepts**, then components and lifecycles |
| 6 | Decisions | The ADR index and every ADR, listed and never rewritten |
| 7 | Contributing | How to build, test and open a pull request; security; roadmap |

**Guides** has **Deploy**, **Operate**, **Use** and **Extend**. A guide is a how-to for a task. Nothing under Get started or Guides is a plan, a check or a draft: those go to Overview, in **Plans and checks**.

**Reference** has four groups. **API** holds the chat API's procedures and the contracts a client calls. **Extensions** and **Errors** are what they say. **Configuration** holds the file, the variables and what a deployment must honour. A repository adds **CRDs**, **CLI** and **Rust API** when it has them.

A group with no page is not drawn; it appears with its first page, under the same name.

**Architecture** opens with **Concepts**: the words the docs use, a line or two each, linking to the page that says the rest.

A page split into parts is listed in the sidebar, parts included, in the order of its index.
