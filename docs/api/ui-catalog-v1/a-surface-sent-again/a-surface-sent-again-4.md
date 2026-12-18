# A2A extension: UI catalog (v1): A surface sent again (4 of 8)

[All parts](../a-surface-sent-again.md)

that would change the frames of the live stream for a case the client already refuses.) An `updateComponents` alone does not start anything over. It adds to the components and replaces those that have the same `id`.

3. **A copy of a surface that is not a plan.** Each run that sends the surface holds a copy of it in the conversation. The newest copy is
   the live one; an older copy draws one line, "This interface was updated further down.", and nothing when the newest copy deletes the
   surface. **"Answered" belongs to the copy** ([Answered forms](../1-the-catalog-continued/answered-forms.md#answered-forms)): a copy of a form is answered when the person has acted
   after the message that holds *that copy*, so a later copy of an answered form is open (an agent that asks again uses a new `surfaceId`).
