import { spawn } from "node:child_process";
import { mkdir, writeFile } from "node:fs/promises";
import path from "node:path";
import readline from "node:readline";

const OUTPUT_DIR = path.resolve("docs/request-analysis/probe-results");
const OUTPUT_PATH = path.join(OUTPUT_DIR, "app-server.latest-summary.json");
const CODEX_EXECUTABLE = process.env.CODEX_USAGE_MONITOR_CODEX_EXECUTABLE || "codex";
const REQUEST_TIMEOUT_MS = 10_000;
const MAX_SHAPE_DEPTH = 5;
const MAX_ARRAY_ITEMS = 2;
const MAX_OBJECT_KEYS = 80;

const probes = [
  { method: "account/read", params: { refreshToken: false } },
  { method: "account/rateLimits/read" },
  { method: "account/usage/read" },
  { method: "model/list", params: { limit: 20, includeHidden: false } }
];

await main();

async function main() {
  await mkdir(OUTPUT_DIR, { recursive: true });
  const startedAt = Date.now();
  let client;
  let initialization = null;
  const methods = [];
  let fatalError = null;

  try {
    client = createClient();
    initialization = await client.initialize();
    for (const probe of probes) {
      methods.push(
        await client.probe(
          probe.method,
          probe.params,
          probe.timeoutMs ?? REQUEST_TIMEOUT_MS
        )
      );
    }
  } catch (error) {
    fatalError = classifyFailure(error);
  } finally {
    await client?.close();
  }

  const output = {
    schemaVersion: 1,
    generatedAt: new Date().toISOString(),
    protocol: "app-server-stdio-jsonl",
    executable: path.basename(CODEX_EXECUTABLE),
    elapsedMs: Date.now() - startedAt,
    initialization,
    methods,
    process: client?.processSummary() ?? null,
    fatalError
  };
  await writeFile(OUTPUT_PATH, `${JSON.stringify(output, null, 2)}\n`, "utf8");
  printSummary(output);

  if (fatalError) {
    process.exitCode = 1;
  }
}

function createClient() {
  const child = spawn(CODEX_EXECUTABLE, ["app-server"], {
    env: process.env,
    stdio: ["pipe", "pipe", "pipe"],
    windowsHide: true
  });
  const lines = readline.createInterface({ input: child.stdout });
  const pending = new Map();
  const notificationCounts = new Map();
  let nextId = 1;
  let stderrBytes = 0;
  let exitCode = null;
  let exitSignal = null;
  let closed = false;
  let spawnError = null;

  child.stderr.on("data", (chunk) => {
    stderrBytes += Buffer.byteLength(chunk);
  });
  child.on("error", (error) => {
    spawnError = error;
    rejectPending({ kind: "spawn_error", code: error?.code ?? null });
  });
  child.on("exit", (code, signal) => {
    exitCode = code;
    exitSignal = signal;
    rejectPending({ kind: "process_exit", code, signal });
  });
  lines.on("line", (line) => {
    let message;
    try {
      message = JSON.parse(line);
    } catch {
      return;
    }

    if (message && Object.hasOwn(message, "id") && !Object.hasOwn(message, "method")) {
      const entry = pending.get(message.id);
      if (!entry) return;
      pending.delete(message.id);
      clearTimeout(entry.timer);
      entry.resolve(message);
      return;
    }

    if (typeof message?.method === "string") {
      notificationCounts.set(message.method, (notificationCounts.get(message.method) || 0) + 1);
    }
  });

  function send(message) {
    if (spawnError) throw { kind: "spawn_error", code: spawnError?.code ?? null };
    if (!child.stdin.writable) throw { kind: "process_unavailable" };
    child.stdin.write(`${JSON.stringify(message)}\n`);
  }

  function request(method, params, timeoutMs) {
    const id = nextId++;
    const message = { method, id };
    if (params !== undefined) message.params = params;

    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        pending.delete(id);
        reject({ kind: "timeout", method, timeoutMs });
      }, timeoutMs);
      pending.set(id, { resolve, reject, timer });
      try {
        send(message);
      } catch (error) {
        clearTimeout(timer);
        pending.delete(id);
        reject(error);
      }
    });
  }

  function rejectPending(error) {
    for (const entry of pending.values()) {
      clearTimeout(entry.timer);
      entry.reject(error);
    }
    pending.clear();
  }

  return {
    async initialize() {
      const startedAt = Date.now();
      const response = await request(
        "initialize",
        {
          clientInfo: {
            name: "codex_usage_monitor_probe",
            title: "Codex Usage Monitor Probe",
            version: "0.1.0"
          }
        },
        REQUEST_TIMEOUT_MS
      );
      if (response.error) throw rpcFailure(response.error);
      send({ method: "initialized", params: {} });
      return summarizeResponse("initialize", response, Date.now() - startedAt);
    },

    async probe(method, params, timeoutMs) {
      const startedAt = Date.now();
      try {
        const response = await request(method, params, timeoutMs);
        return summarizeResponse(method, response, Date.now() - startedAt);
      } catch (error) {
        return {
          method,
          ok: false,
          durationMs: Date.now() - startedAt,
          ...classifyFailure(error)
        };
      }
    },

    processSummary() {
      return {
        pidAvailable: Number.isInteger(child.pid),
        exitCode,
        exitSignal,
        stderrBytes,
        notificationCounts: Object.fromEntries(
          [...notificationCounts.entries()].sort(([left], [right]) => left.localeCompare(right))
        )
      };
    },

    async close() {
      if (closed) return;
      closed = true;
      lines.close();
      rejectPending({ kind: "client_closed" });
      if (child.exitCode === null && child.signalCode === null) {
        child.kill();
        await Promise.race([
          new Promise((resolve) => child.once("exit", resolve)),
          new Promise((resolve) => setTimeout(resolve, 1_000))
        ]);
      }
    }
  };
}

function summarizeResponse(method, response, durationMs) {
  if (response?.error) {
    return {
      method,
      ok: false,
      durationMs,
      failureKind: "rpc_error",
      rpcErrorCode: response.error?.code ?? null
    };
  }

  const result = response?.result;
  return {
    method,
    ok: Object.hasOwn(response || {}, "result"),
    durationMs,
    resultKind: jsonKind(result),
    resultTopLevelKeys: getTopLevelKeys(result),
    resultShape: summarizeJson(result)
  };
}

function rpcFailure(error) {
  return {
    kind: "rpc_error",
    rpcErrorCode: error?.code ?? null
  };
}

function classifyFailure(error) {
  const kind = typeof error?.kind === "string" ? error.kind : "unknown_error";
  const classified = { failureKind: kind };
  if (error?.code !== undefined) classified.errorCode = String(error.code);
  if (error?.signal !== undefined) classified.exitSignal = String(error.signal);
  if (error?.timeoutMs !== undefined) classified.timeoutMs = Number(error.timeoutMs);
  if (error?.rpcErrorCode !== undefined) classified.rpcErrorCode = error.rpcErrorCode;
  return classified;
}

function getTopLevelKeys(value) {
  if (!value || Array.isArray(value) || typeof value !== "object") return [];
  return Object.keys(value).sort();
}

function summarizeJson(value, depth = 0) {
  if (depth >= MAX_SHAPE_DEPTH) return { type: typeName(value) };

  if (Array.isArray(value)) {
    return {
      type: "array",
      length: value.length,
      items: value.slice(0, MAX_ARRAY_ITEMS).map((item) => summarizeJson(item, depth + 1))
    };
  }

  if (value && typeof value === "object") {
    const shape = {};
    for (const [key, child] of Object.entries(value).slice(0, MAX_OBJECT_KEYS)) {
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

function printSummary(output) {
  const init = output.initialization?.ok ? "ok" : "failed";
  console.log(`app-server initialize=${init} elapsed=${output.elapsedMs}ms`);
  for (const method of output.methods) {
    const keys = method.resultTopLevelKeys?.length
      ? method.resultTopLevelKeys.join(",")
      : "-";
    console.log(
      `${method.ok ? "OK" : "ERR"} ${method.method} ${method.durationMs}ms keys=${keys}`
    );
  }
  if (output.fatalError) {
    console.error(`app-server probe failed: ${output.fatalError.failureKind}`);
  }
  console.log(`shape-only output: ${OUTPUT_PATH}`);
}
