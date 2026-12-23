"use client";

import { useCan, useOne } from "@refinedev/core";
import { LoadingStatus } from "@/components/inline-status";
import { PERMISSION_AGENTS_READ, type PlatformError } from "@/lib/platform/client";
import type { Info } from "@/lib/platform/types";
import { NoAccess, PlatformProblem } from "../components/platform-problem";
import { safeUrl } from "../lib/kinds";

type Members = Record<string, unknown>;
const record = (v: unknown): Members => (typeof v === "object" && v !== null ? (v as Members) : {});
const items = (v: unknown): unknown[] => (Array.isArray(v) ? v : []);
const names = (v: unknown) => Object.keys(record(v));

/** A Secret as the API names it: never a value. */
const secret = (ref: unknown) => {
  const { name, key } = record(ref);
  return typeof name === "string" ? `Secret ${name}, key ${String(key)}` : "";
};

/** Where a new agent's run ledger lives: exactly one of four. */
function ledger(store: unknown): string {
  const { cnpg, secretRef, sharedPostgres, cnpgRef } = record(store);
  if (cnpg) {
    const { instances, storage } = record(cnpg);
    return `A database cluster per agent: ${String(instances)} instance(s), ${String(record(storage).size)} each`;
  }
  if (secretRef)
    return `A Secret per agent: ${String(record(secretRef).name)}, key ${String(record(secretRef).key)}`;
  if (sharedPostgres) return "A database of its own on the shared cluster";
  if (cnpgRef) return `A database on the cluster ${String(record(cnpgRef).cluster)}`;
  return "";
}

function registries(allowed: unknown): string[] {
  if (!Array.isArray(allowed)) return ["Any registry, with a tag or a digest"];
  return allowed.length ? (allowed as string[]) : ["None: no agent may name its own image"];
}

/** The groups of the page. Of an address only `safeUrl` is drawn; of a variable and a file only the name. */
function sections(info: Info): [string, [string, string[]][]][] {
  const { defaults } = info;
  const coder = record(defaults.coder);
  const folder = record(defaults.folder);
  const security = record(defaults.security);
  const mcp = record(coder.githubMcp);
  const author = record(coder.gitAuthor);
  const one = (v: unknown) => (v === undefined || v === null || v === "" ? [] : [String(v)]);
  return [
    [
      "Platform API",
      [
        ["Version", [info.version]],
        ["Namespace", [info.namespace]],
        ["Label that offers a Secret", [info.offerLabel]],
        ["Largest request (bytes)", [String(info.limits?.maxBodyBytes)]],
      ],
    ],
    [
      "What a form may choose",
      [
        ["Reasoning levels", [info.reasoningEfforts.join(", ")]],
        ["Run pod sizes", [info.runPodSizeClasses.join(", ") || "None: no run pods"]],
        ["Highest access tier", one(defaults.maxAccessTier)],
        ["Image registries", registries(defaults.allowedImageRegistries)],
        ["Most agents per owner", one(defaults.maxAgentsPerOwner)],
      ],
    ],
    [
      "What a new agent gets",
      [
        ["Run ledger", one(ledger(defaults.store))],
        ["A2A bearer token", one(secret(defaults.a2aBearer))],
        ["Runs as user", one(security.runAsUser)],
        ["Allowed network peers", [String(items(defaults.allowFrom).length)]],
      ],
    ],
    [
      "Coder agents",
      [
        ["Repository hosts", items(coder.allowedRepoHosts).map((h) => safeUrl(h) ?? "")],
        ["GitHub API", one(safeUrl(coder.githubApiUrl))],
        ["GitHub tool server", one(safeUrl(mcp.host))],
        ["Commit author", one(author.name)],
      ],
    ],
    [
      "Folder agents",
      [
        ["Variables", names(folder.extraEnv)],
        [
          "Variables from Secrets",
          items(folder.secretEnv).map(
            (v) => `${String(record(v).name)} from ${secret(record(v).secretRef)}`,
          ),
        ],
        ["Files", names(folder.files)],
      ],
    ],
  ];
}

function Found({ info }: { info: Info }) {
  return (
    <>
      {sections(info).map(([title, rows]) => {
        const shown = rows.filter(([, values]) => values.length > 0);
        if (shown.length === 0) return null;
        return (
          <section key={title} className="flex flex-col gap-1">
            <h3 className="text-sm font-medium">{title}</h3>
            <dl className="grid grid-cols-1 gap-x-4 gap-y-1 text-sm sm:grid-cols-[12rem_1fr]">
              {shown.map(([term, values]) => (
                <div key={term} className="contents">
                  <dt className="text-muted-foreground max-sm:mt-1">{term}</dt>
                  <dd className="min-w-0">
                    {values.map((value) => (
                      <p key={value} className="break-all">
                        {value}
                      </p>
                    ))}
                  </dd>
                </div>
              ))}
            </dl>
          </section>
        );
      })}
    </>
  );
}

function Read() {
  const { query, result } = useOne<Info & { id: string }, PlatformError>({
    resource: "info",
    id: "deployment",
    errorNotification: false,
  });
  if (query.isPending) return <LoadingStatus>Loading</LoadingStatus>;
  if (query.isError || !result) {
    return <PlatformProblem error={query.error} retry={() => void query.refetch()} />;
  }
  return <Found info={result} />;
}

/** `/admin/deployment`: what `GET /v1/info` says, for a person who may read agents. */
export function Deployment() {
  const access = useCan({ resource: "agents", action: "list" });
  return (
    <section aria-labelledby="admin-deployment" className="flex flex-col gap-4">
      <h2 id="admin-deployment" className="text-sm font-medium">
        Deployment
      </h2>
      {access.isPending ? <LoadingStatus>Loading</LoadingStatus> : null}
      {access.isError ? (
        <PlatformProblem error={access.error} retry={() => void access.refetch()} />
      ) : null}
      {access.data && !access.data.can ? <NoAccess permission={PERMISSION_AGENTS_READ} /> : null}
      {access.data?.can ? <Read /> : null}
    </section>
  );
}
