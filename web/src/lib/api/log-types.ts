/*
 * The thread's event log as the export document and the mock hold it. The chat API has no procedure that answers these
 * (`exportThread` is plain HTTP, ADR 0125; the AG-UI streams carry events as AG-UI events), so they are written here,
 * as the former OpenAPI document gave them, and not generated.
 */

import type { AgentTarget, CheckSource, Thread, ThreadState } from "./generated/chat/src/models";
import type { Absent } from "./types";

export type Actor = {
  type: "user" | "agent" | "system";
  name: string;
  revision?: string;
};

export type EventKind =
  | "user_message"
  | "agent_message"
  | "agent_reasoning"
  | "agent_status"
  | "artifact"
  | "thread_state"
  | "error"
  | "ui_surface"
  | "ui_action"
  | "ci_result"
  | "check_result"
  | "job_started"
  | "rework"
  | "ui_catalog"
  | "agent_step"
  | "thread_titled"
  | "thread_described"
  | "thread_suggested"
  | "thread_forked"
  | "thread_imported"
  | "run_limited"
  | "tools_attached"
  | "tools_detached"
  | "memory_switched"
  | "ask_started"
  | "thread_shared"
  | "thread_unshared"
  | "ask_finished"
  | "model_usage"
  | "model_usage_total"
  | "child_session_opened"
  | "child_session_reported"
  | "child_session_closed"
  | "child_session_start_asked"
  | "child_session_start_ended"
  | "child_session_close_asked"
  | "child_session_state"
  | "trusted_request"
  | "team_formed"
  | "team_member_added"
  | "team_member_removed"
  | "turn_started"
  | "turn_finished"
  | "handoff_proposed"
  | "handoff_decided"
  | "fan_in"
  | "team_capped"
  | "team_checkpoint";

export type EventData = {
  text?: string;
  messageId?: string;
  delivery?: "steer" | "interrupt" | "wait";
  /** Who sent the message when it was not the person at the chat: `schedule` (issue #414). Absent for the chat. */
  origin?: "agui" | "mcp" | "schedule";
  mentions?: Mention[];
  pick?: {
    model?: string;
    reasoningEffort?: "none" | "minimal" | "low" | "medium" | "high" | "xhigh" | "max";
  };
  tier?: "plan" | "edits" | "auto" | "bypass";
  tierCap?: "plan" | "edits" | "auto" | "bypass";
  networkTier?: "offline" | "allow-list" | "open";
  networkTierCap?: "offline" | "allow-list" | "open";
  runId?: string;
  final?: boolean;
  /** The agent was stopped while it wrote this message: the words are its beginning. */
  stopped?: boolean;
  truncated?: boolean;
  purpose?: "working" | "answer";
  via?: "turn_output";
  status?: string;
  detail?: string;
  servers?: string[];
  /** `memory_switched`: whether the thread's agent may use the person's notes (ADR 0091). */
  on?: boolean;
  name?: string;
  mimeType?: string;
  uri?: string;
  file?: ArtifactFile;
  state?:
    | ThreadState
    | ("running" | "waiting" | "completed" | "failed" | "canceled")
    | ("input_required" | "auth_required" | "rejected" | "timed_out")
    | ("working" | "idle" | "closed");
  ask?: number;
  agent?: string;
  by?: string | ("agent" | "person");
  depth?: number;
  stepId?: string;
  parentStepId?: string;
  question?: string;
  artifacts?: {
    name: string;
    uri?: string;
    mimeType?: string;
  }[];
  error?: string;
  form?: boolean;
  message?: string;
  retryable?: boolean;
  operations?: {
    [key: string]: unknown;
  }[];
  surfaceId?: string;
  sourceComponentId?: string;
  context?: {
    [key: string]: unknown;
  };
  version?: string | number;
  catalogId?: string;
  digest?: string;
  catalog?: {
    [key: string]: unknown;
  };
  source?: CheckSource | ("model" | "user");
  title?: string;
  description?: string;
  suggestions?: string[];
  from?: {
    threadId: string;
    seq: number;
  };
  target?: AgentTarget;
  job?: number;
  session?: string;
  thread?: string;
  keepOpen?: boolean;
  round?:
    | number
    | {
        number: number;
        by?: "agent" | "person";
      };
  request?: string;
  outcome?: "opened" | "failed";
  reason?: string;
  cancel?: boolean;
  closing?: boolean;
  closeAsked?: boolean;
  report?: "done" | "failed" | "canceled" | "blocked";
  component?: "McpCredential" | "ApiKeyCreate";
  hints?: {
    name?: string;
    scopes?: string[];
    expiresInDays?: number;
  };
  counted?: false;
  clientKind?: "phone" | "desktop" | "web" | "agent";
  attempt?: number;
  maxAttempts?: number;
  commit?: string;
  id?: string;
  path?: string[];
  kind?: "subagent" | "tool" | "command" | "message" | "fork" | "edit";
  label?: string;
  phase?: "start" | "update" | "end";
  icon?: string;
  input?: {
    [key: string]: unknown;
  };
  output?: {
    text: string;
    truncated?: true;
    bytes?: number;
    error?: true;
  };
  task?: string;
  call?: string;
  provider?: string;
  model?: string;
  inputTokens?: TokenCount;
  outputTokens?: TokenCount;
  totalTokens?: TokenCount;
  reasoningTokens?: TokenCount;
  cachedInputTokens?: TokenCount;
  cacheWriteInputTokens?: TokenCount;
  contextWindow?: TokenCount;
  /** The id the model gateway's ledger bills the call under; omitted when the call was not debited. */
  billingId?: string;
  totals?: {
    provider?: string;
    model: string;
    inputTokens: TokenCount;
    outputTokens: TokenCount;
    totalTokens: TokenCount;
    reasoningTokens?: TokenCount;
    cachedInputTokens?: TokenCount;
    cacheWriteInputTokens?: TokenCount;
  }[];
  sandbox?: {
    environment: "kubernetes" | "local" | "devcontainer";
    usage?: {
      cpuMillis?: number;
      memoryBytes?: number;
      commands: number;
      milliseconds: number;
    }[];
  };
  ioDropped?: true;
  summary?: string;
  stale?: boolean;
  findings?: unknown[];
} & {
  [key: string]: unknown;
};

export type Event = {
  seq: number;
  threadId: string;
  at: string;
  kind: EventKind;
  actor: Actor;
  data: EventData;
};

export type Mention = {
  agentId: string;
  label: string;
  start: number;
  end: number;
  cardUrl?: string;
  tierCap?: "plan" | "edits" | "auto" | "bypass";
};

export type ArtifactFile = {
  sha256: string;
  size: number;
  filename?: string;
};

export type ThreadExport = {
  format: "another-agentic-system/thread-export";
  version: 1;
  exportedAt: string;
  thread: Absent<Thread>;
  job: {
    [key: string]: unknown;
  };
  versions: {
    orchestrator: {
      version: string;
      revision: string;
    };
    agents: {
      agent: string;
      name: string | null;
      version: string;
      build?: {
        [key: string]: string;
      };
      fromJob?: number;
    }[];
    web: {
      revision: string;
    };
  };
  binding: {
    agentId: string;
    contextId: string | null;
    taskId?: string | null;
    taskState?: string | null;
    revision?: string | null;
  } | null;
  events: Event[];
  eventsTruncated: boolean;
};

/** A question of the UI catalog's `Choices`, as a prompt's variable. */
export type ChoicesQuestion = {
  id: string;
  question: string;
  help?: string;
  type?:
    | "single"
    | "multiple"
    | "select"
    | "text"
    | "longText"
    | "confirm"
    | "number"
    | "scale"
    | "date"
    | "rank";
  options?: {
    value: string;
    label: string;
    description?: string;
    icon?:
      | "agent"
      | "read"
      | "edit"
      | "delete"
      | "move"
      | "search"
      | "execute"
      | "think"
      | "fetch"
      | "web"
      | "git"
      | "test"
      | "file"
      | "tool"
      | "opencode";
    recommended?: boolean;
  }[];
  multiple?: boolean;
  allowOther?: boolean;
  required?: boolean;
  default?: string | string[];
  min?: number;
  max?: number;
  yesLabel?: string;
  noLabel?: string;
  minValue?: string;
  maxValue?: string;
  step?: string;
  unit?: string;
  from?: number;
  to?: number;
  fromLabel?: string;
  toLabel?: string;
  minDate?: string;
  maxDate?: string;
};

type TokenCount = number;
