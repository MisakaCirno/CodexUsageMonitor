import { mkdir, readFile, writeFile } from "node:fs/promises";
import { homedir } from "node:os";
import path from "node:path";

const CHATGPT_ORIGIN = "https://chatgpt.com";
const OUTPUT_DIR = path.resolve("docs/request-analysis/probe-results");
const MAX_SHAPE_DEPTH = 5;
const MAX_ARRAY_ITEMS = 2;
const MAX_OBJECT_KEYS = 80;

const endpoints = [
  {
    key: "wham_usage",
    method: "GET",
    path: "/backend-api/wham/usage",
    source: "active",
    description: "Usage quota, credits, plan and rate-limit state."
  },
  {
    key: "daily_workspace_usage",
    method: "GET",
    path: "/backend-api/wham/analytics/daily-workspace-usage-counts",
    source: "browser-observed",
    description: "Daily workspace usage analytics."
  },
  {
    key: "daily_token_breakdown",
    method: "GET",
    path: "/backend-api/wham/usage/daily-token-usage-breakdown",
    source: "catalog-reference",
    description: "Daily token usage breakdown."
  },
  {
    key: "credit_usage_events",
    method: "GET",
    path: "/backend-api/wham/usage/credit-usage-events",
    source: "catalog-reference",
    description: "Credit usage event list."
  },
  {
    key: "daily_code_review_metrics",
    method: "GET",
    path: "/backend-api/wham/analytics/daily-code-review-metrics",
    source: "browser-observed",
    description: "Daily code review usage metrics."
  },
  {
    key: "daily_plugin_usage_metrics",
    method: "GET",
    path: "/backend-api/wham/analytics/daily-plugin-usage-metrics",
    source: "browser-observed",
    description: "Daily plugin usage metrics."
  },
  {
    key: "daily_skill_usage_metrics",
    method: "GET",
    path: "/backend-api/wham/analytics/daily-skill-usage-metrics",
    source: "browser-observed",
    description: "Daily skill usage metrics."
  },
  {
    key: "settings_user",
    method: "GET",
    path: "/backend-api/wham/settings/user",
    source: "catalog-reference",
    description: "WHAM user settings."
  },
  {
    key: "tasks_list",
    method: "GET",
    path: "/backend-api/wham/tasks/list",
    source: "catalog-reference",
    description: "WHAM task list."
  },
  {
    key: "codex_models",
    method: "GET",
    path: "/backend-api/codex/models",
    query: {
      client_version: "0.1.0"
    },
    headers: {
      originator: "codex-usage-monitor"
    },
    source: "model-catalog-reference",
    description: "Codex model catalog available for the account."
  }
];

await main();

async function main() {
  await mkdir(OUTPUT_DIR, { recursive: true });
  const auth = await readCodexAuth();
  const headers = buildHeaders(auth);
  const startedAt = Date.now();
  const results = [];

  for (const endpoint of endpoints) {
    results.push(await probeEndpoint(endpoint, headers));
  }

  const output = {
    schemaVersion: 1,
    generatedAt: new Date().toISOString(),
    auth: {
      path: auth.path,
      authMode: auth.authMode ?? null,
      hasAccessToken: Boolean(auth.accessToken),
      hasAccountId: Boolean(auth.accountId),
      lastRefresh: auth.lastRefresh ?? null
    },
    elapsedMs: Date.now() - startedAt,
    endpoints: results
  };

  await writeFile(
    path.join(OUTPUT_DIR, "latest-summary.json"),
    `${JSON.stringify(output, null, 2)}\n`,
    "utf8"
  );

  for (const result of results) {
    await writeFile(
      path.join(OUTPUT_DIR, `${result.key}.shape.json`),
      `${JSON.stringify(result, null, 2)}\n`,
      "utf8"
    );
  }

  printSummary(results);
}

async function readCodexAuth() {
  const authPath = process.env.CODEX_AUTH_PATH
    ? path.resolve(process.env.CODEX_AUTH_PATH)
    : path.join(process.env.CODEX_HOME || path.join(homedir(), ".codex"), "auth.json");
  const raw = await readFile(authPath, "utf8");
  const parsed = JSON.parse(raw);
  const accessToken = parsed?.tokens?.access_token;

  if (parsed?.auth_mode !== "chatgpt") {
    throw new Error(`Codex auth mode is ${JSON.stringify(parsed?.auth_mode)}, expected "chatgpt".`);
  }
  if (!accessToken) {
    throw new Error(`Codex OAuth access token was not found in ${authPath}.`);
  }

  return {
    path: authPath,
    authMode: parsed.auth_mode,
    accessToken,
    accountId: parsed?.tokens?.account_id || "",
    lastRefresh: parsed?.last_refresh || ""
  };
}

function buildHeaders(auth) {
  const headers = {
    "Accept": "application/json",
    "Authorization": `Bearer ${auth.accessToken}`,
    "User-Agent": "codex-cli"
  };
  if (auth.accountId) {
    headers["ChatGPT-Account-Id"] = auth.accountId;
  }
  return headers;
}

async function probeEndpoint(endpoint, headers) {
  const url = buildUrl(endpoint);
  const startedAt = Date.now();
  const base = {
    key: endpoint.key,
    method: endpoint.method,
    url,
    path: endpoint.path,
    source: endpoint.source,
    description: endpoint.description
  };

  try {
    const response = await fetch(url, {
      method: endpoint.method,
      headers: {
        ...headers,
        ...(endpoint.headers || {})
      },
      redirect: "manual"
    });
    const contentType = response.headers.get("content-type") || "";
    const text = await response.text();
    const json = parseJson(text);

    return {
      ...base,
      ok: response.ok,
      status: response.status,
      statusText: response.statusText,
      contentType,
      responseBytes: Buffer.byteLength(text, "utf8"),
      durationMs: Date.now() - startedAt,
      jsonKind: json.kind,
      topLevelKeys: getTopLevelKeys(json.value),
      shape: json.ok ? summarizeJson(json.value) : null,
      parseError: json.ok ? null : json.error
    };
  } catch (error) {
    return {
      ...base,
      ok: false,
      status: null,
      statusText: "",
      contentType: "",
      responseBytes: null,
      durationMs: Date.now() - startedAt,
      jsonKind: "",
      topLevelKeys: [],
      shape: null,
      parseError: null,
      error: error instanceof Error ? error.message : String(error)
    };
  }
}

function buildUrl(endpoint) {
  const url = new URL(`${CHATGPT_ORIGIN}${endpoint.path}`);
  for (const [key, value] of Object.entries(endpoint.query || {})) {
    url.searchParams.set(key, value);
  }
  return url.toString();
}

function parseJson(text) {
  if (!text) return { ok: false, kind: "empty", value: null, error: "empty response body" };
  try {
    const value = JSON.parse(text);
    return { ok: true, kind: jsonKind(value), value, error: null };
  } catch (error) {
    return {
      ok: false,
      kind: "non_json",
      value: null,
      error: error instanceof Error ? error.message : String(error)
    };
  }
}

function getTopLevelKeys(value) {
  if (!value || Array.isArray(value) || typeof value !== "object") return [];
  return Object.keys(value);
}

function summarizeJson(value, depth = 0) {
  if (depth >= MAX_SHAPE_DEPTH) return typeName(value);

  if (Array.isArray(value)) {
    return {
      type: "array",
      length: value.length,
      items: value.slice(0, MAX_ARRAY_ITEMS).map((item) => summarizeJson(item, depth + 1))
    };
  }

  if (value && typeof value === "object") {
    const entries = Object.entries(value).slice(0, MAX_OBJECT_KEYS);
    const shape = {};
    for (const [key, child] of entries) {
      shape[key] = summarizeJson(child, depth + 1);
    }
    return {
      type: "object",
      keyCount: Object.keys(value).length,
      keys: shape
    };
  }

  return { type: typeName(value) };
}

function typeName(value) {
  if (value === null) return "null";
  if (Array.isArray(value)) return "array";
  return typeof value;
}

function jsonKind(value) {
  if (Array.isArray(value)) return "array";
  if (value === null) return "null";
  return typeof value;
}

function printSummary(results) {
  for (const result of results) {
    const keys = result.topLevelKeys?.length ? result.topLevelKeys.join(",") : "-";
    console.log(
      `${result.status ?? "ERR"} ${result.key} ${result.path} bytes=${result.responseBytes ?? "-"} keys=${keys}`
    );
  }
}
