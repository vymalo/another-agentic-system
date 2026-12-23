---
sidebarTitle: Turn on the admin area
---

# Turn on the admin area

The web has an admin area at `/admin` that shows the agents of the Platform API and what they share. It is off until `/config.json` names that API ([ADR 0045](../../architecture/09-architecture-decisions.md)).

## The key

| Key of `/config.json` | Value | Absent |
|---|---|---|
| `platformApiUrl` | An origin such as `https://chat.example.com`: `https`, or `http` on this machine | No link, `/admin` says "Not found", and nothing is asked |

Use the web's own origin. The browser then calls `/v1/...` there, and the content security policy stays as it is.

## What the deployment does

1. Send `/v1/*` on the web's origin to the Platform API.
2. Write the key into the web's `/config.json`.
3. Give people the role `platform:agents.read`.

The menu under your name then shows **Admin**. The Platform API checks every request itself.

## Sign-in

In browser mode the page signs each `/v1` request with DPoP, so the Platform API must accept DPoP. With an edge, the page sends the session cookie, and the edge must add the bearer token.

## What you see

Each agent shows its name, state, kind, audience, who manages it and its tags. An agent that is not ready also shows why. Its page adds conditions, events, revisions and YAML.

Models, tool servers, environments, security profiles, tool universes, policies and routes each have a list and a page. A secret shows as the names of its Secret and key.

**Access** lists who may use each agent. With `platform:agents.write`, one agent's audience is changed there, and a change that lets more people in says so first. **Deployment** shows what `GET /v1/info` offers.

## Suspend, resume or delete an agent

With `platform:agents.write`, an agent the dashboard manages has **Suspend** or **Resume**, and **Delete**. An agent that names a Secret needs `platform:secrets.pick` to suspend or resume. An agent without a form can only be deleted.

Suspend stops the agent; work that runs is not waited for. Delete asks for the agent's name. The data of an agent with a form is kept, by default for 90 days.

## Change the shared kinds

With `platform:models.write`, a model the dashboard manages has an **Edit** button. A model that names a Secret needs `platform:secrets.pick` too. The write permission also gives **New model** and **Delete**. A delete asks for the model's name, and is refused while an agent uses the model. No page takes a secret's value.

If the model changed while you were editing, nothing is overwritten. Load the new version, choose field by field, and save again. Tool servers need `platform:toolproviders.write` and policies need `platform:policies.write`. A tool server with headers needs `platform:secrets.pick` too. A header's value is always a picked Secret key, behind a scheme such as `Bearer`.

Environments need `platform:environments.write` and security profiles need `platform:securityprofiles.write`. A security profile cannot loosen the operator's hardening. Its one choice that does weaken is **Images need a digest**: off, agents may run an image that is not pinned. An image address with a user name is never shown.

Tool universes need `platform:tooluniverses.write` and routes need `platform:routes.write`. Each box that lets more people or more tools through says so beside it. A universe is not deleted while an agent names it or another universe builds on it. A route's **Public** box only asks the route provider for leave. Off does not by itself keep the hostnames inside the cluster's network.

## Create or change a coder

With `platform:agents.write`, the list of agents has **New coder**, and a coder the dashboard manages has **Edit**. A coder names the GitHub App's private key, so saving one also needs `platform:secrets.pick`. Without it the form shows what is there and cannot be saved.

Each box that gives the coder more reach says so beside it. A member the page does not draw is saved as it is, and the page names it. Of the other kinds of agent, only who may use them can be changed, on **Access**.

A coder can name one shared **Environment**, **Security profile**, **Tool universe** and **Policy**, or **None**.

- A name the list lacks stays chosen and is sent unchanged.
- A list that cannot be read is not changed. It can be read again.
- An environment replaces the image box. A tool universe replaces the tool servers, and a policy the roles. Fill both, and the page will not save.

A save can be refused as changed although only the agent's status moved. The page then says so, and you save again.

**Unverified:** no deployment has run this yet; the tests use the web's mock server.
