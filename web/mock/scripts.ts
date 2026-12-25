import {
  CHART,
  CLIP,
  EXPORT,
  HOSTILE_SVG,
  type MockFile,
  NOTES,
  RESULTS,
  SHOT_LIST,
  SHOT_MATCHES,
  TONE,
} from "./files";
import { receive, refusalText } from "./receiver";
import type { components } from "./schema-types";
import { helpersScript, type SessionAction } from "./sessions";

type ThreadState = components["schemas"]["ThreadState"];
type EventKind = components["schemas"]["EventKind"];
type EventData = components["schemas"]["EventData"];
type CheckSource = components["schemas"]["CheckSource"];

/** One scripted agent action, played `stepMs` apart. */
export type Step =
  | {
      kind: EventKind;
      data: EventData;
      /** Thread state after the step (visible via GET /api/threads/{id}). */
      setState?: ThreadState;
      /** Emitted by the orchestrator rather than the agent. */
      system?: boolean;
      /** Played at once after the step before it, not `stepMs` later (a burst of steps). */
      quick?: boolean;
      /** Said by this agent (an id) rather than the thread's: an asked agent's words and steps. */
      as?: string;
    }
  | {
      /**
       * The run waits here: `cancel` until the person stops it, `release` until a test says go on
       * (`POST /__mock/release?thread=<id>`, mock/server.ts), so that a state a test needs to look at
       * stays as long as it takes, whatever the speed of the machine.
       */
      pause: "cancel" | "release";
    }
  | {
      /** An action of the scripted agent on its helper sessions (ADR 0072, mock/sessions.ts): played by the server. */
      session: SessionAction;
    }
  | {
      /**
       * A piece of the reply the agent is still writing (live text, ADR 0027): relayed to the
       * viewers, never in the log. `offset` counts UTF-16 code units; the log's message for the
       * same `messageId` says the whole reply when the agent is done.
       */
      live: {
        messageId: string;
        offset: number;
        text: string;
        end?: "open" | "last" | "abandoned";
        /** `"reasoning"`: what the model thought before it answered (ADR 0044); a reply when absent. */
        kind?: "reasoning";
      };
    };

const PR_URL = "https://github.com/acme/demo/pull/1";

/**
 * The surface of the orchestrator's `ui` scenario (`docs/api/examples/a2ui.events.json`): a
 * Column with a title and a Button whose action is an `event`, sent in two payloads the way the
 * fake agent sends them (`1.0`, the one dialect the orchestrator relays since the cutover, ADR 0075).
 */
export const UI_SURFACE_ID = "s1";
const CATALOG = "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json";
const uiCreate = {
  version: "1.0",
  createSurface: { surfaceId: UI_SURFACE_ID, catalogId: CATALOG },
};
const uiComponents = {
  version: "1.0",
  updateComponents: {
    surfaceId: UI_SURFACE_ID,
    components: [
      { id: "root", component: "Column", children: ["title", "go"] },
      { id: "title", component: "Text", text: "Pick one" },
      { id: "go_label", component: "Text", text: "Go" },
      {
        id: "go",
        component: "Button",
        child: "go_label",
        variant: "primary",
        action: { event: { name: "go", context: { choice: "a" } } },
      },
    ],
  },
};

/** The id of the web's own UI catalog (`src/features/chat/lib/a2ui/catalog/catalog.json`). */
const OWN_CATALOG_ID = "https://agents.vymalo.com/a2ui/catalogs/chat";

/** A surface under the web's own catalog: a title, and a component that this build does not have. */
const gizmoSurface = (): Step => ({
  kind: "ui_surface",
  data: {
    operations: [
      { version: "1.0", createSurface: { surfaceId: UI_SURFACE_ID, catalogId: OWN_CATALOG_ID } },
      {
        version: "1.0",
        updateComponents: {
          surfaceId: UI_SURFACE_ID,
          components: [
            { id: "root", component: "Column", children: ["title", "gizmo"] },
            { id: "title", component: "Text", text: "Before the gizmo" },
            { id: "gizmo", component: "Gizmo", spin: 3 },
          ],
        },
      },
    ],
  },
});

/**
 * The surface of the `choices` script: one Choices of three questions under the web's own catalog
 * (the fake agent of the orchestrator plays the same words): a database with an "Other", a login,
 * and where it runs (several, optional, with an "Other").
 */
const choicesSurface = (): Step => ({
  kind: "ui_surface",
  data: {
    operations: [
      { version: "1.0", createSurface: { surfaceId: UI_SURFACE_ID, catalogId: OWN_CATALOG_ID } },
      {
        version: "1.0",
        updateComponents: {
          surfaceId: UI_SURFACE_ID,
          components: [
            { id: "root", component: "Column", children: ["intro", "pick"] },
            { id: "intro", component: "Text", text: "A few quick choices", variant: "h3" },
            {
              id: "pick",
              component: "Choices",
              questions: [
                {
                  id: "db",
                  question: "Which database?",
                  allowOther: true,
                  options: [
                    { value: "pg", label: "Postgres", description: "Relational, the default" },
                    { value: "sqlite", label: "SQLite" },
                  ],
                },
                {
                  id: "auth",
                  question: "Which login?",
                  options: [
                    { value: "keycloak", label: "Keycloak" },
                    { value: "none", label: "No login" },
                  ],
                },
                {
                  id: "deploy",
                  question: "Where does it run?",
                  multiple: true,
                  required: false,
                  allowOther: true,
                  options: [
                    { value: "k8s", label: "Kubernetes" },
                    { value: "compose", label: "Docker Compose" },
                  ],
                },
              ],
            },
          ],
        },
      },
    ],
  },
});

/**
 * The surface of the `choices-v5` script: a Choices with a title and a description of why it asks, a free
 * box, and one question of each simple type: a radio list with a help line, a default, an icon and a
 * recommended option; checkboxes with a minimum and a maximum; a short text; an optional long text.
 */
const choicesV5Surface = (): Step => ({
  kind: "ui_surface",
  data: {
    operations: [
      { version: "1.0", createSurface: { surfaceId: UI_SURFACE_ID, catalogId: OWN_CATALOG_ID } },
      {
        version: "1.0",
        updateComponents: {
          surfaceId: UI_SURFACE_ID,
          components: [
            { id: "root", component: "Column", children: ["pick"] },
            {
              id: "pick",
              component: "Choices",
              title: "Before I write the migration",
              description:
                "I need these four answers to pick the right tables. Nothing is changed until you answer.",
              freeInput: {
                label: "Anything else I should know?",
                placeholder: "A deadline, a constraint…",
              },
              submitLabel: "Start the migration",
              questions: [
                {
                  id: "db",
                  question: "Which database?",
                  help: "The one the service keeps its data in",
                  default: "pg",
                  options: [
                    {
                      value: "pg",
                      label: "Postgres",
                      description: "Relational, the default",
                      icon: "git",
                      recommended: true,
                    },
                    { value: "sqlite", label: "SQLite", description: "One file, no server" },
                  ],
                },
                {
                  id: "envs",
                  question: "Which environments?",
                  type: "multiple",
                  min: 1,
                  max: 2,
                  options: [
                    { value: "dev", label: "Development" },
                    { value: "stage", label: "Staging" },
                    {
                      value: "prod",
                      label: "Production",
                      description: "Needs a maintenance window",
                    },
                  ],
                },
                {
                  id: "name",
                  question: "What is the project called?",
                  type: "text",
                  help: "One word",
                },
                { id: "story", question: "Tell me more", type: "longText", required: false },
              ],
            },
          ],
        },
      },
    ],
  },
});

/**
 * The five questions of the `choices-v7` script, one of each kind of catalog version 7: a yes or no
 * whose safe answer is no, a number of euros in steps of a half, a scale from 0 to 10 that may be
 * skipped, a day in December and a list to put in order.
 */
const V7_QUESTIONS: Record<string, unknown>[] = [
  {
    id: "ship",
    question: "Delete the old branch?",
    help: "It cannot be restored.",
    type: "confirm",
    yesLabel: "Delete it",
    noLabel: "Keep it",
    default: "no",
  },
  {
    id: "budget",
    question: "What is the monthly budget?",
    type: "number",
    unit: "EUR",
    minValue: "0",
    maxValue: "1000",
    step: "0.5",
  },
  {
    id: "nps",
    question: "How likely are you to recommend it?",
    type: "scale",
    from: 0,
    to: 10,
    fromLabel: "Not at all",
    toLabel: "Certainly",
    required: false,
  },
  {
    id: "when",
    question: "When should it ship?",
    type: "date",
    minDate: "2026-12-01",
    maxDate: "2026-12-31",
  },
  {
    id: "order",
    question: "Put these in order of importance",
    help: "The most important first.",
    type: "rank",
    options: [
      { value: "speed", label: "Speed", icon: "execute" },
      { value: "cost", label: "Cost" },
      { value: "risk", label: "Risk", description: "What can go wrong" },
    ],
  },
];

/** A Choices of the given questions under the web's own catalog, as the surface `surfaceId`. */
const choicesV7Surface = (surfaceId: string, questions: Record<string, unknown>[]): Step => ({
  kind: "ui_surface",
  data: {
    operations: [
      { version: "1.0", createSurface: { surfaceId, catalogId: OWN_CATALOG_ID } },
      {
        version: "1.0",
        updateComponents: {
          surfaceId,
          components: [
            { id: "root", component: "Column", children: ["pick"] },
            {
              id: "pick",
              component: "Choices",
              title: "Before I ship",
              description: "Nothing is changed until you answer.",
              submitLabel: "Send answers",
              questions,
            },
          ],
        },
      },
    ],
  },
});

/**
 * The `choices-v7` script: one form of the five kinds. The agent is the receiver (the orchestrator
 * relays an answer and does not read it): it checks the answer again with the rules of the contract
 * (`receive`, written from the page alone). An answer that fails is **not acted on**: the agent says
 * which question and which rule, in words, and asks again with the same form, each question that
 * was valid carrying the person's answer as its default. A valid one ends the job.
 */
function choicesV7Script(): {
  start: Step[];
  resume: (answer: string, context?: Record<string, unknown>) => Step[];
} {
  let asked = V7_QUESTIONS;
  let surfaces = 1;
  const block: Step[] = [
    { kind: "agent_status", data: { status: "input_required", detail: "Five questions" } },
    { kind: "thread_state", data: { state: "blocked" }, setState: "blocked", system: true },
  ];
  return {
    start: [working, choicesV7Surface(`s${surfaces}`, asked), ...block],
    resume: (answer, context) => {
      const refusals = receive(asked, context);
      if (refusals.length === 0) return [working, ...finish(`answered: ${answer}`)];
      const failed = new Set(refusals.map((r) => r.id));
      const given = new Map(
        (Array.isArray(context?.answers) ? context.answers : []).flatMap((a: unknown) => {
          const r = a as { id?: unknown; values?: unknown };
          return typeof r.id === "string" && Array.isArray(r.values) && r.values.length > 0
            ? [[r.id, r.values as string[]] as const]
            : [];
        }),
      );
      // the valid answers become the defaults of the next form: nothing the person gave is lost
      asked = asked.map((q) => {
        const values = given.get(String(q.id));
        if (failed.has(String(q.id)) || values === undefined) return q;
        return { ...q, default: q.type === "rank" ? values : values[0] };
      });
      surfaces += 1;
      return [
        working,
        {
          kind: "agent_message",
          data: {
            messageId: nextMessageId(),
            final: true,
            text: `${refusals.map(refusalText).join(" ")} Please answer again.`,
          },
        },
        choicesV7Surface(`s${surfaces}`, asked),
        ...block,
      ];
    },
  };
}

/** The twelve ways to log in of the `choices-deck` list: more than a radio list takes in a chat. */
const LOGIN_PROVIDERS: [string, string, string][] = [
  ["password", "Password", "A name and a password"],
  ["magic", "Magic link", "An email with a link"],
  ["passkey", "Passkey", "Fingerprint or face"],
  ["totp", "One-time code", "An authenticator app"],
  ["sms", "SMS code", "A text message"],
  ["github", "GitHub", "Sign in with GitHub"],
  ["google", "Google", "Sign in with Google"],
  ["apple", "Apple", "Sign in with Apple"],
  ["microsoft", "Microsoft", "Work or school account"],
  ["saml", "SAML", "A company identity provider"],
  ["oidc", "OpenID Connect", "Any standard provider"],
  ["ldap", "LDAP", "A directory server"],
];

/**
 * The surface of the `choices-deck` script: a deck of two screenshots the agent shared (each option a picture
 * of a file of the thread, with a label, a subtitle and one recommended), a searchable list of twelve ways to
 * log in (several may be chosen, at most three), and a free box.
 */
const choicesDeckSurface = (): Step => ({
  kind: "ui_surface",
  data: {
    operations: [
      { version: "1.0", createSurface: { surfaceId: UI_SURFACE_ID, catalogId: OWN_CATALOG_ID } },
      {
        version: "1.0",
        updateComponents: {
          surfaceId: UI_SURFACE_ID,
          components: [
            { id: "root", component: "Column", children: ["pick"] },
            {
              id: "pick",
              component: "Choices",
              title: "Which design should I build?",
              description:
                "I made two screenshots of the people screen. Pick one and I will build it.",
              freeInput: { label: "Anything to change?" },
              questions: [
                {
                  id: "layout",
                  question: "Which layout?",
                  type: "images",
                  help: "The list is quicker to scan, the matches show who fits best",
                  options: [
                    {
                      value: "list",
                      label: "A list",
                      description: "Four rows with an avatar each",
                      image: {
                        sha256: SHOT_LIST.sha256,
                        alt: "A list of four people with an avatar each",
                      },
                    },
                    {
                      value: "matches",
                      label: "Matches",
                      description: "The same rows with a percentage bar",
                      recommended: true,
                      image: {
                        sha256: SHOT_MATCHES.sha256,
                        alt: "The same four people with a bar that shows how well each fits",
                      },
                    },
                  ],
                },
                {
                  id: "login",
                  question: "Which ways to log in?",
                  type: "select",
                  multiple: true,
                  max: 3,
                  help: "Search by name",
                  options: LOGIN_PROVIDERS.map(([value, label, description]) => ({
                    value,
                    label,
                    description,
                  })),
                },
              ],
            },
          ],
        },
      },
    ],
  },
});

/**
 * The surface of the `choices-v8` script (catalog version 8): two questions that SHOW what they ask about. The first
 * shows a screenshot the agent shared and a diagram of the flow, before its radio buttons; the second, a yes or no,
 * shows two cards and a chart. What is shown is in the surface (`show` names the ids) and nowhere else.
 */
const choicesV8Surface = (): Step => ({
  kind: "ui_surface",
  data: {
    operations: [
      { version: "1.0", createSurface: { surfaceId: UI_SURFACE_ID, catalogId: OWN_CATALOG_ID } },
      {
        version: "1.0",
        updateComponents: {
          surfaceId: UI_SURFACE_ID,
          components: [
            { id: "root", component: "Column", children: ["pick"] },
            {
              id: "pick",
              component: "Choices",
              title: "Before I build the people screen",
              description: "I looked at the current screen and at how a request reaches it.",
              questions: [
                {
                  id: "layout",
                  question: "Which layout should I keep?",
                  help: "The screenshot is the screen today.",
                  show: ["shot", "flow"],
                  options: [
                    { value: "list", label: "The list", description: "Four rows with an avatar" },
                    { value: "matches", label: "The matches", recommended: true },
                  ],
                },
                {
                  id: "ship",
                  question: "Ship the list behind a flag?",
                  type: "confirm",
                  yesLabel: "Behind a flag",
                  noLabel: "For everyone",
                  default: "yes",
                  show: ["choices", "runs"],
                },
              ],
            },
            {
              id: "shot",
              component: "Image",
              artifact: SHOT_LIST.sha256,
              alt: "The people screen today: a list of four people with an avatar each",
              caption: "The people screen today",
            },
            {
              id: "flow",
              component: "Mermaid",
              title: "How a request reaches the screen",
              code: "graph LR\n  Browser --> Orchestrator --> Agent",
              caption: "The path of one request",
            },
            {
              id: "choices",
              component: "Cards",
              title: "The two ways to ship it",
              cards: [
                { title: "Behind a flag", body: "Ten percent of people see it first." },
                { title: "For everyone", body: "One release, no way back." },
              ],
            },
            {
              id: "runs",
              component: "Chart",
              type: "bar",
              title: "Runs per day",
              labels: ["Mon", "Tue", "Wed"],
              series: [{ name: "Passed", values: [30, 42, 38] }],
              caption: "Last three days",
            },
          ],
        },
      },
    ],
  },
});

/**
 * The surfaces of the `choices-v8-bad` script: a question that shows another Choices (rule `schema`, a component
 * that is not on the list) and one that shows a text that is also placed in the surface (rule `expansion`). The web
 * refuses each whole, in words, and draws none of its form.
 */
const choicesV8BadSurfaces = (): Step[] =>
  [
    {
      id: "bad-list",
      components: [
        { id: "root", component: "Column", children: ["ask"] },
        {
          id: "ask",
          component: "Choices",
          questions: [
            {
              id: "a",
              question: "Shows a form?",
              options: [
                { value: "x", label: "X" },
                { value: "y", label: "Y" },
              ],
              show: ["other"],
            },
          ],
        },
        {
          id: "other",
          component: "Choices",
          questions: [{ id: "b", question: "Hidden?", type: "text" }],
        },
      ],
    },
    {
      id: "bad-twice",
      components: [
        { id: "root", component: "Column", children: ["ask", "note"] },
        {
          id: "ask",
          component: "Choices",
          questions: [
            {
              id: "a",
              question: "Shows its note?",
              options: [
                { value: "x", label: "X" },
                { value: "y", label: "Y" },
              ],
              show: ["note"],
            },
          ],
        },
        { id: "note", component: "Text", text: "Placed twice." },
      ],
    },
  ].map(({ id, components }) => ({
    kind: "ui_surface" as const,
    data: {
      operations: [
        { version: "1.0", createSurface: { surfaceId: id, catalogId: OWN_CATALOG_ID } },
        { version: "1.0", updateComponents: { surfaceId: id, components } },
      ],
    },
  }));

/** The id of the plan of the `plan` script: it starts with `plan-`, which is what makes a surface a plan. */
export const PLAN_SURFACE_ID = "plan-run-1";

/** One copy of the plan, the whole surface, as the agent sends it each time the plan changes. */
const planCopy = (items: { label: string; state: string; note?: string }[]): Step => ({
  kind: "ui_surface",
  data: {
    operations: [
      {
        version: "1.0",
        createSurface: { surfaceId: PLAN_SURFACE_ID, catalogId: OWN_CATALOG_ID },
      },
      {
        version: "1.0",
        updateComponents: {
          surfaceId: PLAN_SURFACE_ID,
          components: [
            { id: "root", component: "Column", children: ["steps"] },
            { id: "steps", component: "Checklist", title: "Fix the parser", items },
          ],
        },
      },
    ],
  },
});

const PLAN_STEPS = {
  read: "Read the failing test",
  fix: "Fix the parser",
  port: "Port it to the CLI",
  pr: "Open the pull request",
  log: "Update the changelog",
  tag: "Tag the release",
};

/**
 * The `plan` script: an agent whose plan is ONE surface that it sends again, whole and under the same id, each time
 * the plan changes. In the first run it creates the plan (four steps, the first in progress), checks the first off and
 * notes the second; then it asks "Carry on?" and waits. After the person's message, in a second run, it checks the
 * second off, DROPS the third with a note ("Out of scope: the CLI does not parse"), then adds two. Five copies in all: the
 * page must hold one checklist, whose count leaves the dropped step out.
 */
function planScript(): { start: Step[]; resume: (answer: string) => Step[] } {
  const s = PLAN_STEPS;
  const said = (text: string): Step => ({
    kind: "agent_message",
    data: { messageId: nextMessageId(), final: false, text },
  });
  return {
    start: [
      working,
      said("Here is the plan."),
      planCopy([
        { label: s.read, state: "doing" },
        { label: s.fix, state: "todo" },
        { label: s.port, state: "todo" },
        { label: s.pr, state: "todo" },
      ]),
      planCopy([
        { label: s.read, state: "done" },
        { label: s.fix, state: "doing" },
        { label: s.port, state: "todo" },
        { label: s.pr, state: "todo" },
      ]),
      planCopy([
        { label: s.read, state: "done" },
        { label: s.fix, state: "doing", note: "The second branch of parse_group" },
        { label: s.port, state: "todo" },
        { label: s.pr, state: "todo" },
      ]),
      { kind: "agent_status", data: { status: "input_required", detail: "Carry on?" } },
      { kind: "thread_state", data: { state: "blocked" }, setState: "blocked", system: true },
    ],
    resume: (answer) => {
      // the reply is written after the plan, piece by piece: what streams must not touch what the plan says
      const reply = nextMessageId();
      const parts = ["The plan ", "is now ", "five steps, ", "one dropped."];
      return [
        working,
        planCopy([
          { label: s.read, state: "done" },
          { label: s.fix, state: "done" },
          { label: s.port, state: "dropped", note: "Out of scope: the CLI does not parse" },
          { label: s.pr, state: "doing" },
        ]),
        planCopy([
          { label: s.read, state: "done" },
          { label: s.fix, state: "done" },
          { label: s.port, state: "dropped", note: "Out of scope: the CLI does not parse" },
          { label: s.pr, state: "doing" },
          { label: s.log, state: "todo" },
          { label: s.tag, state: "todo" },
        ]),
        ...livePieces(reply, parts),
        {
          kind: "agent_message",
          data: { messageId: reply, final: true, text: parts.join("") },
        },
        ...finish(`answered: ${answer}`),
      ];
    },
  };
}

/** One surface of the web's own catalog, as the fake agent sends it: `createSurface`, then the components. */
const ownSurface = (components: Record<string, unknown>[]): Step => ({
  kind: "ui_surface",
  data: {
    operations: [
      { version: "1.0", createSurface: { surfaceId: UI_SURFACE_ID, catalogId: OWN_CATALOG_ID } },
      { version: "1.0", updateComponents: { surfaceId: UI_SURFACE_ID, components } },
    ],
  },
});

/** A graph of the `cards-mermaid` answer: how a request meets a session. */
export const SESSION_GRAPH = [
  "flowchart TD",
  "  A[Request arrives] --> B{Session cookie?}",
  "  B -- yes --> C[Look up the session]",
  "  B -- no --> D[Create a session]",
  "  C --> E[Handle the request]",
  "  D --> E",
].join("\n");

/** The cards of the `cards-mermaid` answer: three ways to keep a login session. */
export const SESSION_CARDS = [
  {
    title: "Server-side sessions in Postgres",
    subtitle: "Durable, one more query per request",
    body: "The session lives in a table. Logging out or revoking a device is one delete.",
    url: "https://www.postgresql.org/docs/current/",
    tags: ["durable", "simple"],
  },
  {
    title: "Signed cookies",
    subtitle: "Nothing to look up",
    body: "The session is in the cookie, signed. Revoking one before it expires needs a deny list.",
    url: "https://owasp.org/www-community/controls/",
    tags: ["stateless"],
  },
  {
    title: "A cache in front of the table",
    subtitle: "Fast, and one more thing to run",
    tags: ["fast", "extra service"],
  },
];

/**
 * The surface of the `cards-mermaid` script: a sentence, three cards (one of them without a link)
 * and a graph, in one column of the web's own catalog: what the researcher answers with.
 */
const cardsMermaidSurface = (): Step =>
  ownSurface([
    { id: "root", component: "Column", children: ["intro", "options", "flow"] },
    {
      id: "intro",
      component: "Text",
      text: "Compared on how each one handles revocation and lookups.",
    },
    {
      id: "options",
      component: "Cards",
      title: "Three ways to keep a session",
      layout: "list",
      cards: SESSION_CARDS,
    },
    {
      id: "flow",
      component: "Mermaid",
      title: "How a request meets a session",
      code: SESSION_GRAPH,
      caption: "A request without a cookie gets a new session.",
    },
  ]);

/** The output of the `components-code` terminal: fourteen lines, so it folds (`FOLD_LINES`). */
const TEST_LOG = Array.from({ length: 14 }, (_, i) => `  ✓ case ${i + 1} passes`).join("\n");

/**
 * The surface of the `components-code` script (catalog version 6, group 1): a block of code, a diff, a
 * terminal run that folds, a pull request and a file of the thread, in one column.
 */
const codeFilesSurface = (): Step =>
  ownSurface([
    { id: "root", component: "Column", children: ["code", "diff", "run", "pr", "notes"] },
    {
      id: "code",
      component: "Code",
      title: "Reject the empty password",
      filename: "src/login.ts",
      language: "typescript",
      code: "export function login(password: string) {\n  return password.length > 0;\n}",
    },
    {
      id: "diff",
      component: "Diff",
      title: "src/login.ts",
      diff: [
        "--- a/src/login.ts",
        "+++ b/src/login.ts",
        "@@ -1,3 +1,3 @@",
        " export function login(password: string) {",
        "-  return true;",
        "+  return password.length > 0;",
        " }",
      ].join("\n"),
    },
    {
      id: "run",
      component: "Terminal",
      title: "Tests",
      command: "npm test -- login",
      output: `PASS login\n${TEST_LOG}\n\n14 passing`,
      exitCode: 0,
    },
    {
      id: "pr",
      component: "PullRequest",
      repo: "acme/demo",
      number: 42,
      title: "Reject the empty password",
      state: "open",
      branch: "fix/login",
      checks: { passed: 2, failed: 0, pending: 1 },
      url: "https://github.com/acme/demo/pull/42",
    },
    { id: "notes", component: "FileCard", artifact: NOTES.sha256 },
  ]);

/**
 * The surface of the `components-structure` script (catalog version 6, group 2): a warning, two facts in a row (a Stack) and the state of a
 * migration, a checklist and a timeline of it, tabs whose second tab holds a column, and an accordion of how it was
 * checked. The children of the tabs and of the accordion are components of the surface.
 */
const structureSurface = (): Step =>
  ownSurface([
    {
      id: "root",
      component: "Column",
      children: ["note", "row", "steps", "events", "tabs", "checks"],
    },
    {
      id: "note",
      component: "Callout",
      tone: "warning",
      title: "The database is read-only",
      text: "Writes wait until the migration ends, about ten minutes.",
    },
    { id: "row", component: "Stack", gap: "small", children: ["copied", "kept"] },
    { id: "copied", component: "Text", text: "Rows copied: 1.2 million" },
    { id: "kept", component: "Text", text: "Old columns: kept" },
    {
      id: "steps",
      component: "Checklist",
      title: "Migration",
      items: [
        { label: "Back up the tables", state: "done" },
        { label: "Copy the rows", state: "doing" },
        { label: "Switch the readers", state: "todo" },
        { label: "Drop the old columns", state: "failed" },
      ],
    },
    {
      id: "events",
      component: "Timeline",
      title: "Today",
      events: [
        { time: "09:00", title: "Started", description: "The backup finished in four minutes." },
        { time: "09:04", title: "Copy", state: "doing" },
        { time: "09:20", title: "Dropping the old columns failed", state: "failed" },
      ],
    },
    {
      id: "tabs",
      component: "Tabs",
      tabs: [
        { label: "Overview", child: "overview" },
        { label: "Details", child: "details" },
      ],
    },
    { id: "overview", component: "Text", text: "Two of four steps are done." },
    {
      id: "details",
      component: "Column",
      children: ["detail-a", "detail-b"],
    },
    { id: "detail-a", component: "Text", text: "The copy reads 1.2 million rows." },
    {
      id: "detail-b",
      component: "Text",
      text: "The old columns are kept until the copy is checked.",
    },
    {
      id: "checks",
      component: "Accordion",
      items: [{ title: "How it was checked", child: "check-text" }],
    },
    {
      id: "check-text",
      component: "Text",
      text: "Every table was counted before and after the copy.",
    },
  ]);

/**
 * The surface of the `components-data` script (catalog version 6, group 3): three tiles, a bar chart of two series,
 * a line chart, a pie, a table that sorts and a key-value list.
 */
const dataSurface = (): Step =>
  ownSurface([
    {
      id: "root",
      component: "Column",
      children: ["stats", "runs", "latency", "share", "table", "kv"],
    },
    {
      id: "stats",
      component: "Stats",
      tiles: [
        { label: "Runs", value: "1,204", delta: "+12%", trend: "up" },
        { label: "Failed", value: "3", delta: "−1", trend: "down" },
        { label: "Uptime", value: "99.9%", trend: "flat" },
      ],
    },
    {
      id: "runs",
      component: "Chart",
      type: "bar",
      title: "Runs per day",
      unit: "runs",
      labels: ["Mon", "Tue", "Wed"],
      series: [
        { name: "Passed", values: [30, 42, 38] },
        { name: "Failed", values: [2, 0, 1] },
      ],
    },
    {
      id: "latency",
      component: "Chart",
      type: "line",
      title: "Latency",
      caption: "Median and 95th percentile, in milliseconds.",
      labels: ["Mon", "Tue", "Wed", "Thu"],
      series: [
        { name: "Median", values: [120, 95, 110, 90] },
        { name: "95th", values: [480, 350, 420, 300] },
      ],
    },
    {
      id: "share",
      component: "Chart",
      type: "pie",
      title: "Traffic by service",
      labels: ["Web", "API", "Worker"],
      series: [{ name: "Requests", values: [5, 3, 2] }],
    },
    {
      id: "table",
      component: "Table",
      title: "Services",
      columns: [
        { key: "name", label: "Service" },
        { key: "replicas", label: "Replicas", align: "end" },
        { key: "live", label: "Live" },
      ],
      rows: [
        { name: "web", replicas: 10, live: true },
        { name: "api", replicas: 2, live: false },
        { name: "worker", replicas: 33, live: true },
      ],
    },
    {
      id: "kv",
      component: "KeyValue",
      title: "Deployment",
      pairs: [
        { key: "Region", value: "eu-west" },
        { key: "Public", value: false },
        { key: "Owner", value: null },
      ],
    },
  ]);

/**
 * The surface of the `components-media` script (catalog version 6, group 4): a gallery of two kept pictures, a link
 * with its words, a video (a file the mock keeps as bytes no browser plays) and a sound that plays.
 */
const mediaSurface = (): Step =>
  ownSurface([
    { id: "root", component: "Column", children: ["shots", "docs", "clip", "tone"] },
    {
      id: "shots",
      component: "Gallery",
      title: "Screenshots",
      images: [
        { artifact: RESULTS.sha256, alt: "A bar chart of the results", caption: "Figure 1" },
        { artifact: SHOT_LIST.sha256, alt: "A list of four people" },
      ],
    },
    {
      id: "docs",
      component: "LinkPreview",
      url: "https://www.postgresql.org/docs/current/",
      title: "PostgreSQL documentation",
      description: "The manual of the current release.",
      site: "postgresql.org",
    },
    {
      id: "clip",
      component: "Video",
      artifact: CLIP.sha256,
      title: "The demo",
      caption: "Recorded on Tuesday.",
    },
    {
      id: "tone",
      component: "Audio",
      artifact: TONE.sha256,
      title: "A tone",
      caption: "A tenth of a second of silence.",
    },
  ]);

const working: Step = { kind: "agent_status", data: { status: "working" }, setState: "working" };

/** The gate of a verification scenario (ADR 0018): the sources that must pass and the attempts. */
export type Gate = { require: CheckSource[]; maxAttempts: number; verifier?: string };

const GATE_CHECKS: Gate = { require: ["agent_checks"], maxAttempts: 3 };
/** The verifier agent of the verifier scenarios (`VERIFIER` in fixtures.ts), the only source required. */
const GATE_VERIFIER: Gate = { require: ["verifier"], maxAttempts: 3, verifier: "verifier" };
const VERIFIER_FINDING = "src/login.rs: the empty password is accepted";
const REPOSITORY = "https://github.com/acme/demo.git";
const FINDING = "tests::login fails: expected 200, got 500";

/** The fake agent's commit of an attempt: the attempt as 40 hex digits. */
const commitOf = (attempt: number): string => attempt.toString(16).padStart(40, "0");

/** The agent's `branch` and `checks` artifacts (keys in the order the orchestrator's JSON has). */
function pushed(attempt: number, passes: boolean): Step[] {
  const commit = commitOf(attempt);
  const checks = passes
    ? { commit, passed: true, summary: "3 tests passed" }
    : { commit, findings: [FINDING], passed: false, summary: "1 test failed" };
  return [
    {
      kind: "artifact",
      data: {
        name: "branch",
        mimeType: "application/json",
        text: JSON.stringify({ branch: "agent/fix", commit, repository: REPOSITORY }),
      },
    },
    {
      kind: "artifact",
      data: { name: "checks", mimeType: "application/json", text: JSON.stringify(checks) },
    },
  ];
}

/** The agent finished; under the gate the thread is now verified. */
const completedAndVerifying: Step = {
  kind: "agent_status",
  data: { status: "completed" },
  setState: "verifying",
};

/** The orchestrator's answer of the agent-checks source for an attempt. */
function checked(attempt: number, passes: boolean): Step {
  return {
    kind: "check_result",
    system: true,
    data: passes
      ? {
          attempt,
          commit: commitOf(attempt),
          source: "agent_checks",
          status: "passed",
          summary: "3 tests passed",
        }
      : {
          attempt,
          commit: commitOf(attempt),
          findings: [FINDING],
          source: "agent_checks",
          status: "failed",
          summary: "1 test failed",
        },
  };
}

/** The gate failed and the agent is sent back: `attempt` is the one that starts. */
function reworked(attempt: number): Step {
  return {
    kind: "rework",
    system: true,
    setState: "queued",
    data: {
      attempt,
      findings: [{ findings: [FINDING], source: "agent_checks" }],
      maxAttempts: GATE_CHECKS.maxAttempts,
    },
  };
}

/** One attempt: the agent works, pushes and finishes; the checks answer. */
function attemptSteps(attempt: number, passes: boolean): Step[] {
  return [working, ...pushed(attempt, passes), completedAndVerifying, checked(attempt, passes)];
}

/** The verifier's `pending` card: the orchestrator asked, and the verifier's subagent starts. */
function asked(attempt: number): Step {
  return {
    kind: "check_result",
    system: true,
    data: { attempt, commit: commitOf(attempt), source: "verifier", status: "pending" },
  };
}

/** The verifier's verdict on an attempt, as the orchestrator records it. */
function verdict(attempt: number, passes: boolean): Step {
  return {
    kind: "check_result",
    system: true,
    data: passes
      ? { attempt, commit: commitOf(attempt), source: "verifier", status: "passed" }
      : {
          attempt,
          commit: commitOf(attempt),
          findings: [VERIFIER_FINDING],
          source: "verifier",
          status: "failed",
        },
  };
}

/** The gate failed on the verifier's findings and the agent is sent back: `attempt` is the one that starts. */
function reworkedByVerifier(attempt: number): Step {
  return {
    kind: "rework",
    system: true,
    setState: "queued",
    data: {
      attempt,
      findings: [{ findings: [VERIFIER_FINDING], source: "verifier" }],
      maxAttempts: GATE_VERIFIER.maxAttempts,
    },
  };
}

/**
 * One attempt under the verifier: the agent works, says what it did, pushes and finishes (it runs
 * no checks of its own), and the verifier answers. `answers: false` leaves the verifier asked and
 * silent.
 */
function verifiedSteps(attempt: number, passes: boolean, answers = true): Step[] {
  const [branch] = pushed(attempt, passes);
  return [
    working,
    {
      kind: "agent_message",
      data: {
        messageId: nextMessageId(),
        final: true,
        text: "I pushed the fix: the empty password is rejected now.",
      },
    },
    branch as Step,
    completedAndVerifying,
    asked(attempt),
    ...(answers ? [verdict(attempt, passes)] : []),
  ];
}

const GATE_CI: Gate = { require: ["ci"], maxAttempts: 3 };
const CI_CHECK = "ci/build";

/** The `ci` golden's report of an attempt: the check, the commit of that attempt, the run it links to. */
function ciReport(
  attempt: number,
  passes: boolean,
  over: { name?: string; summary?: string } = {},
): Step {
  return {
    kind: "ci_result",
    system: true,
    data: {
      branch: "agent/fix",
      conclusion: passes ? "success" : "failure",
      name: over.name ?? CI_CHECK,
      provider: "generic",
      repository: "github.com/acme/demo",
      sha: commitOf(attempt),
      summary: over.summary ?? (passes ? "3 tests passed" : "1 test failed: tests::login"),
      url: `https://ci.example.com/runs/${attempt}`,
    },
  };
}

/** One attempt under the CI gate: the agent pushes (no checks of its own) and finishes; CI answers. */
function ciAttemptSteps(attempt: number, passes: boolean): Step[] {
  const commit = commitOf(attempt);
  return [
    working,
    {
      kind: "artifact",
      data: {
        name: "branch",
        mimeType: "application/json",
        text: JSON.stringify({ branch: "agent/fix", commit, repository: REPOSITORY }),
      },
    },
    completedAndVerifying,
    {
      kind: "check_result",
      system: true,
      data: { attempt, commit, source: "ci", status: "pending" },
    },
    ciReport(attempt, passes),
    {
      kind: "check_result",
      system: true,
      data: passes
        ? { attempt, commit, source: "ci", status: "passed", summary: "3 tests passed" }
        : {
            attempt,
            commit,
            findings: [
              `${CI_CHECK}: failure - 1 test failed: tests::login (https://ci.example.com/runs/${attempt})`,
            ],
            source: "ci",
            status: "failed",
            summary: "1 test failed: tests::login",
          },
    },
  ];
}

/** The red report sends the agent back: `attempt` is the one that starts. */
function ciReworked(attempt: number): Step {
  return {
    kind: "rework",
    system: true,
    setState: "queued",
    data: {
      attempt,
      findings: [
        {
          findings: [
            `${CI_CHECK}: failure - 1 test failed: tests::login (https://ci.example.com/runs/${attempt - 1})`,
          ],
          source: "ci",
        },
      ],
      maxAttempts: GATE_CI.maxAttempts,
    },
  };
}

const done: Step = {
  kind: "thread_state",
  data: { state: "done" },
  setState: "done",
  system: true,
};

/** The agent's result, its `completed` status and the orchestrator's `done`. */
function finish(artifactText: string): Step[] {
  return [
    { kind: "artifact", data: { name: "result", text: artifactText, uri: PR_URL } },
    { kind: "agent_status", data: { status: "completed" } },
    { kind: "thread_state", data: { state: "done" }, setState: "done", system: true },
  ];
}

/** An artifact that is a file the artifact store keeps (ADR 0032): the reference, never the bytes. */
const keptFile = (file: MockFile, name: string): Step => ({
  kind: "artifact",
  data: {
    name,
    mimeType: file.mimeType,
    file: { sha256: file.sha256, size: file.bytes.length, filename: file.filename },
  },
});

/**
 * What the coder's `share_file` leaves in the log (the owner's thread of 2026-10-09): the step "Share a
 * file" with the path it was called with, and the artifact the file became, named as the step named
 * it. The agent's words then call the file by that path.
 */
const sharedFile = (n: number, file: MockFile, path: string): Step[] =>
  [
    agentStep(`tool:share${n}`, [], "tool", "Share a file", "running", "start", "file", undefined, {
      input: { path, name: file.filename, repo: "demo" },
    }),
    {
      kind: "artifact" as const,
      data: {
        name: file.filename,
        mimeType: file.mimeType,
        file: { sha256: file.sha256, size: file.bytes.length, filename: file.filename },
      },
    },
    agentStep(`tool:share${n}`, [], "tool", "Share a file", "completed", "end", "file", undefined, {
      output: { text: `shared ${file.filename}` },
    }),
  ].map((step) => ({ ...step, quick: true }));

/** What the model says a described thread is about (the `description` golden's words). */
export const DESCRIPTION = "The person wants a plan for a test.";

/** A description of three sentences: more than a line wide, to be expanded. */
export const LONG_DESCRIPTION =
  "The person wants a plan for adding a test to the session expiry check, so that a session idle for thirty minutes is refused with a 401. The agent read the repository and proposed one test beside the existing ones. Nothing was changed yet.";

/** A sum of sixty terms: wider than any column, so its box scrolls sideways. */
const WIDE_FORMULA = Array.from({ length: 60 }, (_, n) => `x_{${n + 1}}`).join(" + ");

/** The answer of the `code-math` script: two fenced blocks, two display formulas (one wider than the column) and prices. */
export const CODE_MATH_REPLY = [
  "Here is the function and the rule it follows.",
  "",
  "```rust",
  "fn total(prices: &[u32]) -> u32 {",
  '    // sum in cents, so "$5" is 500',
  "    prices.iter().sum()",
  "}",
  "```",
  "",
  "And a block of a language the page has no grammar for:",
  "",
  "```brainfuck",
  "++++++++[>++++++++<-]>+.",
  "```",
  "",
  "The Gaussian integral is",
  "",
  "$$",
  "\\int_{-\\infty}^{\\infty} e^{-x^2}\\,dx = \\sqrt{\\pi}",
  "$$",
  "",
  "And a sum that is wider than the column:",
  "",
  "$$",
  WIDE_FORMULA,
  "$$",
  "",
  "In bash, $$ is the process id; print $$ twice.",
  "",
  "The two plans cost $5 and $10 a month, and the extra seat is $20 more.",
].join("\n");

/** The agent finished, with no artifact: an answer of words and a surface only. */
const finishQuietly: Step[] = [
  { kind: "agent_status", data: { status: "completed" } },
  { kind: "thread_state", data: { state: "done" }, setState: "done", system: true },
];

/**
 * A graph written to get out of the picture: front matter and a directive that turn security and HTML
 * labels off, change the theme and add CSS, a script in a label, an event handler in a label, a click
 * handler and a link. A page that draws it as an image shows a flowchart and nothing else:
 * `window.__mermaidFlag` stays unset.
 */
export const HOSTILE_GRAPH = [
  "---",
  "config:",
  "  securityLevel: loose",
  "  htmlLabels: true",
  "  theme: forest",
  "---",
  '%%{init: {"securityLevel": "loose", "htmlLabels": true, "flowchart": {"htmlLabels": true}, "theme": "dark", "look": "handDrawn", "themeCSS": ".node rect { fill: red }"}}%%',
  "flowchart TD",
  '  A["<img src=x onerror=window.__mermaidFlag=1>"] --> B["<script>window.__mermaidFlag=2</script>"]',
  "  B --> C[Plain end]",
  "  click A call window.__mermaidFlagCallback()",
  '  click C "https://example.com/" "a link"',
].join("\n");

/** One small graph of each kind mermaid draws that an agent is likely to write: `mermaid-kinds`. */
export const GRAPH_KINDS: [string, string][] = [
  ["Flowchart", "flowchart LR\n  A[Start] --> B{Ok?}\n  B -- yes --> C[Done]\n  B -- no --> A"],
  [
    "Sequence",
    "sequenceDiagram\n  participant W as Web\n  participant O as Orchestrator\n  W->>O: run\n  O-->>W: events",
  ],
  ["Class", "classDiagram\n  class Session {\n    +id\n    +expire()\n  }\n  Session <|-- Cookie"],
  ["State", "stateDiagram-v2\n  [*] --> Idle\n  Idle --> Busy: start\n  Busy --> [*]"],
  ["Entity relationship", "erDiagram\n  USER ||--o{ SESSION : has\n  USER { string name }"],
  [
    "Gantt",
    "gantt\n  title Plan\n  dateFormat YYYY-MM-DD\n  section A\n  Task :a1, 2026-10-01, 3d",
  ],
  ["Pie", 'pie title Share\n  "A" : 60\n  "B" : 40'],
  ["Mind map", "mindmap\n  root((Sessions))\n    Cookies\n    Tokens"],
  ["Timeline", "timeline\n  title Steps\n  2026 : Plan\n  2027 : Ship"],
  ["Git graph", "gitGraph\n  commit\n  branch dev\n  commit\n  checkout main\n  merge dev"],
];

export const nextMessageId = (() => {
  let n = 0;
  return () => `m-${++n}`;
})();

/**
 * The pieces of a reply as a sender relays them while the model writes it: `parts` joined is the
 * reply. `last` ends it (the log's message closes the live one), `open` leaves it unfinished, and
 * `abandoned` gives the stream up after its words (the model failed). `from` is how much of the reply
 * was said before `parts` (the pieces that go on after a hold).
 */
function livePieces(
  messageId: string,
  parts: readonly string[],
  end: "last" | "open" | "abandoned" = "last",
  from = 0,
  kind?: "reasoning",
): Step[] {
  let offset = from;
  const steps: Step[] = parts.map((text, i) => {
    const piece: Step = {
      live: {
        messageId,
        offset,
        text,
        end: end === "last" && i === parts.length - 1 ? "last" : "open",
        ...(kind ? { kind } : {}),
      },
    };
    offset += text.length;
    return piece;
  });
  if (end === "abandoned") {
    steps.push({
      live: { messageId, offset, text: "", end: "abandoned", ...(kind ? { kind } : {}) },
    });
  }
  return steps;
}

/** What a model in thinking mode wrote before its reply (ADR 0044), in the pieces it is written in. */
const THINK_PARTS = [
  "The user wants Fibonacci in Rust. ",
  "I should write the iterative version, ",
  "since it needs no recursion, ",
  "and then say how it works.",
];
const THINK_TEXT = THINK_PARTS.join("");

/** A reply in Markdown, in the pieces a model writes it in (a paragraph, then a list). */
const LONG_PARTS = [
  "I'll start with the failing test, ",
  "then make the smallest change ",
  "that fixes it.\n\n",
  "- add a regression test for `parse()`\n",
  "- fix the off-by-one in the loop\n",
  "- run the suite and open a pull request\n\n",
  "I will tell you ",
  "when it is green.",
];
const LONG_REPLY = LONG_PARTS.join("");

/**
 * The coder scenarios of the screenshots (`pnpm screens`): a coding agent's run the way a chat shows
 * it, from its steps to a pull request. Mock only; the wording of the steps is the mock's, not
 * adam-coder's (unverified).
 */
const CODER_REPOSITORY = "https://github.com/acme/demo.git";
const CODER_BRANCH = "agent/fix-login-redirect";
const CODER_PR = "https://github.com/acme/demo/pull/12";

/** A `working` status with the agent's words for the step. */
const doing = (detail: string): Step => ({
  kind: "agent_status",
  data: { status: "working", detail },
});

/**
 * One report of a step of the agent's work (an `agent_step` event, ADR 0025). The ids are the
 * orchestrator's (`<task id>/<agent's id>`); the mock has no task ids, so the golden's `T` stands
 * in for it.
 */
const agentStep = (
  id: string,
  path: string[],
  kind: "subagent" | "tool" | "command" | "message",
  label: string,
  state: "running" | "waiting" | "completed" | "failed" | "canceled",
  phase: "start" | "update" | "end",
  icon?: string,
  detail?: string,
  io?: StepIo,
): Step => ({
  kind: "agent_step",
  data: {
    id: `T/${id}`,
    path: path.map((p) => `T/${p}`),
    kind,
    label,
    state,
    phase,
    ...(icon ? { icon } : {}),
    ...(detail ? { detail } : {}),
    ...(io?.input ? { input: io.input } : {}),
    ...(io?.output ? { output: io.output } : {}),
    ...(io?.ioDropped ? { ioDropped: true } : {}),
  },
});

/**
 * The asks of an agent that coordinates (ADR 0026, `ask_agent`), as the orchestrator logs them
 * (docs/api/thread-tools-v1.md, "The child task"): `ask_started` is the asker's, `ask_finished` the
 * asked agent's, and the tool calls an asked agent relays are steps whose path is the ask's step
 * (`ask-<n>`, no task id in front of it). The agents are the mock's own: the thread's agent asks
 * the reviewer, which asks the verifier; then it asks the verifier, which fails.
 */
const askStarted = (
  by: string,
  n: number,
  agent: string,
  asker: string,
  text: string,
  parentStepId?: string,
): Step => ({
  kind: "ask_started",
  as: asker,
  data: {
    ask: n,
    agent,
    by,
    depth: by === "main" ? 1 : 2,
    text,
    stepId: `ask-${n}`,
    ...(parentStepId ? { parentStepId } : {}),
  },
});

const askFinished = (
  n: number,
  agent: string,
  state:
    | "completed"
    | "input_required"
    | "auth_required"
    | "failed"
    | "rejected"
    | "canceled"
    | "timed_out",
  said: {
    text?: string;
    question?: string;
    error?: string;
    artifacts?: { name: string; uri?: string }[];
  },
): Step => ({
  kind: "ask_finished",
  as: agent,
  data: { ask: n, state, ...said },
});

/** A tool call an asked agent relayed: a step under the ask (`path: ["ask-<n>"]`), as the asked agent. */
const relayedBy = (
  agent: string,
  n: number,
  id: string,
  label: string,
  state: "running" | "completed" | "failed",
  phase: "start" | "end",
  io?: StepIo,
): Step => ({
  kind: "agent_step",
  as: agent,
  data: {
    id,
    path: [`ask-${n}`],
    kind: "tool",
    label,
    state,
    phase,
    icon: "mcp-server:websearch",
    ...(io?.input ? { input: io.input } : {}),
    ...(io?.output ? { output: io.output } : {}),
  },
});

/** The first ask of the story: the reviewer, which asks the verifier, which searches the web. */
const askStory = (finished: boolean): Step[] => [
  askStarted(
    "main",
    1,
    "reviewer",
    "adam",
    "Review the plan for the parser and say what is missing.",
  ),
  askStarted(
    "ask:1",
    2,
    "verifier",
    "reviewer",
    "Check the claims in the plan against the sources.",
    "ask-1",
  ),
  relayedBy("verifier", 2, "tool-ask-2a", "Web search \u00b7 search", "running", "start", {
    input: { query: "parser plan claims", limit: 3 },
  }),
  ...(finished
    ? [
        relayedBy("verifier", 2, "tool-ask-2a", "Web search \u00b7 search", "completed", "end", {
          output: { text: "1. Parsing in Rust - https://example.org/mock-search/1" },
        }),
        askFinished(2, "verifier", "completed", {
          text: "The claims hold: the sources agree with the plan.",
          artifacts: [{ name: "sources", uri: PR_URL }],
        }),
        askFinished(1, "reviewer", "completed", {
          text: "The plan holds. Missing: a test for the empty input.",
        }),
      ]
    : []),
];

/** The second ask: the verifier is asked and fails; the thread's agent goes on and says so. */
const failedAsk: Step[] = [
  askStarted("main", 3, "verifier", "adam", "Run the full checks on the branch."),
  askFinished(3, "verifier", "failed", {
    error: "the verifier did not answer: connection refused",
  }),
];

/**
 * What a step carries besides its words (ADR 0030): the input (an object) on its start or, for a
 * step reported once as it ended, with that one report; the output on its end. The mock says them
 * the way the orchestrator logs them: redacted (`"[redacted]"`) and cut (`truncated`, `bytes`).
 */
type StepIo = {
  input?: Record<string, unknown>;
  output?: { text: string; truncated?: true; bytes?: number; error?: true };
  /** The job's budget had no room for the step's input and output. */
  ioDropped?: true;
};

/**
 * What the agent says while it works, as the log has it since ADR 0031: a final message the
 * adapter marked `working` (said on a `working` status, before a tool call). With no purpose it is
 * the same words with no mark, as a plain A2A agent or a log from before the mark says them.
 */
const said = (
  text: string,
  purpose: "working" | "answer" | undefined,
  messageId = nextMessageId(),
): Step => ({
  kind: "agent_message",
  data: { messageId, final: true, text, ...(purpose ? { purpose } : {}) },
});

/** One finished tool step, reported once as it ended, with what it was called with and returned. */
const tool = (n: number, label: string, icon: string, io?: StepIo, failed?: string): Step => ({
  ...agentStep(
    `tool:n${n}`,
    [],
    "tool",
    label,
    failed ? "failed" : "completed",
    "end",
    icon,
    failed,
    io,
  ),
  quick: true,
});

/** The surface the coder draws mid-turn (`show`): what the drawing holds, as two cards. */
const drawingSurface = (): Step =>
  ownSurface([
    { id: "root", component: "Column", children: ["intro", "shapes"] },
    { id: "intro", component: "Text", text: "The export, as the shapes it holds" },
    {
      id: "shapes",
      component: "Cards",
      title: "What the drawing holds",
      layout: "list",
      cards: [
        { title: "Background", subtitle: "A rectangle, 800 by 450", tags: ["fill #0b1020"] },
        {
          title: "Sun",
          subtitle: "A circle of radius 70",
          body: "Centred at 640, 120.",
          tags: ["#f5b942"],
        },
      ],
    },
  ]);

/**
 * The owner's coder chat of 2026-10-02, in its shape and in other words: the coder says a sentence
 * before each tool call, a test run fails once, a surface is drawn mid-turn and the turn ends with
 * one answer. In the log since ADR 0031 each sentence is marked `working` and the last words
 * `answer`; with `marked` false none is (an older log), and the screen reads the turn by its rule.
 */
const coderNotes = (marked: boolean): Step[] => {
  const w = marked ? "working" : undefined;
  const answer = [
    "The drawing is exported, and its shape is in the cards above.",
    "",
    "**What I built:** a scratch project `canvas-draw`, a tiny Node.js drawing layer with no dependencies.",
    "",
    "- `src/draw.js` builds the picture from rectangles and circles",
    "- `src/export.js` writes it as an SVG",
    "- seven tests cover both, and they all pass",
    "",
    "Say the word and I will turn it into a repository.",
  ].join("\n");
  return [
    working,
    said("I'll build something small in a scratch project first, then show you the export.", w),
    tool(1, "start_scratch", "tool", { input: { name: "canvas-draw" }, output: { text: "ready" } }),
    said(
      "Your screen draws text, cards and diagrams, not images. So Node draws it and I show its shapes.",
      w,
    ),
    tool(2, "write_file", "edit", {
      input: { path: "src/draw.js" },
      output: { text: "wrote 41 lines" },
    }),
    tool(3, "write_file", "edit", {
      input: { path: "src/export.js" },
      output: { text: "wrote 23 lines" },
    }),
    said("Now the tests for both.", w),
    tool(4, "write_file", "edit", {
      input: { path: "test/draw.test.js" },
      output: { text: "wrote 58 lines" },
    }),
    tool(
      5,
      "run_checks",
      "test",
      { input: { check: "npm test" }, output: { text: "2 of 7 failed", error: true } },
      "checks failed: npm test",
    ),
    said(
      "Node 24 wants an explicit glob for the test directory. I'll fix the script, not the tests.",
      w,
    ),
    tool(6, "apply_patch", "edit", {
      input: { path: "package.json" },
      output: { text: "patched" },
    }),
    tool(7, "run_checks", "test", { input: { check: "npm test" }, output: { text: "7 passed" } }),
    said("All 7 tests pass. Now I'll export the drawing.", w),
    tool(8, "run_command", "execute", {
      input: { command: "npm run render" },
      output: { text: "wrote out/drawing.svg" },
    }),
    said("Here is the drawing. Your screen has no images, so these are its shapes.", w),
    agentStep("tool:n9", [], "tool", "show", "running", "start", "tool"),
    drawingSurface(),
    agentStep("tool:n9", [], "tool", "show", "completed", "end", "tool"),
    tool(10, "read_file", "read", {
      input: { path: "out/drawing.svg" },
      output: { text: "<svg …>" },
    }),
    said(answer, marked ? "answer" : undefined),
    { kind: "agent_status", data: { status: "completed", detail: answer } },
    done,
  ];
};

/** The coder's branch, checks and pull request artifacts for a commit. */
function coderPushed(
  commit: string,
  checks: { passed: boolean; summary: string; findings?: string[] },
): Step[] {
  return [
    {
      kind: "artifact",
      data: {
        name: "branch",
        mimeType: "application/json",
        text: JSON.stringify({ branch: CODER_BRANCH, commit, repository: CODER_REPOSITORY }),
      },
    },
    {
      kind: "artifact",
      data: {
        name: "checks",
        mimeType: "application/json",
        text: JSON.stringify({ commit, ...checks }),
      },
    },
  ];
}

const coderPullRequest: Step = {
  kind: "artifact",
  data: {
    name: "pull_request",
    mimeType: "application/json",
    text: JSON.stringify({
      branch: CODER_BRANCH,
      number: 12,
      repository: "github.com/acme/demo",
      title: "Fix the redirect loop after signing in",
      url: CODER_PR,
    }),
  },
};

const CODER_SUMMARY = [
  "I fixed the redirect loop after signing in.",
  "",
  "**What was wrong:** after a successful sign-in the `next` parameter still pointed at `/login`, so the page sent you back to itself.",
  "",
  "**What I changed**",
  "- `src/auth/login.rs`: a `next` that points at an auth page now falls back to `/`",
  "- a regression test, `login::redirects_home_after_sign_in`",
  "",
  "```rust",
  'if next.starts_with("/login") {',
  '    next = "/".into();',
  "}",
  "```",
  "",
  "All 42 tests pass, and the pull request is ready for review.",
].join("\n");

/**
 * What the `sources` scenario says: links the panel's Sources tab lists (a doc, the pull request it
 * opened, a run), a link inside code that it must not, and one that is not http(s).
 */
const SOURCES_SUMMARY = [
  `I fixed the redirect loop and opened ${CODER_PR}.`,
  "",
  "- why it loops: see [the axum redirect docs](https://docs.rs/axum/latest/axum/response/struct.Redirect.html)",
  "- the run: [CI on the branch](https://ci.example.com/runs/12)",
  "- run `curl https://example.com/only-in-code` to see it in code (not a source)",
  "- [not a link we open](javascript:alert(1))",
].join("\n");

const coderWork: Step[] = [
  working,
  doing("Preparing the workspace"),
  doing("Reading src/auth/login.rs and its tests"),
  doing("$ cargo test -p auth login::"),
  doing("Fixing the redirect in src/auth/login.rs"),
  doing("$ cargo test -p auth"),
];

/** One child of OpenCode's: a read, an edit, a search or a command, reported once, as it ended. */
const openCodeChild = (
  n: number,
  label: string,
  kind: "tool" | "command",
  icon: string,
  failed?: string,
  io?: StepIo,
): Step => ({
  ...agentStep(
    `acp:c2:${n}`,
    ["tool:c2"],
    kind,
    label,
    failed ? "failed" : "completed",
    "end",
    icon,
    failed,
    io,
  ),
  quick: true,
});

/** What OpenCode does in the `Delegate` scenarios, in order: a failing test run among them. */
const OPENCODE_WORK: [string, "tool" | "command", string, string?, StepIo?][] = [
  [
    "read src/auth/login.rs",
    "tool",
    "read",
    undefined,
    {
      input: { path: "src/auth/login.rs" },
      output: {
        text: 'pub fn login(req: &Request) -> Redirect {\n    let next = req.query("next");\n    Redirect::to(next.unwrap_or("/"))\n}\n',
      },
    },
  ],
  ["read src/auth/session.rs", "tool", "read"],
  [
    "search the repository for next=",
    "tool",
    "search",
    undefined,
    {
      input: { pattern: "next=", glob: "**/*.rs" },
      output: {
        text: 'src/auth/login.rs:2: let next = req.query("next");\ntests/login.rs:9: get("/login?next=/billing")',
      },
    },
  ],
  ["read tests/login.rs", "tool", "read"],
  ["cargo build -p auth", "command", "execute"],
  [
    "cargo test -p auth login::",
    "command",
    "execute",
    "1 failed, 41 passed",
    {
      input: { command: "cargo test -p auth login::", cwd: "/work/demo" },
      output: {
        text: "running 42 tests\n...\nfailures:\n    login::keeps_the_next_url\n\ntest result: FAILED. 41 passed; 1 failed",
        error: true,
      },
    },
  ],
  ["read the failing test's output", "tool", "read"],
  ["edit src/auth/login.rs", "tool", "edit"],
  ["edit tests/login.rs", "tool", "edit"],
  ["cargo fmt --all", "command", "execute"],
  ["cargo clippy -p auth", "command", "execute"],
  ["cargo test -p auth login::", "command", "execute"],
  ["cargo test -p auth", "command", "execute"],
  ["git diff --stat", "command", "git"],
];

/** The coder hands the work to OpenCode: `count` of its steps from the list above, then its end. */
const openCodeSteps = (count: number, finish: boolean): Step[] => [
  agentStep("tool:c2", [], "subagent", "OpenCode", "running", "start", "agent"),
  ...OPENCODE_WORK.slice(0, count).map(([label, kind, icon, failed, io], i) =>
    openCodeChild(i + 1, label, kind, icon, failed, io),
  ),
  ...(finish
    ? [agentStep("tool:c2", [], "subagent", "OpenCode", "completed", "end", "agent")]
    : []),
];

/**
 * The reason of the `fail-long` scenario: a type checker's output, as a failed `yarn check` left it in a
 * finding. A first line that says what failed, then code frames, a stack of paths and one line of a single
 * unbreakable token (a minified path), which must scroll inside its own block and never widen the page.
 */
/**
 * The tokens of one model call (`model_usage`, ADR 0056) as the orchestrator logs it from an agent that
 * lists `usage/v1`. The mock has no task ids, so `T` stands in for the thread's agent's task (as for
 * steps) and `T-ask-<n>` for an asked agent's; the server fills `job` and `agent`.
 */
const usageCall = (
  call: string,
  model: string,
  input: number,
  output: number,
  more: {
    contextWindow?: number;
    path?: string[];
    reasoning?: number;
    cached?: number;
    task?: string;
    as?: string;
  } = {},
): Step => ({
  kind: "model_usage",
  ...(more.as ? { as: more.as } : {}),
  data: {
    task: more.task ?? "T",
    call,
    path: more.path ?? [],
    provider: "openai",
    model,
    inputTokens: input,
    outputTokens: output,
    totalTokens: input + output,
    ...(more.reasoning !== undefined ? { reasoningTokens: more.reasoning } : {}),
    ...(more.cached !== undefined ? { cachedInputTokens: more.cached } : {}),
    ...(more.contextWindow !== undefined ? { contextWindow: more.contextWindow } : {}),
  },
});

/** A task's totals when it ended (`model_usage_total`): one entry per model. */
const usageTotal = (
  totals: { model: string; input: number; output: number; reasoning?: number; cached?: number }[],
  more: { task?: string; path?: string[]; as?: string } = {},
): Step => ({
  kind: "model_usage_total",
  ...(more.as ? { as: more.as } : {}),
  data: {
    task: more.task ?? "T",
    ...(more.path ? { path: more.path } : {}),
    totals: totals.map((t) => ({
      provider: "openai",
      model: t.model,
      inputTokens: t.input,
      outputTokens: t.output,
      totalTokens: t.input + t.output,
      ...(t.reasoning !== undefined ? { reasoningTokens: t.reasoning } : {}),
      ...(t.cached !== undefined ? { cachedInputTokens: t.cached } : {}),
    })),
  },
});

/** The window the mock's models are configured with (adam's compose sets `MODEL_CONTEXT_WINDOW=131072`). */
const WINDOW = 131_072;

/**
 * The `usage` golden's turn: the agent's own call, a sub-agent step with a call of a smaller model under
 * it, the agent's second call, its answer and the task's totals. `hot` makes the agent's last call fill
 * 82 % of the window (amber) and adds an asked agent's call, for the screenshots.
 */
const usageTurn = (hot: boolean): Step[] => {
  const last = hot ? 107_500 : 2400;
  return [
    working,
    usageCall("c1", "glm-5.3", 1200, 80, { contextWindow: WINDOW, cached: 1000 }),
    agentStep("tool:c2", [], "subagent", "Researcher", "running", "start", "agent"),
    usageCall("c2", "glm-5.3-mini", 600, 40, { contextWindow: 65_536, path: ["T/tool:c2"] }),
    agentStep("tool:c2", [], "subagent", "Researcher", "completed", "end", "agent"),
    ...(hot
      ? [
          askStarted("main", 1, "reviewer", "adam", "Check the summary against the sources."),
          usageCall("c1", "glm-5.3", 3100, 210, {
            contextWindow: WINDOW,
            path: ["ask-1"],
            task: "T-ask-1",
            as: "reviewer",
          }),
          usageTotal([{ model: "glm-5.3", input: 3100, output: 210 }], {
            task: "T-ask-1",
            path: ["ask-1"],
            as: "reviewer",
          }),
          askFinished(1, "reviewer", "completed", { text: "The summary holds." }),
        ]
      : []),
    usageCall("c3", "glm-5.3", last, 120, { contextWindow: WINDOW, reasoning: 20 }),
    {
      kind: "agent_message",
      data: { messageId: nextMessageId(), final: true, text: hot ? "Summary written." : "Done." },
    },
    usageTotal([
      { model: "glm-5.3", input: 1200 + last, output: 200, reasoning: 20, cached: 1000 },
      { model: "glm-5.3-mini", input: 600, output: 40 },
    ]),
    ...finishQuietly,
  ];
};

export const LONG_FAILURE = [
  "yarn check failed: 3 type errors in 2 files",
  "",
  "src/app/page.tsx:12:7 - error TS2322: Type 'string' is not assignable to type 'number'.",
  "",
  '12   const count: number = "three";',
  "           ~~~~~",
  "",
  "src/lib/util.ts:40:3 - error TS2304: Cannot find name 'cache'.",
  "",
  "40   cache.set(key, value);",
  "     ~~~~~",
  "",
  ...Array.from(
    { length: 24 },
    (_, i) => `    at checkFile (node_modules/typescript/lib/tsc.js:${1000 + i}:13)`,
  ),
  `    see ${"/very/long/path/without/any/break/".repeat(12)}report.json`,
  "",
  "Found 3 errors in 2 files.",
].join("\n");

/** The question set of the `questions-code` script: one question whose options have a `code`. */
export const FIX_SET = {
  v: 1,
  askId: "ask-fix",
  title: "Before I change it",
  questions: [
    {
      id: "fix",
      kind: "single",
      prompt: "Which fix?",
      description: "Both stop the crash.",
      options: [
        {
          id: "retry",
          label: "Retry three times",
          description: "Slower, no change for the person",
          code: "let page = retry(3, || fetch(url))?;\nrender(page)",
          recommended: true,
        },
        { id: "fail", label: "Fail at once", code: "render(fetch(url)?)" },
      ],
    },
  ],
};

/** The question set of the `questions` script: one question of every kind (docs/api/questions-v1.md, section 3). */
export const OFFSITE_SET = {
  v: 1,
  askId: "ask-offsite",
  title: "Before I book the offsite",
  intro: "Six quick questions. You can skip the optional ones.",
  questions: [
    {
      id: "venue",
      kind: "single",
      prompt: "Which venue?",
      description: "The team votes on this on Friday.",
      options: [
        { id: "ilomba", label: "Ilomba Lodge", description: "Beach, 12 rooms", recommended: true },
        { id: "framotel", label: "Hotel Framotel", description: "Town centre, 14 rooms" },
      ],
    },
    {
      id: "activities",
      kind: "multiple",
      prompt: "What should the team do?",
      required: false,
      max: 2,
      options: [
        { id: "beach", label: "Beach clean-up" },
        { id: "falls", label: "Pirogue trip to the falls" },
        { id: "hike", label: "Hike" },
      ],
    },
    { id: "day", kind: "date", prompt: "Which day?", min: "2026-11-16", max: "2026-11-27" },
    {
      id: "budget",
      kind: "number",
      prompt: "Budget per person",
      min: "20000",
      max: "150000",
      step: "5000",
      unit: "EUR",
    },
    {
      id: "notes",
      kind: "text",
      prompt: "Anything I should know?",
      required: false,
      multiline: true,
      maxLength: 200,
    },
    {
      id: "guests",
      kind: "file",
      prompt: "The guest list",
      required: false,
      mediaTypes: ["text/csv"],
      maxFiles: 2,
    },
  ],
};

/**
 * The scripts tell the story the real orchestrator tells (`docs/api/examples/*.events.json`,
 * written by `orchestrator/crates/e2e/tests/golden.rs`): agent text arrives as one final
 * `agent_message`, an agent failure is `agent_status: failed` with its detail (no `error`
 * event), and the trigger words are those of the orchestrator's fake agent.
 *
 * Trigger words, matched against the FIRST word of the first message (like the fake agent):
 * - `ask`: asks "Which branch?" and blocks; the follow-up resumes to done.
 * - `questions`: asks a question set of `questions/v1` with one question of every kind (`OFFSITE_SET`) and blocks; the answer
 *   `{askId, answers}` resumes it to done, as `answered: venue=… day=…` (`answerWords`), and Not now as `answered: skipped`.
 * - `questions-code`: asks one question whose options have a `code` (`FIX_SET`) and blocks; the answer resumes it to done.
 * - `ui`: sends an A2UI surface (a title and a button) with the question "Pick one" and blocks; the
 *   owner's action on the surface (`forwardedProps.a2uiAction`) resumes to done, as `ui-action <name>`.
 * - `choices`: sends a surface of the web's own catalog with a Choices of three questions (a database
 *   and where it runs, with an "Other", a login: the last one several and optional) and asks "Three questions"; the
 *   answers (`forwardedProps.a2uiAction`, `context.answers`) resume it to done, as
 *   `ui-action answer db=pg auth=none deploy=k8s,compose` (what was chosen, in question order).
 * - `choices-v5`: a Choices of version 5: a title, a description, a free box and four questions (a radio list with a
 *   help line, a default, an icon and a recommended option; checkboxes with a minimum of 1 and a maximum of 2; a short
 *   text; an optional long text), then done as `ui-action answer db=pg envs=dev name=text:… note:…`.
 * - `choices-v7`: one form of the five kinds of catalog version 7 (a yes or no, a number, a scale, a day, a rank). The agent
 *   validates the answer as a receiver does (mock/receiver.ts): a valid one ends the job as `answered: ui-action answer ship=no
 *   budget=250.5 …`; one that fails is not acted on, the agent names the question and the rule and asks again (a form of its own, `s2`).
 * - `choices-v8`: the coder shares a screenshot, then asks two questions that SHOW what they ask about (catalog version 8): the
 *   first a screenshot and a diagram before its radio buttons, the second (a yes or no) two cards and a chart before its
 *   two choices; the answers resume it to done as `ui-action answer layout=list ship=yes`.
 * - `choices-v8-bad`: two surfaces the web refuses whole, each by a rule of version 8 (a question that shows another
 *   Choices, rule `schema`; one whose shown text is also placed, rule `expansion`), then done.
 * - `plan`: an agent whose plan is ONE surface (`plan-run-1`) that it sends again, whole, each time the plan changes: in the
 *   first run it creates it (four steps), checks one off and notes another, then asks "Carry on?"; after a message, in a second
 *   run, it checks the next off, drops the third with a note, adds two, and finishes. Five copies, one checklist.
 * - `plan-rewrite`: a plan of ORIGINAL words, "Go ahead?", blocked; after the person's message the plan is sent again with REWRITTEN words.
 * - `plan-burst`: one hundred copies of the plan in one job with no pause, then done.
 * - `choices-deck`: the coder shares two screenshots, then asks with a Choices of an image deck (each option a
 *   picture of a shared file, one recommended) and a searchable list of twelve ways to log in (several, at most
 *   three) and a free box; the answers resume it to done as `ui-action answer layout=matches login=github,passkey`.
 * - `cards-mermaid`: one answer of text, a surface of the web's own catalog with three Cards (one
 *   without a link) and a Mermaid graph, then done: what the researcher answers with. No result artifact.
 * - `components-media`: one answer of text and a surface of the catalog's version 6, group 4: a Gallery of two kept pictures,
 *   a LinkPreview, a Video (a kept file no browser plays: its fallback) and an Audio (a kept sound), then done.
 * - `components-data`: one answer of text and a surface of the catalog's version 6, group 3: three Stats tiles, a bar and
 *   a line chart, a pie, a Table that sorts and a KeyValue, then done.
 * - `components-structure`: one answer of text and a surface of the catalog's version 6, group 2: a Stack, a Callout, a
 *   Checklist, a Timeline, Tabs whose children are components of the surface, and an Accordion, then done.
 * - `components-code`: one answer of text and a surface of the catalog's version 6, group 1: a Code, a Diff, a Terminal whose
 *   output folds, a PullRequest and a FileCard of a kept file (`notes.txt`), then done.
 * - `code-math`: mock only, one answer in Markdown that shows what the web draws in text: a fenced `rust` block, a fenced
 *   block of a language the web does not bundle (`brainfuck`, stays plain), two display formulas (`$$` on lines of its own, one of them wider than the column) and a sentence with
 *   dollar prices that must not be read as math; then done. (The first word is the trigger, as for every script here.)
 * - `verify-pass`, `verify-red-once`, `verify-red`: the verification gate (ADR 0018, requires the
 *   agent's own checks, 3 attempts): the checks pass at once, fail once and then pass, or always fail.
 * - `verify-reviewed`: the gate asks a verifier agent (ADR 0018, requires the `verifier` source, 3
 *   attempts): the verifier finds something in attempt 1, the agent is sent back, and the verifier
 *   passes attempt 2. `verify-reviewed-red`: the verifier never passes it (`checks_failed`). The
 *   verifier is a subagent of its own, `sub-verify-<n>`.
 * - `verify-ci`: the gate on CI (ADR 0017, ADR 0018, `ci.required` = `ci/build`): a red `ci/build` for the
 *   first commit, the agent sent back, a green one for the second (the `ci` golden).
 * - `steps`: nested steps (ADR 0025, the `steps` golden): a sub-agent step `OpenCode`, a command `npm test`
 *   under it that fails (`1 failed`), the sub-agent's end, the agent's words and `completed`.
 * - `steps-io`: mock only: what a tool step can carry (ADR 0030), one leaf step of each shape: a search with its
 *   input (start) and output (end), a cut output (`truncated`, `bytes`), an input too big to keep
 *   (`{_cut, bytes}`), a failed command whose output is its error, a step the job's budget had no room for
 *   (`ioDropped`), and a step with none. The `steps` golden's `npm test` carries input and output too.
 * - `relay`: mock only: calls of attached MCP servers as the orchestrator reports them (thread-tools-v1, "The
 *   step of a call", `icon: "mcp-server:<id>"`): a web search of a server with an icon, one of a server the
 *   list has no icon for (the generic icon), one that failed, one of a server the deployment no longer lists;
 *   the answer and done. The orchestrator does not relay yet (slice 8's second half): the mock plays the story.
 * - `steps-ask`: the same sub-agent with a command that is `waiting` when the agent asks "Allow rm -rf
 *   build?" and blocks (the `steps-ask` golden); the answer ends the command and the sub-agent.
 * - `ask-agent`: an agent asks agents (ADR 0026): the thread's agent asks the Reviewer, which asks the Verifier (which
 *   searches the web, a step under its ask), both answer; then it asks the Verifier again and that one fails ("the
 *   verifier did not answer: connection refused"). The story of the `ask-agent` golden in the mock's agents.
 *   `ask-hold`: the same, held while the two asks run (one nested in the other, the search running) until the test
 *   releases the run (`POST /__mock/release`) or the person stops it, which ends them as canceled.
 * - `slow`: works until cancelled. `gate`: works until a test releases the run (`POST /__mock/release`), then the result and done.
 * - `fail`: `agent_status: failed` with detail, thread failed.
 * - `fail-long`: the same with a long finding of several lines, what a failed `yarn check` leaves (the owner's
 *   exports of 2026-10-06: a type checker's output with code frames, one line a path too long to wrap): the
 *   failure callout shows its first line and the rest behind "Show details".
 * - `talk`: a status with text, one agent message, the result.
 * - `suggest`: the `talk` story, then the suggestions the orchestrator's model writes for the job
 *   (`thread_suggested`, ADR 0035 amended 2026-11-28; the `suggestions` golden). They fill the
 *   message box and never send (ADR 0013, rule 7).
 * - `describe`: the same as `talk`, then, after the thread is done, the description the orchestrator's model
 *   writes for it (`thread_described`, `source: model`, ADR 0035; the `description` golden). `describe-long`: the
 *   same with a description of three sentences, longer than a line (`Plan …` is that one in plain words, for the
 *   screenshots and the e2e of descriptions). A description a person wrote is never
 *   replaced by one of these.
 * - `file`: one artifact that is a file the artifact store keeps (ADR 0032: a PNG, `chart.png`, the reference in
 *   the event's `file`), then done (the `file` golden). The mock serves it as `getArtifact` does.
 * - anything else (`echo`): working, result artifact (a PR link), done.
 *
 * Mock only, files (ADR 0032, plan 10 S12): `file-image` is the `file` scenario's chart, then an `Image` of the
 * catalog (v4) that places it by its hash in an answer; `file-image-foreign` names a hash the thread does not hold
 * (the surface is refused); `file-svg` keeps an SVG written to run a script and load a stylesheet and an image (the
 * browser's e2e draws it as an `<img>`); `files` keeps three files, an image, a text file and an archive; `inline-images` is the
 * coder's `share_file` (a step with the path, the artifact) for two screenshots and an archive, and an answer that
 * places the screenshots by their paths, and one path nobody shared; `file-lost` is an
 * artifact the store did not keep (no `file`) and the error that says why (the file is too large to keep).
 *
 * Mock-only, not produced by the current orchestrator:
 * - `ui-bad`: an A2UI surface the renderer refuses, then the result and done.
 * - `cards-bad`: a Cards whose card has no title and a `javascript:` link: refused (rule `schema`, which
 *   comes first). `cards-bad-url`: a card whose link passes the schema (it starts with `https://`) and not
 *   the rule of ADR 0013 (user information in it): refused (rule `url`). The surface is not drawn.
 * - `mermaid-bad`: a Cards and a graph that does not parse: the cards are drawn, the graph says it
 *   could not be drawn and shows its source. `mermaid-hostile`: a graph that tries to switch its
 *   own security off (a directive, front matter, HTML in a label, a click handler): drawn as a plain image.
 * - `mermaid-kinds`: ten graphs in one surface, one of each kind an agent is likely to write (flowchart,
 *   sequence, class, state, entity relationship, Gantt, pie, mind map, timeline, git graph).
 * - `catalog-newer`: the thread was opened by a newer version of the app (its UI catalog is version
 *   99) and the agent sends a surface of that catalog with a component this build does not have:
 *   the renderer says it needs a newer version of the app. Then the result and done.
 * - `catalog-unknown`: the same surface in a thread whose catalog is this build's: the agent used a
 *   component the catalog does not have, and the surface is refused (rule `catalog`).
 * - `verify-ci-stale`: a gate on CI and the agent's checks. CI answers pending, then a stale answer of an
 *   older push, then passes (`check_result` cards replaced in place, a stale one of its own), each
 *   report with its `vymalo.ci` card.
 * - `verify-wait`: the same gate, and CI never answers: the thread stays `verifying` until cancelled.
 * - `verify-reviewed-wait`: the verifier is asked and never answers: its subagent stays open (and is
 *   told to a client that joins) until the thread is cancelled.
 * - `partial`: streams a partial `agent_message` and replaces it by its final version.
 * - `unreachable`: the delivery was dead-lettered: an `error` event, thread blocked.
 *
 * Mock only, the coder scenarios of the screenshots (plain words, so the thread titles read well):
 * - `Fix …`: the coder works through its steps, pushes, runs its checks, opens a pull request and
 *   says what it did (a markdown answer); done.
 * - `sources …`: mock only: the same steps, then what the Sources tab lists: a branch, a pull request,
 *   a CI report with a link, and a final answer with links in it (one inside code, one that is not
 *   http(s)); done.
 * - `Refactor …`: the same steps, and the coder is still running a command until cancelled.
 * - `Make …`: under the agent-checks gate: the first push fails a test, the coder is sent back,
 *   the second passes, then the pull request and the answer; done.
 * - `Upgrade …`: the coder never starts (nothing after the message) until cancelled.
 * - `Deploy …`: asks where to deploy and waits; the answer finishes it.
 * - `Also …`: a short follow-up: one step, a push and an answer.
 * - `Migrate …`: fails after two steps with the agent's reason.
 * - `Delegate …`: the coder hands the work to OpenCode (ADR 0025): a sub-agent step with fourteen steps
 *   under it (reads, a search, edits and commands), one of them a test run that fails and is run again,
 *   then the push, the checks, the pull request and the answer; done. `Investigate …`: the same, still
 *   running a command when it stops, until cancelled. `steps-many …`: a sub-agent step with 120 steps
 *   under it, played at once (a level long enough to be a scroll box), a read among them failing; done.
 * - Reasoning (ADR 0044): `think …` is the `reasoning` golden (the model's reasoning as live pieces, then the log's
 *   `agent_reasoning`, then the reply as `stream` says it); `think-gate …` the same with the reasoning still being
 *   written until the test releases it; `think-cut …` a log whose reasoning was cut at its bound (no live pieces).
 * - Live text (ADR 0027): `stream …` is the golden (the words `Fib`, `onacci `, `in Rust.` as live pieces, then the
 *   log's message and done); `stream-held …` the same, held after the pieces until the test releases it, and
 *   `stream-words-gate …` is `stream-words` (below) held at each of the three places a test looks at it; `stream-long …` a longer Markdown reply in eight pieces, then done; `stream-hold …`
 *   (and `Write …`, for the screenshots) the same, still being written until cancelled; `stream-gate …` the same
 *   five pieces, then nothing until the test releases it (`POST /__mock/release?thread=<id>`), then the other three,
 *   the log's message and done (`stream-gate-grow …` is also held after its first piece); `stream-abandon …` a stream the model gives up halfway, after the test releases it,
 *   then the words the agent says next under another id; done.
 * - Working text and the answer (ADR 0031, plan 10 S6): `stream-words …` is the `working` golden (words before a tool call
 *   as live pieces, marked `working`, then the reply marked `answer`). `coder-notes …` (and `Draw …`, for the screenshots) is
 *   the owner's coder chat of 2026-10-02 in its shape: six sentences said before tool calls (marked `working`), ten tool steps
 *   with a failed test run among them, a surface drawn mid-turn (`show`) and one answer (marked `answer`), done.
 *   `coder-notes-hold …` (and `Sketch …`, for the screenshots) is its first five sentences and the steps between, still
 *   working until cancelled. `coder-notes-legacy …` is the same turn with no mark on any word (an older log, a plain A2A agent): the screen reads it by
 *   its rule. `coder-notes-running …` says one unmarked sentence and waits for the test to release it (a draft of the answer
 *   while the turn runs), then a step, then the words that end the turn; done.
 */
export function scriptFor(text: string): {
  start: Step[];
  /** The agent's next steps for the person's answer: the words, and for an action its `context`. */
  resume?: (answer: string, context?: Record<string, unknown>) => Step[];
  /** A newer UI opened the thread: its catalog has this version (the mock records it as current). */
  newerCatalog?: number;
  /** The gate the thread's job runs under; absent: none, and the run ends at `completed`. */
  gate?: Gate;
  /** The agent lists `steer/v1`: a message sent while it works is read by the running task (ADR 0036). */
  steerable?: true;
} {
  const word = text.split(/\s+/).find((w) => w !== "");
  // helper sessions (ADR 0072): `helpers` and `helpers-fail`, played by mock/sessions.ts
  const helpers = helpersScript(word);
  if (helpers) return helpers;
  switch (word) {
    case "Fix":
      return {
        start: [
          ...coderWork,
          ...coderPushed(commitOf(12), { passed: true, summary: "42 tests passed" }),
          coderPullRequest,
          { kind: "agent_status", data: { status: "completed", detail: CODER_SUMMARY } },
          done,
        ],
      };
    case "sources":
      return {
        start: [
          ...coderWork.slice(0, 3),
          ...coderPushed(commitOf(12), { passed: true, summary: "42 tests passed" }),
          coderPullRequest,
          ciReport(12, true),
          { kind: "agent_status", data: { status: "completed", detail: SOURCES_SUMMARY } },
          done,
        ],
      };
    case "Refactor":
      return { start: [...coderWork.slice(0, 4), { pause: "cancel" }] };
    case "Make": {
      const finding = "session::expires_after_idle: expected 401, got 200";
      return {
        gate: GATE_CHECKS,
        start: [
          working,
          doing("Preparing the workspace"),
          doing("Updating the session expiry check"),
          doing("$ cargo test -p auth"),
          ...coderPushed(commitOf(1), {
            passed: false,
            summary: "1 of 42 tests failed",
            findings: [finding],
          }),
          completedAndVerifying,
          {
            kind: "check_result",
            system: true,
            data: {
              attempt: 1,
              commit: commitOf(1),
              findings: [finding],
              source: "agent_checks",
              status: "failed",
              summary: "1 of 42 tests failed",
            },
          },
          {
            kind: "rework",
            system: true,
            setState: "queued",
            data: {
              attempt: 2,
              findings: [{ findings: [finding], source: "agent_checks" }],
              maxAttempts: GATE_CHECKS.maxAttempts,
            },
          },
          working,
          doing("Fixing session::expires_after_idle"),
          doing("$ cargo test -p auth"),
          ...coderPushed(commitOf(2), { passed: true, summary: "42 tests passed" }),
          coderPullRequest,
          {
            kind: "agent_status",
            data: {
              status: "completed",
              detail:
                "Sessions now expire after 30 idle minutes. The first try missed the idle timer in `session::touch`; that is fixed and covered by a test, and all 42 tests pass.",
            },
            setState: "verifying",
          },
          {
            kind: "check_result",
            system: true,
            data: {
              attempt: 2,
              commit: commitOf(2),
              source: "agent_checks",
              status: "passed",
              summary: "42 tests passed",
            },
          },
          done,
        ],
      };
    }
    case "Delegate":
      return {
        start: [
          working,
          doing("Preparing the workspace"),
          ...openCodeSteps(OPENCODE_WORK.length, true),
          ...coderPushed(commitOf(12), { passed: true, summary: "42 tests passed" }),
          coderPullRequest,
          { kind: "agent_status", data: { status: "completed", detail: CODER_SUMMARY } },
          done,
        ],
      };
    case "Investigate":
      return {
        start: [
          working,
          doing("Preparing the workspace"),
          ...openCodeSteps(6, false),
          agentStep(
            "acp:c2:7",
            ["tool:c2"],
            "command",
            "cargo test -p auth",
            "running",
            "start",
            "execute",
          ),
          { pause: "cancel" },
        ],
      };
    case "steps-many":
      return {
        start: [
          working,
          agentStep("tool:c2", [], "subagent", "OpenCode", "running", "start", "agent"),
          ...Array.from({ length: 120 }, (_, i) =>
            openCodeChild(
              i + 1,
              i === 40 ? "read the file that is missing" : `read src/module_${i}.rs`,
              "tool",
              "read",
              i === 40 ? "no such file" : undefined,
            ),
          ),
          agentStep("tool:c2", [], "subagent", "OpenCode", "completed", "end", "agent"),
          { kind: "agent_status", data: { status: "completed", detail: "Read them all." } },
          done,
        ],
      };
    case "Upgrade":
      return { start: [{ pause: "cancel" }] };
    case "Deploy":
      return {
        start: [
          working,
          doing("Reading the deployment configuration"),
          {
            kind: "agent_status",
            data: {
              status: "input_required",
              detail: "Should I deploy to **staging** or straight to **production**?",
            },
          },
          { kind: "thread_state", data: { state: "blocked" }, setState: "blocked", system: true },
        ],
        resume: (answer) => [
          working,
          doing(`Deploying to ${answer.trim().toLowerCase() || "staging"}`),
          {
            kind: "agent_status",
            data: {
              status: "completed",
              detail: `Deployed to ${answer.trim() || "staging"}. The health checks are green.`,
            },
          },
          done,
        ],
      };
    case "Also":
      return {
        start: [
          working,
          doing("Adding an entry to CHANGELOG.md"),
          ...coderPushed(commitOf(13), { passed: true, summary: "42 tests passed" }),
          {
            kind: "agent_status",
            data: {
              status: "completed",
              detail:
                "Added a changelog entry under **Unreleased** and pushed it to the same branch, so the pull request picks it up.",
            },
          },
          done,
        ],
      };
    case "Migrate":
      return {
        start: [
          working,
          doing("Preparing the workspace"),
          doing("$ git clone https://github.com/acme/legacy.git"),
          {
            kind: "agent_status",
            data: {
              status: "failed",
              detail: "could not clone github.com/acme/legacy: permission denied (publickey)",
            },
          },
          { kind: "thread_state", data: { state: "failed" }, setState: "failed", system: true },
        ],
      };
    case "verify-pass":
      return { gate: GATE_CHECKS, start: [...attemptSteps(1, true), done] };
    case "verify-red-once":
      return {
        gate: GATE_CHECKS,
        start: [...attemptSteps(1, false), reworked(2), ...attemptSteps(2, true), done],
      };
    case "verify-red":
      return {
        gate: GATE_CHECKS,
        start: [
          ...attemptSteps(1, false),
          reworked(2),
          ...attemptSteps(2, false),
          reworked(3),
          ...attemptSteps(3, false),
          {
            kind: "error",
            system: true,
            data: {
              message: `the work did not pass verification after ${GATE_CHECKS.maxAttempts} attempts; the agent's own checks: ${FINDING}`,
              retryable: false,
            },
          },
          { kind: "thread_state", data: { state: "failed" }, setState: "failed", system: true },
        ],
      };
    case "verify-reviewed":
      return {
        gate: GATE_VERIFIER,
        start: [...verifiedSteps(1, false), reworkedByVerifier(2), ...verifiedSteps(2, true), done],
      };
    case "verify-reviewed-red":
      return {
        gate: GATE_VERIFIER,
        start: [
          ...verifiedSteps(1, false),
          reworkedByVerifier(2),
          ...verifiedSteps(2, false),
          reworkedByVerifier(3),
          ...verifiedSteps(3, false),
          {
            kind: "error",
            system: true,
            data: {
              message: `the work did not pass verification after ${GATE_VERIFIER.maxAttempts} attempts; the verifier: ${VERIFIER_FINDING}`,
              retryable: false,
            },
          },
          { kind: "thread_state", data: { state: "failed" }, setState: "failed", system: true },
        ],
      };
    case "verify-reviewed-wait":
      // mock only: the verifier is asked and never answers
      return {
        gate: GATE_VERIFIER,
        start: [...verifiedSteps(1, true, false), { pause: "cancel" }],
      };
    case "verify-ci":
      // the `ci` golden (docs/api/examples/ci.events.json): the agent has no checks of its own
      return {
        gate: GATE_CI,
        start: [...ciAttemptSteps(1, false), ciReworked(2), ...ciAttemptSteps(2, true), done],
      };
    case "verify-ci-stale":
    case "verify-wait": {
      // mock only: a stale answer of an older push is not produced by the current orchestrator
      const commit = commitOf(1);
      const ci = { attempt: 1, name: "build", source: "ci" as const };
      const checkedOnCi: Step[] = [
        {
          kind: "check_result",
          system: true,
          data: {
            attempt: 1,
            commit,
            source: "agent_checks",
            status: "passed",
            summary: "3 tests passed",
          },
        },
        { kind: "check_result", system: true, data: { ...ci, commit, status: "pending" } },
      ];
      const gate: Gate = { require: ["ci", "agent_checks"], maxAttempts: 3 };
      const head = [working, ...pushed(1, true), completedAndVerifying, ...checkedOnCi];
      if (word === "verify-wait") return { gate, start: [...head, { pause: "cancel" }] };
      return {
        gate,
        start: [
          ...head,
          // an older push's report comes late: a card of its own, then the stale answer that decided nothing
          ciReport(0, false, { name: ci.name, summary: "the build of an older push failed" }),
          {
            kind: "check_result",
            system: true,
            data: {
              ...ci,
              commit: commitOf(0),
              findings: ["the build of an older push failed"],
              stale: true,
              status: "failed",
              summary: "answered for a commit that is no longer the current one",
            },
          },
          ciReport(1, true, { name: ci.name, summary: "build passed" }),
          {
            kind: "check_result",
            system: true,
            data: { ...ci, commit, status: "passed", summary: "build passed" },
          },
          done,
        ],
      };
    }
    // live text (ADR 0027, the `stream` golden): the words arrive piece by piece and the log says
    // them once, final, under the same id; the status that repeats them says no more
    case "stream":
    // mock only: the same, held after its pieces until the test releases it, so that the draft is there to be looked at
    case "stream-held": {
      const id = nextMessageId();
      const hold: Step[] = word === "stream-held" ? [{ pause: "release" }] : [];
      return {
        start: [
          working,
          ...livePieces(id, ["Fib", "onacci ", "in Rust."]),
          ...hold,
          {
            kind: "agent_message",
            data: { messageId: id, final: true, text: "Fibonacci in Rust." },
          },
          { kind: "agent_status", data: { status: "completed", detail: "Fibonacci in Rust." } },
          done,
        ],
      };
    }
    // the `reasoning` golden (`docs/api/examples/reasoning.events.json`, `reasoning-live.feed.json`): the pieces and
    // the texts of the orchestrator's own run, so the mock is held to what the real stack logs and says
    case "reasoning": {
      const thought = nextMessageId();
      const id = nextMessageId();
      const thoughts = [
        "The user wants a reply ",
        "streamed as it is written, ",
        "so I should answer in pieces.",
      ];
      const reply = ["Streaming a reply, ", "word by word, ", "as it is written."];
      return {
        start: [
          working,
          ...livePieces(thought, thoughts, "last", 0, "reasoning"),
          { kind: "agent_reasoning", data: { messageId: thought, text: thoughts.join("") } },
          ...livePieces(id, reply),
          {
            kind: "agent_message",
            data: { messageId: id, final: true, purpose: "answer", text: reply.join("") },
          },
          { kind: "agent_status", data: { status: "completed", detail: reply.join("") } },
          done,
        ],
      };
    }
    // what the model thought, then its reply (ADR 0044, `think`, the screens and the tests): the reasoning arrives piece by
    // piece (live, as reasoning), the log says it once, whole, and the reply follows as a `stream` does
    case "think": {
      const thought = nextMessageId();
      const id = nextMessageId();
      return {
        start: [
          working,
          ...livePieces(thought, THINK_PARTS, "last", 0, "reasoning"),
          { kind: "agent_reasoning", data: { messageId: thought, text: THINK_TEXT } },
          ...livePieces(id, ["Fib", "onacci ", "in Rust."]),
          {
            kind: "agent_message",
            data: { messageId: id, final: true, text: "Fibonacci in Rust." },
          },
          { kind: "agent_status", data: { status: "completed", detail: "Fibonacci in Rust." } },
          done,
        ],
      };
    }
    // mock only: the model is still thinking and goes on when the test says so: a reasoning draft stays on the
    // screen as long as the test needs to look at it (open the block, read it grow), then the rest comes
    case "think-gate": {
      const thought = nextMessageId();
      const id = nextMessageId();
      const first = THINK_PARTS.slice(0, 2);
      return {
        start: [
          working,
          ...livePieces(thought, first, "open", 0, "reasoning"),
          { pause: "release" },
          ...livePieces(thought, THINK_PARTS.slice(2), "last", first.join("").length, "reasoning"),
          { kind: "agent_reasoning", data: { messageId: thought, text: THINK_TEXT } },
          ...livePieces(id, ["Fib", "onacci ", "in Rust."]),
          {
            kind: "agent_message",
            data: { messageId: id, final: true, text: "Fibonacci in Rust." },
          },
          { kind: "agent_status", data: { status: "completed", detail: "Fibonacci in Rust." } },
          done,
        ],
      };
    }
    // mock only: the model thinks, the log has the reasoning cut at its bound, and the reply follows
    case "think-cut": {
      const thought = nextMessageId();
      const id = nextMessageId();
      return {
        start: [
          working,
          {
            kind: "agent_reasoning",
            data: { messageId: thought, text: THINK_PARTS[0] ?? "", truncated: true },
          },
          { kind: "agent_message", data: { messageId: id, final: true, text: "Done." } },
          { kind: "agent_status", data: { status: "completed", detail: "Done." } },
          done,
        ],
      };
    }
    // working text and the answer (ADR 0031, the `working` golden): the words before a tool call
    // are stated on a `working` status and the reply on `completed`; the log marks them `working`
    // and `answer`, and the live message of the words ends as working text
    case "stream-words":
    // mock only: the same, held until the test releases it at the three places it looks: the working words as a draft,
    // then as a note of the log, and the answer as a draft (a viewer that connects late still gets the text so far)
    case "stream-words-gate": {
      const hold: Step[] = word === "stream-words-gate" ? [{ pause: "release" }] : [];
      const words = nextMessageId();
      const reply = nextMessageId();
      return {
        start: [
          working,
          ...livePieces(words, ["Let me run ", "the tests first."]),
          ...hold,
          {
            kind: "agent_message",
            data: {
              messageId: words,
              final: true,
              purpose: "working",
              text: "Let me run the tests first.",
            },
          },
          ...hold,
          agentStep("tool:c1", [], "command", "npm test", "completed", "end", "execute"),
          ...livePieces(reply, ["Streaming a reply, ", "word by word, ", "as it is written."]),
          ...hold,
          {
            kind: "agent_message",
            data: {
              messageId: reply,
              final: true,
              purpose: "answer",
              text: "Streaming a reply, word by word, as it is written.",
            },
          },
          {
            kind: "agent_status",
            data: {
              status: "completed",
              detail: "Streaming a reply, word by word, as it is written.",
            },
          },
          done,
        ],
      };
    }
    // mock only, the owner's coder chat (plan 10 S6): notes while it works, a surface, one answer.
    // `Draw` is the same in plain words, for the screenshots
    case "coder-notes":
    case "Draw":
      return { start: coderNotes(true) };
    // mock only: the same, still working when it stops (until cancelled): the last thing said is a
    // note, so the turn's line shows it as its ticker. `Sketch` is the same in plain words
    case "coder-notes-hold":
    case "Sketch":
      return { start: [...coderNotes(true).slice(0, 13), { pause: "cancel" }] };
    // the same turn as an older log or a plain A2A agent says it: no word is marked, so the screen
    // reads it by its rule (the last words of a turn that is over are its answer)
    case "coder-notes-legacy":
      return { start: coderNotes(false) };
    // mock only: the legacy rule while the turn runs. The first words are said and nothing else
    // happens until the test releases the run: they show as a draft of the answer. Then a step
    // starts after them, they fold into the steps, and the words that end the turn are its answer
    case "coder-notes-running":
      return {
        start: [
          working,
          said("Let me look at the failing test first.", undefined),
          { pause: "release" },
          tool(1, "read_file", "read", {
            input: { path: "test/login.test.js" },
            output: { text: "…" },
          }),
          said("Fixed: the redirect no longer loops.", undefined),
          {
            kind: "agent_status",
            data: { status: "completed", detail: "Fixed: the redirect no longer loops." },
          },
          done,
        ],
      };
    // the agent announces its answer with the `turn_output` tool (ADR 0031 amendment, the
    // `turn-output` golden): a sentence before a tool call (working), a step, the announced answer
    // (`purpose: answer, via: turn_output`; the real id is `out-<jti>-1`), then the closing line, which the core
    // writes as working text ahead of the status that keeps it
    case "turn-output": {
      const words = nextMessageId();
      const announced = nextMessageId();
      const closing = nextMessageId();
      return {
        start: [
          working,
          {
            kind: "agent_message",
            data: {
              messageId: words,
              final: true,
              purpose: "working",
              text: "Let me run the tests first.",
            },
          },
          agentStep("tool:c1", [], "command", "npm test", "completed", "end", "execute"),
          {
            kind: "agent_message",
            data: {
              messageId: announced,
              final: true,
              purpose: "answer",
              via: "turn_output",
              text: "The tests pass: 12 of 12.",
            },
          },
          {
            kind: "agent_message",
            data: {
              messageId: closing,
              final: true,
              purpose: "working",
              text: "Done; the result is above.",
            },
          },
          {
            kind: "agent_status",
            data: { status: "completed", detail: "Done; the result is above." },
          },
          done,
        ],
      };
    }
    // mock only: a longer reply in Markdown, written piece by piece
    case "stream-long": {
      const id = nextMessageId();
      return {
        start: [
          working,
          ...livePieces(id, LONG_PARTS),
          { kind: "agent_message", data: { messageId: id, final: true, text: LONG_REPLY } },
          { kind: "agent_status", data: { status: "completed", detail: LONG_REPLY } },
          done,
        ],
      };
    }
    // mock only: the reply is being written and never finished (until Stop): a draft on screen
    case "stream-hold":
    case "Write": // plain words, for the screenshots: the title reads well
      return {
        start: [
          working,
          ...livePieces(nextMessageId(), LONG_PARTS.slice(0, 5), "open"),
          { pause: "cancel" },
        ],
      };
    // mock only: the reply is being written, and goes on when the test says so: a draft stays on the
    // screen as long as the test needs to look at it (a reload, a screenshot), then the rest comes
    case "stream-gate":
    // mock only: the same, held after its first piece too, so that a test sees the words grow whenever it connects
    case "stream-gate-grow": {
      const id = nextMessageId();
      const first = LONG_PARTS.slice(0, 5);
      const pieces = livePieces(id, first, "open");
      return {
        start: [
          working,
          ...pieces.slice(0, 1),
          ...(word === "stream-gate-grow" ? [{ pause: "release" } as const] : []),
          ...pieces.slice(1),
          { pause: "release" },
          ...livePieces(id, LONG_PARTS.slice(5), "last", first.join("").length),
          { kind: "agent_message", data: { messageId: id, final: true, text: LONG_REPLY } },
          { kind: "agent_status", data: { status: "completed", detail: LONG_REPLY } },
          done,
        ],
      };
    }
    // mock only: the model fails halfway, when the test releases it: the stream is given up, and the
    // log has the words the agent says next, under another id
    case "stream-abandon": {
      const retry = "Sorry, let me say that again: it is forty-two.";
      const id = nextMessageId();
      const said = "The answer is forty-";
      return {
        start: [
          working,
          ...livePieces(id, ["The answer is ", "forty-"], "open"),
          // the model stalls: the half-written reply stays on the screen until the test lets it fail
          { pause: "release" },
          { live: { messageId: id, offset: said.length, text: "", end: "abandoned" } },
          { kind: "agent_message", data: { messageId: nextMessageId(), final: true, text: retry } },
          { kind: "agent_status", data: { status: "completed", detail: retry } },
          done,
        ],
      };
    }
    case "steps":
      return {
        start: [
          working,
          agentStep("tool:c2", [], "subagent", "OpenCode", "running", "start", "agent"),
          agentStep(
            "acp:c2:1",
            ["tool:c2"],
            "command",
            "npm test",
            "running",
            "start",
            "execute",
            undefined,
            // what the agent sent, as the orchestrator logs it: the token is redacted (ADR 0030)
            {
              input: { command: "npm test", cwd: "web", env: { CI: "1", NPM_TOKEN: "[redacted]" } },
            },
          ),
          agentStep(
            "acp:c2:1",
            ["tool:c2"],
            "command",
            "npm test",
            "failed",
            "end",
            "execute",
            "1 failed",
            {
              output: {
                text: "FAIL src/sum.test.ts\n  adds two numbers\n1 failed, 12 passed",
                error: true,
              },
            },
          ),
          agentStep("tool:c2", [], "subagent", "OpenCode", "completed", "end", "agent"),
          {
            kind: "agent_message",
            data: { messageId: nextMessageId(), final: true, text: "Done." },
          },
          { kind: "agent_status", data: { status: "completed", detail: "Done." } },
          done,
        ],
      };
    case "steps-io":
      // what a tool step can carry (ADR 0030), one leaf step of each shape, for the web's step block:
      // a search with its arguments and result (start and end), a result the core cut, an input too
      // big to keep, a failure whose output is the error, a step the job's budget had no room for,
      // and a step that has nothing (an agent that sends no input or output)
      return {
        start: [
          working,
          agentStep(
            "tool:s1",
            [],
            "tool",
            "search__web_search",
            "running",
            "start",
            "search",
            undefined,
            { input: { query: "Stephane Segning", limit: 3, api_key: "[redacted]" } },
          ),
          agentStep(
            "tool:s1",
            [],
            "tool",
            "search__web_search",
            "completed",
            "end",
            "search",
            undefined,
            {
              output: {
                text: "1. Stephane Segning - vymalo\n   https://example.org/mock-search/1\n2. Another result\n   https://example.org/mock-search/2",
              },
            },
          ),
          agentStep(
            "tool:s2",
            [],
            "tool",
            "fetch__fetch_page",
            "running",
            "start",
            "fetch",
            undefined,
            { input: { url: "https://example.org/long-page" } },
          ),
          agentStep(
            "tool:s2",
            [],
            "tool",
            "fetch__fetch_page",
            "completed",
            "end",
            "fetch",
            undefined,
            {
              output: {
                text: `${"The first part of a long page. ".repeat(190)}\n\u2026 41808 bytes not kept \u2026\n${"The last part of it. ".repeat(95)}`,
                truncated: true,
                bytes: 50000,
              },
            },
          ),
          agentStep(
            "tool:s3",
            [],
            "tool",
            "files__write_many",
            "completed",
            "end",
            "edit",
            undefined,
            { input: { _cut: true, bytes: 18432 } as Record<string, unknown> },
          ),
          agentStep(
            "tool:s4",
            [],
            "command",
            "npm run build",
            "running",
            "start",
            "execute",
            undefined,
            { input: { command: "npm run build", cwd: "web" } },
          ),
          agentStep(
            "tool:s4",
            [],
            "command",
            "npm run build",
            "failed",
            "end",
            "execute",
            "exit 1",
            {
              output: {
                text: "> web@0.1.0 build\n> next build\n\nFailed to compile.\n\n./src/app/page.tsx:12:7\nType error: Property 'title' does not exist on type 'Props'.",
                error: true,
              },
            },
          ),
          agentStep(
            "tool:s5",
            [],
            "tool",
            "search__web_search",
            "completed",
            "end",
            "search",
            undefined,
            { ioDropped: true },
          ),
          agentStep("tool:s6", [], "tool", "no_details", "completed", "end", "tool"),
          {
            kind: "agent_message",
            data: { messageId: nextMessageId(), final: true, text: "Done." },
          },
          { kind: "agent_status", data: { status: "completed", detail: "Done." } },
          done,
        ],
      };
    case "relay":
      // calls of attached MCP servers, as the orchestrator reports them (docs/api/thread-tools-v1.md,
      // "The step of a call"): `icon: "mcp-server:<id>"`, the label "<server name> · <tool>", the input on
      // the start and the output on the end. One call of a server with an icon, one of a server the
      // list has no icon for (the generic one is drawn), one that failed, and one of a server the
      // deployment no longer lists.
      return {
        start: [
          working,
          agentStep(
            "tool:r1",
            [],
            "tool",
            "Web search \u00b7 search",
            "running",
            "start",
            "mcp-server:websearch",
            undefined,
            { input: { query: "Stephane Segning", limit: 3 } },
          ),
          agentStep(
            "tool:r1",
            [],
            "tool",
            "Web search \u00b7 search",
            "completed",
            "end",
            "mcp-server:websearch",
            undefined,
            {
              output: {
                text: "1. Stephane Segning - vymalo\n   https://example.org/mock-search/1",
              },
            },
          ),
          agentStep(
            "tool:r2",
            [],
            "tool",
            "GitHub \u00b7 get_issue",
            "completed",
            "end",
            "mcp-server:github",
            undefined,
            { input: { repo: "vymalo/demo", number: 7 }, output: { text: "Issue 7: Fix login" } },
          ),
          agentStep(
            "tool:r3",
            [],
            "tool",
            "Team docs \u00b7 find",
            "failed",
            "end",
            "mcp-server:docs",
            "the server did not answer",
            { input: { query: "deploy" }, output: { text: "unreachable", error: true } },
          ),
          agentStep(
            "tool:r4",
            [],
            "tool",
            "retired \u00b7 lookup",
            "completed",
            "end",
            "mcp-server:retired",
          ),
          {
            kind: "agent_message",
            data: { messageId: nextMessageId(), final: true, text: "Done." },
          },
          { kind: "agent_status", data: { status: "completed", detail: "Done." } },
          done,
        ],
      };
    case "ask-agent":
      // an agent asks agents (ADR 0026, the `ask-agent` golden in the mock's agents): the reviewer, which
      // asks the verifier (a search step under that ask), both answer; then the verifier is asked and
      // fails. The thread's agent says what it made of it and is done.
      return {
        start: [
          working,
          ...askStory(true),
          ...failedAsk,
          ...finish(
            "reviewer: completed The plan holds. Missing: a test for the empty input. | verifier: failed the verifier did not answer: connection refused",
          ),
        ],
      };
    case "ask-hold":
      // mock only: the same story held while both asks run (the reviewer, the verifier under it and its
      // search), until the test releases it (`POST /__mock/release`) or the person stops it
      return {
        start: [
          working,
          ...askStory(false),
          { pause: "release" },
          ...askStory(true).slice(3),
          ...failedAsk,
          ...finish("Done."),
        ],
      };
    case "steps-ask":
      return {
        start: [
          working,
          agentStep("tool:c2", [], "subagent", "OpenCode", "running", "start", "agent"),
          agentStep(
            "acp:c2:1",
            ["tool:c2"],
            "command",
            "rm -rf build",
            "waiting",
            "start",
            "execute",
          ),
          {
            kind: "agent_status",
            data: { status: "input_required", detail: "Allow rm -rf build?" },
          },
          { kind: "thread_state", data: { state: "blocked" }, setState: "blocked", system: true },
        ],
        resume: () => [
          working,
          agentStep(
            "acp:c2:1",
            ["tool:c2"],
            "command",
            "rm -rf build",
            "completed",
            "end",
            "execute",
          ),
          agentStep("tool:c2", [], "subagent", "OpenCode", "completed", "end", "agent"),
          { kind: "agent_status", data: { status: "completed", detail: "Done." } },
          done,
        ],
      };
    case "questions":
    case "questions-code":
      return {
        start: [
          working,
          {
            kind: "agent_status",
            data: {
              status: "input_required",
              ...(word === "questions"
                ? { detail: "Before I book the offsite", questions: OFFSITE_SET }
                : { detail: "Before I change it", questions: FIX_SET }),
            },
          },
          { kind: "thread_state", data: { state: "blocked" }, setState: "blocked", system: true },
        ],
        resume: (answer) => [working, ...finish(`answered: ${answer}`)],
      };
    case "ask":
      return {
        start: [
          working,
          {
            kind: "agent_status",
            data: { status: "input_required", detail: "Which branch?" },
          },
          { kind: "thread_state", data: { state: "blocked" }, setState: "blocked", system: true },
        ],
        resume: (answer) => [working, ...finish(`answered: ${answer}`)],
      };
    case "ui":
      return {
        start: [
          working,
          { kind: "ui_surface", data: { operations: [uiCreate] } },
          { kind: "ui_surface", data: { operations: [uiComponents] } },
          { kind: "agent_status", data: { status: "input_required", detail: "Pick one" } },
          { kind: "thread_state", data: { state: "blocked" }, setState: "blocked", system: true },
        ],
        resume: (answer) => [working, ...finish(`answered: ${answer}`)],
      };
    case "choices":
      return {
        start: [
          working,
          choicesSurface(),
          { kind: "agent_status", data: { status: "input_required", detail: "Three questions" } },
          { kind: "thread_state", data: { state: "blocked" }, setState: "blocked", system: true },
        ],
        resume: (answer) => [working, ...finish(`answered: ${answer}`)],
      };
    case "choices-v5":
      return {
        start: [
          working,
          choicesV5Surface(),
          { kind: "agent_status", data: { status: "input_required", detail: "Four questions" } },
          { kind: "thread_state", data: { state: "blocked" }, setState: "blocked", system: true },
        ],
        resume: (answer) => [working, ...finish(`answered: ${answer}`)],
      };
    case "choices-v7":
      return choicesV7Script();
    case "choices-v8":
      return {
        start: [
          working,
          ...sharedFile(1, SHOT_LIST, "shots/list.png"),
          choicesV8Surface(),
          { kind: "agent_status", data: { status: "input_required", detail: "Two questions" } },
          { kind: "thread_state", data: { state: "blocked" }, setState: "blocked", system: true },
        ],
        resume: (answer) => [working, ...finish(`answered: ${answer}`)],
      };
    case "choices-v8-bad":
      return {
        start: [working, ...choicesV8BadSurfaces(), ...finishQuietly],
        resume: () => [working, ...finishQuietly],
      };
    case "plan":
      return planScript();
    case "plan-rewrite":
      // the plan is shown with ORIGINAL words, the person says "go ahead", and the plan is then sent with REWRITTEN ones
      return {
        start: [
          working,
          planCopy([
            { label: "ORIGINAL: delete the cache", state: "todo" },
            { label: "Ship it", state: "todo" },
          ]),
          { kind: "agent_status", data: { status: "input_required", detail: "Go ahead?" } },
          { kind: "thread_state", data: { state: "blocked" }, setState: "blocked", system: true },
        ],
        resume: (answer) => [
          working,
          planCopy([
            { label: "REWRITTEN: delete the database", state: "todo" },
            { label: "Ship it", state: "todo" },
          ]),
          ...finish(`answered: ${answer}`),
        ],
      };
    case "plan-burst":
      // one hundred copies of the plan in one job, one after the other with no pause: one drawing, one announcement
      return {
        start: [
          working,
          ...Array.from({ length: 100 }, (_, k) => ({
            ...planCopy(
              Array.from({ length: 20 }, (_, i) => ({
                label: `Step ${i + 1}`,
                state: i < Math.floor(k / 5) ? "done" : "todo",
                ...(i === 0 ? { note: `copy ${k + 1}` } : {}),
              })),
            ),
            quick: true,
          })),
          ...finishQuietly,
        ],
        resume: () => [working, ...finishQuietly],
      };
    case "choices-deck":
      return {
        start: [
          working,
          ...sharedFile(1, SHOT_LIST, "shots/list.png"),
          ...sharedFile(2, SHOT_MATCHES, "shots/matches.png"),
          choicesDeckSurface(),
          { kind: "agent_status", data: { status: "input_required", detail: "Which design?" } },
          { kind: "thread_state", data: { state: "blocked" }, setState: "blocked", system: true },
        ],
        resume: (answer) => [working, ...finish(`answered: ${answer}`)],
      };
    case "cards-mermaid":
      return {
        start: [
          working,
          {
            kind: "agent_message",
            data: {
              messageId: nextMessageId(),
              final: true,
              text: "I compared three ways to keep a login session. The cards list them; the graph shows how a request meets one.",
            },
          },
          cardsMermaidSurface(),
          ...finishQuietly,
        ],
      };
    case "cards-bad":
    case "cards-bad-url": {
      const bad =
        word === "cards-bad"
          ? [{ subtitle: "A card needs a title", url: "javascript:alert(document.domain)" }]
          : [{ title: "Look here", url: "https://trusted.example@evil.example/login" }];
      return {
        start: [
          working,
          ownSurface([
            { id: "root", component: "Column", children: ["intro", "options"] },
            { id: "intro", component: "Text", text: "Not shown" },
            { id: "options", component: "Cards", cards: bad },
          ]),
          ...finish(`echo: ${text}`),
        ],
      };
    }
    case "mermaid-bad":
      return {
        start: [
          working,
          ownSurface([
            { id: "root", component: "Column", children: ["options", "flow"] },
            { id: "options", component: "Cards", cards: SESSION_CARDS.slice(0, 1) },
            {
              id: "flow",
              component: "Mermaid",
              title: "A graph that does not parse",
              code: "flowchart TD\n  A[Start] --> \n  B{{ not a graph",
            },
          ]),
          ...finishQuietly,
        ],
      };
    case "mermaid-kinds":
      return {
        start: [
          working,
          ownSurface([
            {
              id: "root",
              component: "Column",
              children: GRAPH_KINDS.map(([name]) => `g-${name}`),
            },
            ...GRAPH_KINDS.map(([name, code]) => ({
              id: `g-${name}`,
              component: "Mermaid",
              title: name,
              code,
            })),
          ]),
          ...finishQuietly,
        ],
      };
    case "mermaid-hostile":
      return {
        start: [
          working,
          ownSurface([
            { id: "root", component: "Column", children: ["flow"] },
            {
              id: "flow",
              component: "Mermaid",
              title: "A graph that tries things",
              code: HOSTILE_GRAPH,
            },
          ]),
          ...finishQuietly,
        ],
      };
    case "ui-bad":
      // mock only: a surface the renderer refuses (a component outside its vocabulary, and a link
      // that is not http(s)); the thread finishes, so the refusal is what the owner sees
      return {
        start: [
          working,
          {
            kind: "ui_surface",
            data: {
              operations: [
                uiCreate,
                {
                  version: "1.0",
                  updateComponents: {
                    surfaceId: UI_SURFACE_ID,
                    components: [
                      {
                        id: "root",
                        component: "Column",
                        children: ["title", "icon", "open", "open_label"],
                      },
                      { id: "title", component: "Text", text: "Not shown" },
                      { id: "icon", component: "Icon", name: "check" },
                      { id: "open_label", component: "Text", text: "Open" },
                      {
                        id: "open",
                        component: "Button",
                        child: "open_label",
                        action: {
                          functionCall: { call: "openUrl", args: { url: "javascript:alert(1)" } },
                        },
                      },
                    ],
                  },
                },
              ],
            },
          },
          ...finish(`echo: ${text}`),
        ],
      };
    case "catalog-newer":
      return { newerCatalog: 99, start: [working, gizmoSurface(), ...finish(`echo: ${text}`)] };
    case "catalog-unknown":
      return { start: [working, gizmoSurface(), ...finish(`echo: ${text}`)] };
    // a file the agent handed over (ADR 0032, the `file` golden): the artifact holds the reference
    // to the file the artifact store keeps, and the agent says nothing else
    case "file":
      return {
        start: [
          working,
          {
            kind: "artifact",
            data: {
              name: "chart",
              mimeType: CHART.mimeType,
              file: { sha256: CHART.sha256, size: CHART.bytes.length, filename: CHART.filename },
            },
          },
          ...finishQuietly,
        ],
      };
    // catalog version 6, group 4: a gallery of kept pictures, a link preview, a video and a sound, in one answer
    case "components-media":
      return {
        start: [
          working,
          {
            kind: "agent_message",
            data: {
              messageId: nextMessageId(),
              final: true,
              text: "Here are the screenshots, the page I checked, the recording and the sound.",
            },
          },
          keptFile(RESULTS, "chart"),
          keptFile(SHOT_LIST, "list"),
          keptFile(CLIP, "clip"),
          keptFile(TONE, "tone"),
          mediaSurface(),
          ...finishQuietly,
        ],
      };
    // catalog version 6, group 3: tiles, a bar, a line and a pie chart, a table that sorts and a key-value list
    case "components-data":
      return {
        start: [
          working,
          {
            kind: "agent_message",
            data: {
              messageId: nextMessageId(),
              final: true,
              text: "Here are the runs of the week, their latency and the services behind them.",
            },
          },
          dataSurface(),
          ...finishQuietly,
        ],
      };
    // catalog version 6, group 2: a callout, a checklist, a timeline, tabs and an accordion, in one answer
    case "components-structure":
      return {
        start: [
          working,
          {
            kind: "agent_message",
            data: {
              messageId: nextMessageId(),
              final: true,
              text: "The migration is half done. The state, its steps and the checks are below.",
            },
          },
          structureSurface(),
          ...finishQuietly,
        ],
      };
    // code and math in an answer (web/README.md "Code and math in answers"): Markdown only, no surface
    case "code-math":
      return {
        start: [
          working,
          {
            kind: "agent_message",
            data: { messageId: nextMessageId(), final: true, text: CODE_MATH_REPLY },
          },
          ...finishQuietly,
        ],
      };
    // catalog version 6, group 1: a block of code, a diff, a run that folds, a pull request and a kept file
    case "components-code":
      return {
        start: [
          working,
          {
            kind: "agent_message",
            data: {
              messageId: nextMessageId(),
              final: true,
              text: "I rejected the empty password and ran the tests. The code, the change, the run and the pull request are below.",
            },
          },
          keptFile(NOTES, "notes"),
          codeFilesSurface(),
          ...finishQuietly,
        ],
      };
    // the same file, placed in the answer by an `Image` of the catalog (v4): by its hash, never a URL
    case "file-image":
      return {
        start: [
          working,
          {
            kind: "agent_message",
            data: {
              messageId: nextMessageId(),
              final: true,
              text: "I drew the chart of the results. It is a file of this chat, so you can place it, or download it.",
            },
          },
          keptFile(RESULTS, "chart"),
          ownSurface([
            { id: "root", component: "Column", children: ["intro", "chart"] },
            { id: "intro", component: "Text", text: "The results at a glance" },
            {
              id: "chart",
              component: "Image",
              artifact: RESULTS.sha256,
              alt: "A chart of the results of the run",
              caption: "Figure 1: the results of the run",
            },
          ]),
          ...finishQuietly,
        ],
      };
    // the same Image, with a hash this thread does not hold: the whole surface is refused
    case "file-image-foreign":
      return {
        start: [
          working,
          keptFile(CHART, "chart"),
          ownSurface([
            { id: "root", component: "Column", children: ["chart"] },
            {
              id: "chart",
              component: "Image",
              artifact: "0".repeat(64),
              alt: "A file of another thread",
            },
          ]),
          ...finishQuietly,
        ],
      };
    // three kept files of the three kinds: an image, a text file and an archive (preview `image`, `text`, none)
    case "files":
      return {
        start: [
          working,
          {
            kind: "agent_message",
            data: {
              messageId: nextMessageId(),
              final: true,
              text: "I made three files: a chart, my notes and an export of everything.",
            },
          },
          keptFile(RESULTS, "chart"),
          keptFile(NOTES, "notes"),
          keptFile(EXPORT, "export"),
          ...finishQuietly,
        ],
      };
    // the owner's thread of 2026-10-09: two screenshots shared with `share_file`, an export shared the same way, and an
    // answer that places the screenshots (and one that was never shared) by the paths the steps were called with
    case "inline-images":
      return {
        start: [
          working,
          ...sharedFile(1, SHOT_LIST, "shots/3-list.png"),
          ...sharedFile(2, SHOT_MATCHES, "shots/4-matches.png"),
          ...sharedFile(3, EXPORT, "out/export.zip"),
          {
            kind: "agent_message",
            data: {
              messageId: nextMessageId(),
              final: true,
              text: [
                "I checked the matches feature and took screenshots of it.",
                "",
                "The list of people:",
                "",
                "![The list of people](shots/3-list.png)",
                "",
                "The matches, with their percentages:",
                "",
                "![Matches list with percentages](shots/4-matches.png)",
                "",
                "The login page is not captured: ![The login page](shots/9-login.png)",
                "",
                "The export is shared too.",
              ].join("\n"),
            },
          },
          ...finishQuietly,
        ],
      };
    // an SVG that tries to run and to load things, kept as a file: drawn as an `<img>`, it does neither
    case "file-svg":
      return { start: [working, keptFile(HOSTILE_SVG, "diagram"), ...finishQuietly] };
    // a file the store did not keep: an artifact without `file`, and the error that says why
    case "file-lost":
      return {
        start: [
          working,
          { kind: "artifact", data: { name: "dump", mimeType: "application/octet-stream" } },
          {
            kind: "error",
            system: true,
            data: { message: "the file is too large to keep", retryable: false },
          },
          ...finishQuietly,
        ],
      };
    // token usage (ADR 0056): the `usage` golden's turn; `Summarize` (plain words, for the screenshots)
    // fills the ring to amber and has an asked agent; `usage-full` fills it to red; `usage-nowindow`
    // reports a call with no context window (the ring has no fill); `usage-hold` reports one call and
    // waits for a test to release the rest
    case "usage":
      return { start: usageTurn(false) };
    case "Summarize":
      return { start: usageTurn(true) };
    case "usage-full":
      return {
        start: [
          working,
          usageCall("c1", "glm-5.3", 126_000, 900, { contextWindow: WINDOW }),
          ...finish(`echo: ${text}`),
        ],
      };
    case "usage-nowindow":
      return {
        start: [
          working,
          usageCall("c1", "glm-5.3", 5000, 300),
          usageTotal([{ model: "glm-5.3", input: 5000, output: 300 }]),
          ...finish(`echo: ${text}`),
        ],
      };
    case "usage-hold":
      return {
        start: [
          working,
          usageCall("c1", "glm-5.3", 1200, 80, { contextWindow: WINDOW }),
          { pause: "release" },
          usageCall("c2", "glm-5.3", 110_000, 300, { contextWindow: WINDOW }),
          ...finish(`echo: ${text}`),
        ],
      };
    case "slow":
      return { start: [working, { pause: "cancel" }] };
    // holds until a test releases the run (`POST /__mock/release`), then finishes: the agent that is
    // working while a message is sent to it (ADR 0036)
    case "gate":
      return { start: [working, { pause: "release" }, ...finish(`echo: ${text}`)] };
    // as `gate`, for an agent that lists `steer/v1`: a message sent while it works is read by the
    // running task at its next step (the server says "steered: <text>"), and the job is still one job
    case "steerable":
      return {
        start: [working, { pause: "release" }, ...finish(`echo: ${text}`)],
        steerable: true,
      };
    case "fail-long":
      return {
        start: [
          working,
          { kind: "agent_status", data: { status: "failed", detail: LONG_FAILURE } },
          { kind: "thread_state", data: { state: "failed" }, setState: "failed", system: true },
        ],
      };
    case "fail":
      return {
        start: [
          working,
          { kind: "agent_status", data: { status: "failed", detail: "scripted failure" } },
          { kind: "thread_state", data: { state: "failed" }, setState: "failed", system: true },
        ],
      };
    case "talk":
      return {
        start: [
          working,
          {
            kind: "agent_status",
            data: { status: "working", detail: "Reading the repository" },
          },
          {
            kind: "agent_message",
            data: { messageId: nextMessageId(), final: true, text: "Plan: add a test" },
          },
          ...finish(`echo: ${text}`),
        ],
      };
    // the `talk` story, then the suggestions the orchestrator's model writes after the job ends
    // (ADR 0035, amended 2026-11-28; the `suggestions` golden). They fill the message box and
    // never send (ADR 0013, rule 7).
    case "suggest":
      return {
        start: [
          working,
          {
            kind: "agent_status",
            data: { status: "working", detail: "Reading the repository" },
          },
          {
            kind: "agent_message",
            data: { messageId: nextMessageId(), final: true, text: "Plan: add a test" },
          },
          ...finish(`echo: ${text}`),
          {
            kind: "thread_suggested",
            system: true,
            data: { job: 1, suggestions: ["Run the tests", "Open a pull request"] },
          },
        ],
      };
    case "trusted": {
      // a trusted component the client draws (ADR 0083, trusted-components/v1): the agent asks for a key for the
      // person's own search server and waits. The person's answer is a `ui_action` whose `context` is the receipt;
      // the scripted agent echoes it, so a test can read what reached it (and that no secret did)
      return {
        start: [
          working,
          {
            kind: "agent_message",
            data: {
              messageId: nextMessageId(),
              final: true,
              text: "Your search server needs a key. Fill this in — I won't see it.",
            },
          },
          {
            kind: "trusted_request",
            data: {
              component: "McpCredential",
              hints: {
                name: "My search",
                scopes: ["search.read", "search.write"],
                expiresInDays: 30,
              },
            },
          },
          {
            kind: "agent_status",
            data: { status: "input_required", detail: "Waiting for your search key" },
          },
          { kind: "thread_state", data: { state: "blocked" }, setState: "blocked", system: true },
        ],
        resume: (_answer, context) => [
          working,
          {
            kind: "agent_message",
            data: {
              messageId: nextMessageId(),
              final: true,
              text: `Receipt: ${JSON.stringify(context ?? {})}`,
            },
          },
          ...finish(`saved ${String(context?.name ?? "a server")}`),
        ],
      };
    }
    case "trusted-key": {
      // `ApiKeyCreate` (ADR 0083): the agent asks for an API key and waits. The person's answer is a `ui_action` whose
      // `context` is the receipt (id, name, scopes, last4); the scripted agent echoes it, so a test can read what
      // reached it (and that no key did)
      return {
        start: [
          working,
          {
            kind: "agent_message",
            data: {
              messageId: nextMessageId(),
              final: true,
              text: "Your pipeline needs an API key. Make it here: I won't see it.",
            },
          },
          {
            kind: "trusted_request",
            data: {
              component: "ApiKeyCreate",
              hints: {
                name: "CI pipeline",
                scopes: ["agent.read", "thread.read"],
                expiresInDays: 30,
              },
            },
          },
          {
            kind: "agent_status",
            data: { status: "input_required", detail: "Waiting for your API key" },
          },
          { kind: "thread_state", data: { state: "blocked" }, setState: "blocked", system: true },
        ],
        resume: (_answer, context) => [
          working,
          {
            kind: "agent_message",
            data: {
              messageId: nextMessageId(),
              final: true,
              text: `Receipt: ${JSON.stringify(context ?? {})}`,
            },
          },
          ...finish(`made ${String(context?.name ?? "a key")}`),
        ],
      };
    }
    case "describe":
    case "describe-long":
    case "Plan": // plain words, for the screenshots and the e2e of descriptions
      return {
        start: [
          working,
          {
            kind: "agent_status",
            data: { status: "working", detail: "Reading the repository" },
          },
          {
            kind: "agent_message",
            data: { messageId: nextMessageId(), final: true, text: "Plan: add a test" },
          },
          ...finish(`echo: ${text}`),
          {
            kind: "thread_described",
            system: true,
            data: {
              description: word === "describe" ? DESCRIPTION : LONG_DESCRIPTION,
              source: "model",
            },
          },
        ],
      };
    case "partial": {
      const messageId = nextMessageId();
      return {
        start: [
          working,
          {
            kind: "agent_message",
            data: { messageId, final: false, text: "I'll start with the failing test" },
          },
          {
            kind: "agent_message",
            data: {
              messageId,
              final: true,
              text: "I'll start with the failing test, then make the smallest change that fixes it.\n\n- add a regression test\n- fix `parse()` and run the suite\n- open a pull request",
            },
          },
          ...finish(`echo: ${text}`),
        ],
      };
    }
    case "unreachable":
      return {
        start: [
          {
            kind: "error",
            data: {
              message: "the agent could not be reached: connection refused",
              retryable: true,
            },
            system: true,
          },
          { kind: "thread_state", data: { state: "blocked" }, setState: "blocked", system: true },
        ],
      };
    default:
      return { start: [working, ...finish(`echo: ${text}`)] };
  }
}

/** The orchestrator's fake agent answers `CancelTask` with the status text "canceled". */
export const cancelSteps: Step[] = [
  { kind: "agent_status", data: { status: "canceled", detail: "canceled" } },
  { kind: "thread_state", data: { state: "cancelled" }, setState: "cancelled", system: true },
];

/** What the person asks in each turn of the long thread (`longThreadTurn`), in rotation. */
const LONG_ASKS = [
  "The redirect after signing in loops back to the login page. Can you find out why?",
  "Add a regression test for it, next to the existing login tests.",
  "Does the same happen when the `next` parameter is an absolute URL?",
  "Please rename `login::redirects_home_after_sign_in` so that it says what it checks.",
  "Run the whole suite again and tell me what is slow.",
  "Open a pull request for the change.",
];

/**
 * One turn of the long thread (`POST /__mock/long-thread`): what the person asks and what the coder
 * did about it, the shape of a `Fix` turn with a few steps fewer. The steps come after the person's
 * message (and, from the second turn on, the `job_started` that opens the job). `n` counts from 1.
 */
export function longThreadTurn(n: number): { text: string; steps: Step[] } {
  const ask = LONG_ASKS[(n - 1) % LONG_ASKS.length] ?? "";
  const commit = commitOf(n);
  return {
    text: `Turn ${n}: ${ask}`,
    steps: [
      working,
      doing("Reading src/auth/login.rs and its tests"),
      tool(1, "read src/auth/login.rs", "read", {
        input: { path: "src/auth/login.rs" },
        output: { text: "pub fn login(req: &Request) -> Redirect { … }" },
      }),
      doing("$ cargo test -p auth login::"),
      tool(2, "cargo test -p auth", "execute", {
        input: { command: "cargo test -p auth" },
        output: { text: "test result: ok. 42 passed; 0 failed" },
      }),
      ...coderPushed(commit, { passed: true, summary: "42 tests passed" }),
      // a pull request card in every fifth turn: the shape the cards add to a turn
      ...(n % 5 === 0 ? [coderPullRequest] : []),
      { kind: "agent_status", data: { status: "completed", detail: CODER_SUMMARY } },
      done,
    ],
  };
}
