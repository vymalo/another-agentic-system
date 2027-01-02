// Writes docs/api/reference.md, the chat API's procedure table, from the CrateStack schemas in orchestrator/schema.
// The names, the kinds, the arguments and the results are read from the schemas; the one-line descriptions are below, and a
// procedure with no description (or a description with no procedure) fails the run, so the page cannot go stale.
//
//   node generate-api-reference.mjs           write the page
//   node generate-api-reference.mjs --check   fail when the page on disk is not what the schemas give (the docs build runs this)
import { mkdirSync, readdirSync, readFileSync, unlinkSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const schemas = resolve(here, "../orchestrator/schema");
const page = resolve(here, "api/reference.md");
// The page is an index and one short page for each topic below, so that no page is over 400 tokens (1,600 characters): the
// generator fails when one is. A topic is some schema files (the keys of GROUPS), and the pages are in the folder reference/.
const folder = resolve(here, "api/reference");
const PAGE_LIMIT = 1600;
const TOPICS = [
  ["account", "Account", "The person's identity, usage and own account.", ["chat/me.cstack", "chat/account.cstack"]],
  ["api-keys-and-agents", "API keys and agents", "A person's keys, and the agents they may target. More: [the keys of the edge](api-keys-for-chats.md).", ["chat/apikeys.cstack", "chat/agents.cstack"]],
  ["tool-servers", "Tool servers", "More: [on the person's computer](tool-servers-own.md).", ["chat/tools.cstack"]],
  ["tool-servers-own", "A person's tools on their computer", "For an agent that runs on the person's own computer.", ["chat/own_tools.cstack"]],
  ["links", "Linked accounts", null, ["chat/links.cstack"]],
  ["cloud-agents-github", "An agent's GitHub", null, ["chat/cloud_agent_github.cstack"]],
  ["sign-up-and-limits", "Sign-up and limits", null, ["chat/signup.cstack", "chat/profiles.cstack"]],
  ["kill-switch-and-reports", "Kill switch, stops and reports", "An operator blocks a person or reads the safety stops; a person reports an answer.", ["chat/blocks.cstack", "chat/safety_stops.cstack", "chat/answer_reports.cstack"]],
  ["memory", "Memory", "More: [what agents learned](memory-lessons.md).", [["chat/memory.cstack", ["listMyMemories", "createMyMemory", "editMyMemory", "deleteMyMemory", "getMyMemorySettings", "putMyMemorySettings", "putThreadMemory"]]]],
  ["memory-lessons", "Memory: lessons", "What agents learned with the person: [the contract](../memory-v1/lessons.md).", [["chat/memory.cstack", ["listMyLessonPlaces", "listMyLessons", "forgetMyLesson", "forgetMyLessons", "getMyLearning", "putMyLearning"]]]],
  ["devices", "Push devices", null, [["chat/devices.cstack", ["listMyDevices", "registerDevice", "deleteDevice", "sendTestPush"]]]],
  ["notifications", "Notification settings", null, [["chat/devices.cstack", ["getNotificationSettings", "putNotificationSettings", "getNotification", "getThreadNotifications", "putThreadNotifications"]]]],
  ["cloud-agents", "Cloud agents", "A person's own cloud agents. Off unless the deployment sets `cloudAgents`. [The rules](../config/platform/cloud-agents.md). More: [own skills](cloud-agents-skills.md), [an agent's GitHub](cloud-agents-github.md).", [["chat/cloud_agents.cstack", ["listMyCloudAgents", "getCloudAgentOffer", "createCloudAgent", "updateCloudAgent", "deleteCloudAgent", "listSkillMarketplace", "getSkillMarketplaceItem"]]]],
  ["cloud-agents-skills", "My skills", null, ["chat/my_skills.cstack"]],
  ["cloud-agents-start", "The start of a cloud agent", "A sleeping agent takes seconds or minutes to start. What the chat says meanwhile: [`vymalo.start`](../agui/schemas/activities.md).", [["chat/cloud_agents.cstack", ["wakeCloudAgent"]]]],
  ["shared-agents", "Shared agents", "A person's cloud agent, and the people its creator invites: [the contract](../shared-cloud-agents-v1.md). More: [accounts](shared-agents-accounts.md).", [["chat/cloud_agents.cstack", ["getCloudAgentAccess", "listSharedCloudAgents", "acceptCloudAgentInvitation", "listCloudAgentInvitations", "createCloudAgentInvitation", "revokeCloudAgentInvitation"]]]],
  ["shared-agents-accounts", "Agents of an account", "How a cloud agent of an account of several members is opened to them: [the contract](../shared-cloud-agents-v1/accounts.md).", [["chat/cloud_agents.cstack", ["getCloudAgentSharing", "shareCloudAgent"]]]],
  ["shared-projects", "Shared projects", "Not built: [the contract](../shared-projects-v1.md). More: [people](shared-projects-people.md), [chats](shared-projects-chats.md), [pledge](shared-projects-pledge.md), [accounts](shared-projects-accounts.md).", [["chat/projects.cstack", ["listProjects", "createProject", "getProject", "updateProject", "deleteProject", "getProjectAccess", "listProjectAgents", "addProjectAgent", "removeProjectAgent"]]]],
  ["shared-projects-people", "People of a project", "Who is in a project, and how they join: [the contract](../shared-projects-v1.md).", [["chat/projects.cstack", ["listProjectPeople", "setProjectRole", "removeProjectPerson", "listProjectInvitations", "createProjectInvitation", "revokeProjectInvitation", "previewProjectInvitation", "acceptProjectInvitation"]]]],
  ["shared-projects-accounts", "Projects of an account", "How a project of an account of several members is opened to them: [the contract](../shared-projects-v1/accounts.md).", [["chat/projects.cstack", ["enterAccountProjects", "shareProject"]]]],
  ["shared-projects-pledge", "Pledge and hand-over", "Who a project counts for: [the contract](../shared-projects-v1.md).", [["chat/projects.cstack", ["getProjectPledge", "putProjectPledge", "getProjectUsage", "offerProject", "withdrawProjectOffer", "answerProjectOffer"]]]],
  ["shared-projects-chats", "Chats of a project", "Its chats, and the line that finds them: [the contract](../shared-projects-v1.md).", [["chat/projects.cstack", ["listProjectThreads", "createProjectThread", "copyThreadToProject", "openProjectLine", "listProjectProposals", "closeProjectProposal"]]]],
  ["api-keys-for-chats", "API keys for chats", null, ["chat/key_pledges.cstack"]],
  ["model-keys", "Model keys", null, ["chat/model_keys.cstack"]],
  ["schedules", "Schedules", null, ["chat/schedules.cstack"]],
  ["tasks", "Tasks", "Work with a list of triggers: [the contract](../tasks-v1.md).", ["chat/tasks.cstack"]],
  ["teams", "Teams", null, ["chat/teams.cstack"]],
  ["comments", "Comments", null, ["chat/comments.cstack", "chat/answer_ratings.cstack"]],
  ["prompts", "Prompts", null, ["chat/prompts.cstack"]],
  ["threads", "Threads", "More: [what changed and what went](thread-changes.md).", [["chat/threads.cstack", ["listThreads", "listHookThreads", "openMainThread", "getThread", "patchThread", "deleteThread", "arrangeThread", "putThreadTools", "cancelThread", "goOnInAccount"]]]],
  ["thread-changes", "Thread changes", "What a client that keeps threads asks: [the contract](../thread-changes-v1.md).", [["chat/threads.cstack", ["listThreadChanges", "checkRemovedThreads"]]]],
  ["forks-and-search", "Forks, helpers and search", null, [["chat/threads.cstack", ["closeChildSession", "startChildSession", "forkThread", "listBranches", "searchThreads"]]]],
  ["approvals", "Tool approvals", null, ["chat/approvals.cstack"]],
  ["sharing", "Sharing", null, ["chat/sharing.cstack"]],
  ["agui", "Running an agent (AG-UI)", null, ["chat/agui.cstack"]],
  ["export-and-artifacts", "Export and artifacts", null, [["chat/files.cstack", ["exportThread", "listThreadArtifacts", "readArtifact", "readSharedArtifact"]]]],
  ["files", "Files and imports", "More: [all files of a person](files-all.md).", [["chat/files.cstack", ["uploadAttachment", "importThread", "uploadFile", "joinFile", "readFile", "deleteFile", "deleteThreadFiles"]]]],
  ["files-all", "All files of a person", "Every file a person uploaded, whatever the chat: [the contract](../files/all-files.md).", ["chat/my_files.cstack"]],
  ["public", "Without sign-in", null, ["public.cstack"]],
];

// What each procedure does, in one sentence. The schemas hold no descriptions of their own.
const WHAT = {
  getMe: "Reads the signed-in person: identity, roles, permissions and agents.",
  getMyUsage: "Reads the person's usage for a month.",
  getMyUsageBreakdown: "Reads the person's usage for a month cut by day, kind, conversation or agent.",
  getConfig: "Reads the deployment's configuration that a client needs.",
  listAgents: "Lists the agents the person may target.",
  getRegistry: "Reads the state of the agent registry's sources.",
  listMyLinks: "Lists the person's links to external accounts (GitHub).",
  startGithubLink: "Starts the link of the person's GitHub account and returns the URL to send them to.",
  completeGithubLink: "Finishes the link with the code and state GitHub sent the browser back with.",
  deleteGithubLink: "Unlinks the person's GitHub account and revokes the authorization at GitHub.",
  getCloudAgentGithub: "Reads the GitHub link a cloud agent has of its own. Without one it uses the person's.",
  startCloudAgentGithub: "Starts a GitHub link of one cloud agent's own and returns the URL to send its creator to.",
  completeCloudAgentGithub: "Finishes the agent's own link with the code and state GitHub sent the browser back with.",
  deleteCloudAgentGithub: "Removes the agent's own link. It uses the person's again.",
  deleteAccount: "Erases the person's own account after a confirmation, and keeps only counts, for a set time.",
  rateAnswer: "Gives an answer a thumb up or down, or takes it off.",
  listAnswerRatings: "Lists the rated answers of a thread.",
  reportAnswer: "Reports a bad answer: keeps the question and the answer text, a reason and an optional note for 90 days, for the support staff.",
  listMyDevices: "Lists the person's push devices. Never an address.",
  registerDevice: "Registers a push device from a Web Push subscription and returns its id. The same address again is the same device.",
  deleteDevice: "Removes a push device and erases its sealed address.",
  sendTestPush: "Sends one test push to the person's own device, now, in one try.",
  getNotificationSettings: "Reads the person's push level and language: all and en until they change them.",
  putNotificationSettings: "Replaces the person's push level and language.",
  getNotification: "Reads one of the person's own notifications by id: kind, thread id, count and time, never a word of the thread.",
  getThreadNotifications: "Reads the push level of one of the person's threads: inherit until they set one.",
  putThreadNotifications: "Sets the push level of one of the person's threads, or inherit to follow the person's.",
  listMyApiKeys: "Lists the person's keys.",
  createApiKey: "Makes a key and returns it once.",
  revokeApiKey: "Deletes a key.",
  createInvitation: "An operator invites an e-mail address and gets the token once.",
  listInvitations: "An operator lists the invitations and where each stands.",
  revokeInvitation: "An operator ends an invitation and the admission it gave.",
  redeemInvitation: "The invited person redeems the token and is admitted.",
  blockPerson: "An operator stops a person from starting new work, with a reason.",
  unblockPerson: "An operator lifts the block of a person, with a reason.",
  listBlocks: "An operator lists the blocks, standing and lifted.",
  listSafetyStops: "An operator lists the runs a safety check stopped, newest first.",
  listMyMemories: "Lists the person's own memory notes, newest first, paged.",
  createMyMemory: "Writes a memory note of the person's own.",
  editMyMemory: "Replaces the words of one of the person's notes.",
  deleteMyMemory: "Deletes one of the person's notes; a note that is gone is a success.",
  getMyMemorySettings: "Reads which agents may read and write the person's memory.",
  putMyMemorySettings: "Sets what one agent may read and write of the person's memory.",
  listMyLessonPlaces: "Lists where the person's agents keep what they learned, and how much.",
  listMyLessons: "Lists what agents learned in one place, the last changed first.",
  forgetMyLesson: "Deletes one lesson with its evidence, at every agent that may hold it.",
  forgetMyLessons: "Deletes every lesson of one place that the person may delete.",
  getMyLearning: "Reads where agents may keep what they learn with the person.",
  putMyLearning: "Sets where agents may keep what they learn with the person.",
  putThreadMemory: "Turns the memory switch of one of the person's threads on or off.",
  assignProfile: "An operator gives a person a named profile of the limits.",
  unassignProfile: "An operator takes the profile of a person away.",
  listProfileAssignments: "An operator lists the profiles and who has one.",
  listMyCloudAgents: "Lists the person's cloud agents, each with its skills and their text.",
  getCloudAgentOffer: "Says what a cloud agent's form may name, and the limits of its skills.",
  createCloudAgent: "Makes a cloud agent with its skills and role; it starts at once.",
  updateCloudAgent: "Changes a cloud agent or its role, and replaces its skills; it keeps its id.",
  deleteCloudAgent: "Deletes a cloud agent.",
  wakeCloudAgent: "Asks a sleeping cloud agent to start, and does not wait for it.",
  getCloudAgentAccess: "Says whether the person made a cloud agent or is a member of it; 404 for anybody else.",
  listSharedCloudAgents: "Lists the cloud agents other people share with the person.",
  acceptCloudAgentInvitation: "Makes the person a member of a cloud agent, by the code of an invitation.",
  listCloudAgentInvitations: "Lists the invitations to the person's own cloud agent, never who accepted.",
  getCloudAgentSharing: "Says which members of the person's account use their cloud agent.",
  shareCloudAgent: "Opens the person's cloud agent to everyone of their account, or to chosen members.",
  createCloudAgentInvitation: "Makes an invitation to the person's own cloud agent; its code is shown once.",
  revokeCloudAgentInvitation: "Ends an invitation, and the membership of who accepted it.",
  listProjects: "Lists the shared projects the person is in.",
  createProject: "Makes a project; the person is its owner.",
  enterAccountProjects: "Lets the person into every project everyone of their account opens, and lists the ones they are in.",
  shareProject: "Says which members of its account open a project.",
  getProject: "Reads a project as the person sees it.",
  updateProject: "Changes a project's name, text or chat memory.",
  deleteProject: "Deletes a project and all it holds.",
  getProjectAccess: "Says what the person is to a project or a chat of it.",
  listProjectPeople: "Lists the people of a project, never an e-mail.",
  setProjectRole: "Makes a person a manager or a member.",
  removeProjectPerson: "Removes a person, or leaves the project.",
  listProjectInvitations: "Lists the invitations, never who accepted.",
  createProjectInvitation: "Makes an invitation; its code is shown once.",
  revokeProjectInvitation: "Ends an open invitation.",
  previewProjectInvitation: "Reads what an invitation is to, and joins nothing.",
  acceptProjectInvitation: "Joins the project of a code.",
  getProjectPledge: "Reads the owner's signed pledge.",
  putProjectPledge: "Keeps a new pledge of the owner's.",
  getProjectUsage: "Reads a month's amounts: each person's for the owner, the person's own for others.",
  offerProject: "Offers the project to one of its people.",
  withdrawProjectOffer: "Takes the offer back.",
  answerProjectOffer: "Accepts or declines the project.",
  listProjectThreads: "Lists the chats the person can read.",
  createProjectThread: "Makes an empty chat.",
  copyThreadToProject: "Copies a thread of the person's own into the project.",
  openProjectLine: "Opens the person's private line, which finds chats.",
  listProjectProposals: "Lists where the line suggested to send words.",
  closeProjectProposal: "Says where the words were sent, or that they were not.",
  listProjectAgents: "Lists the agents and teams of a project.",
  addProjectAgent: "Adds an agent or a team of the person's own.",
  removeProjectAgent: "Removes an agent or a team.",
  listMyModelKeyProviders: "Lists each provider with the person's key line. Never the key.",
  setMyModelKey: "Sets or replaces the person's key. Write only.",
  deleteMyModelKey: "Deletes the person's key of a provider.",
  listKeyPledges: "Lists what the person signed for their keys, without the statements.",
  putKeyPledge: "Keeps what the person's device signed for one key: the most it may use in a month, and until when.",
  setMyModelKeyCap: "Sets or clears the day's token cap.",
  listMySkills: "Lists the person's own skills by title, without their texts, and says how much room is left.",
  getMySkill: "Reads one of the person's own skills, whole.",
  createMySkill: "Saves a skill of the person's own, after the checks of a form's skill and one for hidden characters.",
  updateMySkill: "Changes a skill that is still at the revision that was read; its name stays.",
  deleteMySkill: "Deletes a skill; the cloud agents that have a copy keep it.",
  listSkillMarketplace: "Lists the skills catalogue, by id, with a query and pages.",
  getSkillMarketplaceItem: "Reads one catalogue skill, in the shape a form's skills take.",
  listToolServers: "Lists the tool servers the deployment offers.",
  listUserToolServers: "Lists the person's own tool servers.",
  createUserToolServer: "Adds a tool server of the person's own.",
  updateUserToolServer: "Changes one of the person's tool servers.",
  deleteUserToolServer: "Removes one of the person's tool servers, if it is still at the revision the client read.",
  listUserToolServerTools: "Asks one of the person's tool servers for its tools and lists them.",
  offerUserTools: "Lists the tools of all the person's tool servers that are ready.",
  prepareUserTools: "Reads what the person's tool servers offer while they write, and waits for none of them.",
  callUserTool: "Calls one of them, and answers its text.",
  authorizeUserToolServer: "Returns the URL where the person signs in to one of their tool servers.",
  listSchedules: "Lists the person's schedules.",
  createSchedule: "Makes a schedule: a prompt sent to an agent at chosen times.",
  getSchedule: "Reads one schedule.",
  deleteSchedule: "Deletes one schedule.",
  listTasks: "Lists the person's tasks, and the schedules made before there were tasks.",
  createTask: "Makes a task, once the person signed a limit for exactly it.",
  getTask: "Reads one task and its last 50 runs.",
  updateTask: "Puts another task in the place of one, once the person signed a limit for it.",
  deleteTask: "Deletes one task. Its chats stay.",
  runTask: "Starts a run now, and answers its chat.",
  listTeams: "Lists the person's saved teams.",
  createTeam: "Saves a new team.",
  getTeam: "Reads one team.",
  replaceTeam: "Replaces a team with a new version of it.",
  deleteTeam: "Deletes a team.",
  decideHandoff: "Answers the hand-off that waits for the person: approve, edit, redirect or stop.",
  answerApproval: "Answers the tool call that waits for the person: allow it, or refuse it with an optional reason.",
  listPendingApprovals: "Lists the tool calls that wait for the person's answer, with what they would run.",
  createComment: "Writes a comment, or a reply, on a message of a thread.",
  listComments: "Lists the comments of a thread, oldest first, open or resolved.",
  resolveComment: "Closes or opens again a whole thread of comments.",
  deleteComment: "Deletes a comment for good, and with a root its replies.",
  pinMessage: "Pins or unpins a message of a thread, or a comment (at most 20).",
  listPins: "Lists the pins of a thread, in the order they were made.",
  addTeamMember: "Adds a member to a team thread that runs (the owner only).",
  removeTeamMember: "Takes a member off a team thread that runs (not the lead; two stay).",
  decideCheckpoint: "Answers the checkpoint that waits for the person: continue.",
  listPrompts: "Lists the prompts in the person's library.",
  createPrompt: "Saves a new prompt.",
  getPrompt: "Reads one prompt.",
  updatePrompt: "Changes a prompt.",
  deletePrompt: "Deletes a prompt.",
  renderPrompt: "Fills in a prompt's variables and returns its text. It reads: nothing is written.",
  listThreads: "Lists the person's threads.",
  listThreadChanges: "Says which threads changed or went since a cursor.",
  checkRemovedThreads: "Says which of the threads a client kept were deleted, and which went by age.",
  listHookThreads: "Lists the person's hook threads: the runs that GitHub App webhooks started for them.",
  openMainThread: "Opens the person's one long chat with an agent, made on the first call: the thread flagged `main`.",
  getThread: "Reads one thread.",
  patchThread: "Changes a thread's title, description, model or reasoning effort.",
  deleteThread: "Deletes a thread.",
  arrangeThread: "Pins, archives or moves a thread in the list.",
  putThreadTools: "Sets the tool servers a thread uses.",
  cancelThread: "Cancels the thread's running work.",
  goOnInAccount: "Goes on now with what a limit of the person's account stopped, once the limit is lifted.",
  closeChildSession: "Closes a helper session started from a thread.",
  startChildSession: "Starts a helper session from a thread.",
  forkThread: "Makes a new thread from a point of an existing one.",
  listBranches: "Lists the forks of a thread.",
  importThread: "Makes a new thread of an export file the person brings, addressed to an agent. The file is the body, at most 4 MiB.",
  searchThreads: "Searches the person's threads. It reads: nothing is written.",
  getAccountSharing: "Says what the person's account allows of links to its chats, at most.",
  setAccountSharing: "Sets it. For the owner and the admins of the account.",
  shareThread: "Sets who may read a thread through its link.",
  unshareThread: "Stops sharing a thread.",
  rotateThreadShare: "Gives a shared thread a new link, which ends the old one.",
  getSharedThread: "Reads a thread that was shared with the signed-in person.",
  runAgent: "Runs an agent on a message and streams the frames of the run.",
  connectThread: "Follows a thread live and streams its frames, from a point if given.",
  connectSharedThread: "Follows a shared thread live and streams its frames.",
  getThreadHistory: "Reads a page of a thread's history.",
  getSharedThreadHistory: "Reads a page of a shared thread's history.",
  getAgentCapabilities: "Reads what an agent can do.",
  exportThread: "Streams a thread as one JSON file: its job, binding and whole log.",
  listThreadArtifacts: "Lists the files a thread's log names, by name, each with its versions. It reads: nothing is written.",
  readArtifact: "Streams a file an agent handed over to a thread the person may read, or says `file_erased` when the age sweep removed it.",
  readSharedArtifact: "Streams a file of a thread shared with the signed-in person, or says `file_erased` when the age sweep removed it.",
  uploadAttachment: "Keeps a file the person sends to one of their threads, and returns its reference.",
  uploadFile: "Keeps a file the person attaches to a message, and returns its id.",
  joinFile: "Makes one file of parts the person uploaded before, or names the parts that are missing.",
  readFile: "Streams one of the person's own files.",
  deleteFile: "Deletes one of the person's own files.",
  deleteThreadFiles: "Deletes every file the person put in a thread.",
  listMyFiles: "Lists the files the person uploaded in all their chats, newest first, by page.",
  deleteMyFile: "Deletes a file in every chat that holds it.",
  replaceMyFile: "Puts a newer version in the place of a file, in every chat that holds it.",
  readPublicSharedArtifact: "Streams a file of a thread shared with a public link, or says `file_erased` when the age sweep removed it.",
  getPublicAuth: "Reads where a browser signs in: issuer, client id and scope.",
  getPublicSharedThread: "Reads a thread shared with a public link.",
  getPublicSharedThreadHistory: "Reads a page of the history of a thread shared with a public link.",
  connectPublicSharedThread: "Follows a thread shared with a public link and streams its frames.",
};

// The title and the lead-in of each file's table, by the file's name.
const GROUPS = {
  "chat/me.cstack": ["The person", "Who is signed in, their usage and the public configuration."],
  "chat/agents.cstack": ["Agents", "The agents a person may target."],
  "chat/tools.cstack": ["Tool servers", "The deployment's tool servers and the person's own."],
  "chat/own_tools.cstack": ["A person's tools on their computer", "For an agent that runs there: the credentials stay with the orchestrator."],
  "chat/cloud_agent_github.cstack": ["GitHub of one cloud agent", "A GitHub link of one cloud agent's own, used instead of the person's. Only the agent's creator has these calls."],
  "chat/links.cstack": ["Linked accounts", "A person's own links to external accounts (GitHub). No token is in an argument or an answer."],
  "chat/account.cstack": ["Account", "Erasing a person's own account. Only counts are kept, without a name, for a set time."],
  "chat/apikeys.cstack": ["API keys", "A person's own keys."],
  "chat/signup.cstack": ["Sign-up gate", "Invitations for an invite-only deployment. Off unless the deployment sets `signup`; see [the gate](signup.md)."],
  "chat/safety_stops.cstack": ["Safety stops", "The runs a safety check stopped; see [safety stops](safety-stops.md)."],
  "chat/blocks.cstack": ["Kill switch", "An operator stops one person from starting new work. Off unless the deployment sets `killSwitch`; see [the kill switch](kill-switch.md)."],
  "chat/profiles.cstack": ["Limit profiles", "An operator gives a person a named profile of the `limits` section. Off unless the deployment sets `limits`; see [the limits](limits.md)."],
  "chat/answer_ratings.cstack": ["Answer ratings", "A thumb on an answer: [ratings](../answer-ratings.md)."],
  "chat/answer_reports.cstack": ["Answer reports", "A person reports a bad answer. The question and the answer text are kept 90 days for the support staff, and for nothing else; see [answer reports](answer-reports.md)."],
  "chat/memory.cstack": ["Memory", "A person's own notes and which agents may read and write them. Off unless the deployment sets `memory`; see [a person's memory](memory-v1.md)."],
  "chat/devices.cstack": ["Push devices", "A person's own push devices. No address is in an answer."],
  "chat/cloud_agents.cstack": ["Cloud agents", "A person's own cloud agents. Off unless the deployment sets `cloudAgents`. A form carries up to 1000 skills. Each has a `name`, a `description` and a `text`. The offer says the limits, and [the configuration page](config/platform/cloud-agents.md) says the rules."],
  "chat/my_skills.cstack": ["My skills", "A person's own skills, apart from their cloud agents. Off unless the deployment sets `cloudAgents.skills.library`; see [what it keeps](config/platform/skill-library.md)."],
  "chat/key_pledges.cstack": ["API keys for chats", "What a person signs so that a key of the edge may write to their chats. Off unless the deployment sets `keyPledges`; see [what a key may do](config/people/key-pledges.md)."],
  "chat/model_keys.cstack": ["Model keys", "A person's own model key for their Kombis and their own chats, at their own cost. Off unless the deployment sets `ownKeys` ([the configuration page](config/platform/own-keys.md)): every call answers `model_keys_off` without it. The key is write only: it is in the request that sets it and in no answer."],
  "chat/schedules.cstack": ["Schedules", "A person's schedules: a prompt sent to an agent at chosen times."],
  "chat/tasks.cstack": ["Tasks", "A person's tasks: work with a list of triggers. Off unless the deployment sets `keyPledges.tasks`; see [tasks](tasks-v1.md)."],
  "chat/comments.cstack": ["Comments and pins", "Notes on a thread's messages, and the messages it keeps pinned."],
  "chat/projects.cstack": ["Shared projects", "Chats, agents and documents several people use. Not built: every procedure answers 404 `projects_off`."],
  "chat/teams.cstack": ["Teams", "A person's saved teams, and the answers to a team's hand-off and checkpoint."],
  "chat/prompts.cstack": ["Prompts", "A person's prompt library."],
  "chat/threads.cstack": ["Threads", "Threads, what a person does to them, and search."],
  "chat/approvals.cstack": ["Tool approvals", "Answering a tool call the agent holds, and listing the calls that wait; see [approvals (v1)](../approvals-v1.md)."],
  "chat/sharing.cstack": ["Sharing", "Sharing a thread by a link that can be revoked, and reading a thread shared with you."],
  "chat/agui.cstack": ["AG-UI", "Running an agent, following a thread live, its history and an agent's capabilities."],
  "chat/my_files.cstack": ["All files", "Every file a person uploaded, whatever the chat."],
  "chat/files.cstack": ["Files", "The export, the files an agent handed over, and a person's own files. A file leaves as `FileFrame` and comes in as `Bytes`."],
  "public.cstack": ["Without sign-in", "Called at `/public/rpc/procedure.<name>`, with no identity."],
};

function procedures(file) {
  const lines = readFileSync(resolve(schemas, file), "utf8").split("\n");
  const out = [];
  for (let i = 0; i < lines.length; i++) {
    const m = lines[i].match(/^(mutation )?procedure (\w+)\((.*)\): (.+?)\s*$/);
    if (!m) continue;
    const stream = lines.slice(i + 1, i + 4).some((l) => /^\s+@stream\b/.test(l));
    const args = m[3].trim() === "" ? [] : m[3].split(",").map((a) => a.trim().replace(/^(\w+): (.+)$/, "$1: $2"));
    out.push({ name: m[2], kind: stream ? "stream" : m[1] ? "mutation" : "query", args, result: m[4] });
  }
  return out;
}

function files() {
  const parts = [...readFileSync(resolve(schemas, "chat.cstack"), "utf8").matchAll(/^part "([^"]+)"/gm)].map((m) => m[1]);
  return [...parts, "public.cstack"];
}

const cell = (s) => s.replace(/\|/g, "\\|");
const argText = (a) => {
  const [name, type] = a.split(": ");
  return type.endsWith("?") ? `\`${name}?\`: \`${type.slice(0, -1)}\`` : `\`${name}\`: \`${type}\``;
};
const resultText = (p) =>
  p.result === "NoContent" ? "`NoContent` (`{}`)" : p.kind === "stream" ? `stream of \`${p.result.replace(/\[\]$/, "")}\`` : `\`${p.result}\``;

const all = [];
const tables = new Map();
for (const file of files()) {
  const group = GROUPS[file];
  if (!group) throw new Error(`no title for ${file}: add it to GROUPS in generate-api-reference.mjs`);
  const list = procedures(file);
  all.push(...list);
  const rows = new Map();
  for (const p of list) {
    if (!WHAT[p.name]) throw new Error(`no description for ${p.name}: add it to WHAT in generate-api-reference.mjs`);
    rows.set(p.name, `| \`${p.name}\` | ${p.kind} | ${cell(WHAT[p.name])} | ${p.args.length ? p.args.map(argText).join(", ") : "none"} | ${resultText(p)} |\n`);
  }
  tables.set(file, { group, rows });
}
const extra = Object.keys(WHAT).filter((n) => !all.some((p) => p.name === n));
if (extra.length) throw new Error(`description with no procedure: ${extra.join(", ")}`);
const itemFile = (i) => (Array.isArray(i) ? i[0] : i);
const itemNames = (i) => (Array.isArray(i) ? i[1] : [...tables.get(i).rows.keys()]);
const placed = TOPICS.flatMap((t) => t[3].map(itemFile));
const placedNames = TOPICS.flatMap((t) => t[3].flatMap(itemNames));
const everyName = [...tables.values()].flatMap((t) => [...t.rows.keys()]);
const unplaced = everyName.filter((n) => placedNames.filter((m) => m === n).length !== 1);
if (unplaced.length) throw new Error(`procedure not on exactly one page: ${unplaced.join(", ")}; fix TOPICS in generate-api-reference.mjs`);
const unknown = placed.filter((f) => !files().includes(f));
if (unknown.length) throw new Error(`TOPICS names a schema file the API does not have: ${unknown.join(", ")}`);

const NOTE = "<!-- Generated by docs/generate-api-reference.mjs. Do not edit: change the schemas, then run it. -->";
// The pages of the folder reference/ are one level below docs/api/, so a link of the lead-ins climbs one level.
const lift = (text) => text.replace(/\]\((?!https?:|#|\.\.\/)/g, "](../");
const out = new Map();
const TABLE_HEAD = "| Procedure | Kind | What it does | Arguments | Result |\n|---|---|---|---|---|\n";
for (const [slug, title, lead, items] of TOPICS) {
  const many = items.length > 1;
  let text = `# ${title}\n\n[Index](../reference.md).${lead ? ` ${lead}` : ""}\n\n`;
  for (const item of items) {
    const file = itemFile(item);
    const { group, rows } = tables.get(file);
    const table = TABLE_HEAD + itemNames(item).map((n) => rows.get(n) ?? (() => { throw new Error(`${n} is not in ${file}`); })()).join("");
    if (many) text += `## ${group[0]}\n\n${lift(group[1])}\n\n${table}\n`;
    else text += `${lift(group[1])}\n\n${table}`;
  }
  out.set(`${slug}.md`, text.trimEnd() + "\n");
}

out.set(
  "how-a-call-works.md",
  `---
title: "Chat API reference: how a call works"
---

# How a call works

[Index](../reference.md).

| | Signed in | No sign-in |
|---|---|---|
| Call | \`POST /rpc/procedure.<name>\` | \`POST /public/rpc/procedure.<name>\` |
| Schema | \`chat.cstack\` | \`public.cstack\` |

- **Arguments.** A path value is an argument of the same name, a query value an optional one, a body the argument \`body\`. A header the call reads is an optional argument (\`promptUserSignature\`, \`lastEventId\`). \`?\` marks an optional one.
- **Results.** The result is the answer's body. No body answers \`NoContent\`, which is \`{}\`. A list is an array.
- **Kinds.** A *query* reads and a *mutation* changes state. A *stream* answers \`AguiFrame\` items ([ADR 0118](../../architecture/09-architecture-decisions.md)) until it ends.
- **Batch.** \`chat.cstack\` is served as five modules (conversation, collab, agents, identity, projects). A \`POST /rpc/batch\` holds the operations of one module. A batch of two is refused with 400 \`BAD_REQUEST\`, and no frame runs.
- **Times** are RFC 3339 text. The [\`orch-rpc\` README](../../../orchestrator/crates/rpc/README.md) maps a refusal to its status.

Files and the routes that are not calls are on [their page](files-and-plain-routes.md).
`,
);

out.set(
  "files-and-plain-routes.md",
  `# Files and plain routes

[Index](../reference.md); [how a call works](how-a-call-works.md).

A file is a procedure too ([ADR 0133](../../architecture/09-architecture-decisions.md)). A file in an answer is a stream of \`FileFrame\` items: a \`head\` (type, name, size), then \`data\` pieces or one \`redirect\`. A file in a call is the argument \`data\` of type \`Bytes\`, sent as CBOR (JSON writes it as an array of integers). Contracts: [\`attachments.md\`](../attachments.md), [\`files.md\`](../files.md).

The orchestrator serves no other API. These stay plain HTTP because none is a call: \`/healthz\`, \`/readyz\`, \`/metrics\`, the OAuth callback and client metadata document, \`/.well-known/api-catalog\`, \`/webhooks/*\` and \`/mcp\`.
`,
);


// The pages of a big topic are linked from its first page: the index has no room for them.
const list = TOPICS.filter(([slug]) => !slug.startsWith("shared-projects-") && slug !== "shared-agents-accounts" && !slug.startsWith("memory-") && !slug.startsWith("cloud-agents-") && slug !== "tool-servers-own" && slug !== "api-keys-for-chats" && slug !== "thread-changes" && slug !== "files-all").map(([slug, title]) => `- [${title}](reference/${slug}.md)`).join("\n");
const text = `---
title: Chat API reference
---

# Chat API reference

${NOTE}

The chat API is ${all.length} procedures ([ADR 0125](../architecture/09-architecture-decisions.md)). [\`chat.cstack\`](../../orchestrator/schema/chat.cstack) and \`public.cstack\` hold types; [\`orch-rpc\`](../../orchestrator/crates/rpc/README.md) serves them. [How a call works](reference/how-a-call-works.md).

${list}
`;

const tooLong = [["reference.md", text], ...[...out].map(([n, b]) => [`reference/${n}`, b])].filter(([, body]) => body.length > PAGE_LIMIT);
if (tooLong.length) throw new Error(`over ${PAGE_LIMIT} characters (400 tokens): ${tooLong.map(([n, b]) => `docs/api/${n} (${b.length})`).join(", ")}; split the topic in TOPICS in generate-api-reference.mjs`);
const pages = new Map([[page, text], ...[...out].map(([n, b]) => [resolve(folder, n), b])]);

if (process.argv.includes("--check")) {
  const wrong = [...pages].filter(([file, body]) => {
    try {
      return readFileSync(file, "utf8") !== body;
    } catch {
      return true;
    }
  });
  let stale = [];
  try {
    stale = readdirSync(folder).filter((f) => f.endsWith(".md") && !out.has(f));
  } catch {
    // no folder yet: reported above
  }
  if (wrong.length || stale.length) {
    console.error("docs/api/reference.md or docs/api/reference/ is not what orchestrator/schema gives: run `node docs/generate-api-reference.mjs` and commit the result");
    process.exit(1);
  }
  console.log(`docs/api/reference.md and ${out.size} pages in docs/api/reference/ match the schemas (${all.length} procedures)`);
} else {
  mkdirSync(folder, { recursive: true });
  for (const f of readdirSync(folder)) if (f.endsWith(".md") && !out.has(f)) unlinkSync(resolve(folder, f));
  for (const [file, body] of pages) writeFileSync(file, body);
  console.log(`wrote docs/api/reference.md and ${out.size} pages in docs/api/reference/ (${all.length} procedures)`);
}
