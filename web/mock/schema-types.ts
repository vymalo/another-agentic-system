import type * as M from "../src/lib/api/generated/chat/src/models";
import type {
  Absent,
  Actor,
  ArtifactFile,
  Event,
  EventData,
  EventKind,
  ThreadExport,
} from "../src/lib/api/types";

/*
 * The types of the chat API's documents as the mock builds them, by the names the OpenAPI document gave them (the mock and its
 * tests were written against `components["schemas"][...]`): the models of `orchestrator/schema/*.cstack` as the app reads them
 * (`Absent`), and the event log's types, which the schemas do not hold (`src/lib/api/log-types.ts`).
 */
type Schemas = {
  Actor: Actor;
  Agent: Absent<M.Agent>;
  ArtifactFile: ArtifactFile;
  Branches: Absent<M.Branches>;
  CheckSource: M.CheckSource;
  Event: Event;
  EventData: EventData;
  EventKind: EventKind;
  Me: Absent<M.Me>;
  MyUsage: Absent<M.MyUsage>;
  MyUsageBreakdown: Absent<M.MyUsageBreakdown>;
  Prompt: Absent<M.Prompt>;
  PromptList: Absent<M.PromptList>;
  PromptSummary: Absent<M.PromptSummary>;
  Schedule: Absent<M.Schedule>;
  Team: Absent<M.Team>;
  TeamInput: Absent<M.TeamInput>;
  TeamMember: Absent<M.TeamMember>;
  ScheduleList: Absent<M.ScheduleList>;
  SharedThread: Absent<M.SharedThread>;
  Thread: Absent<M.Thread>;
  ThreadExport: ThreadExport;
  ThreadJob: Absent<M.ThreadJob>;
  ThreadSearchPage: Absent<M.ThreadSearchPage>;
  ThreadShareLink: Absent<M.ThreadShareLink>;
  ThreadState: M.ThreadState;
  ThreadTools: Absent<M.ThreadTools>;
  ToolServer: Absent<M.ToolServer>;
  UserToolAuthorization: Absent<M.UserToolAuthorization>;
  AccountErased: Absent<M.AccountErased>;
  HandoffAnswer: Absent<M.HandoffAnswer>;
  HandoffDecided: Absent<M.HandoffDecided>;
  CheckpointAnswer: Absent<M.CheckpointAnswer>;
  CheckpointDecided: Absent<M.CheckpointDecided>;
  AccountLinkView: Absent<M.AccountLinkView>;
  DeviceView: Absent<M.DeviceView>;
  MyDevices: Absent<M.MyDevices>;
  ApiKeyView: Absent<M.ApiKeyView>;
  Memory: Absent<M.Memory>;
  MemoryList: Absent<M.MemoryList>;
  MemoryGrant: Absent<M.MemoryGrant>;
  MemorySettings: Absent<M.MemorySettings>;
  CreatedApiKey: Absent<M.CreatedApiKey>;
  MyApiKeys: Absent<M.MyApiKeys>;
  RegisteredDevice: Absent<M.RegisteredDevice>;
  NotificationSettings: Absent<M.NotificationSettings>;
  ThreadNotification: Absent<M.ThreadNotification>;
  PublicConfig: Absent<M.PublicConfig>;
  DeletedGithubLink: Absent<M.DeletedGithubLink>;
  StartedGithubLink: Absent<M.StartedGithubLink>;
  MyLinks: Absent<M.MyLinks>;
  UserToolServer: Absent<M.UserToolServer>;
  UserToolServers: Absent<M.UserToolServers>;
};

export interface components {
  schemas: Schemas;
}
