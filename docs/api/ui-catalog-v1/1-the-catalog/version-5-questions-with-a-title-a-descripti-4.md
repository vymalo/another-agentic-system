# A2A extension: UI catalog (v1): 1. The catalog (13 of 13)

[All parts](../1-the-catalog.md)

How a question is drawn: `single` as radio buttons (a `radiogroup`), `multiple` as checkboxes, `select` as a combobox
(ARIA 1.2: a text box that filters the list by label and subtitle, the arrow keys move, Enter chooses; with `multiple` the
choices are chips that can be removed), `images` as a grid of tiles (the picture, a radio button or checkbox with the
label, the subtitle and the mark; the whole tile is the target), `text` and `longText` as a text box and a text area. A
required question holds the button until it has an answer (and `min` of them), and a `max` reached stops further boxes
from being taken.

A form stops taking input once the person has acted after it, see [Answered forms](../1-the-catalog-continued/answered-forms.md#answered-forms) (version 7's section, true of every version).

When the web builds the catalog (`catalog.json`), the file and this page change together; until then this page is the
contract.
