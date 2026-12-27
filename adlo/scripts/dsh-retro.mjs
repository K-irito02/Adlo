#!/usr/bin/env node
/** Read a materialized DSH JSONL file for retro:export; records are parsed as data, not executed. */
import { createHash } from "node:crypto";
import {
  closeSync,
  constants,
  fstatSync,
  openSync,
  readdirSync,
  readSync,
  statSync,
} from "node:fs";
import os from "node:os";
import path from "node:path";
import process from "node:process";
import { zstdDecompressSync } from "node:zlib";

/** Locate one materialized log; SQLite-only stores and ambiguous ids are refused. */
export function resolveDshSession(
  sessionId,
  {
    home = process.env.DSH_HOME || path.join(os.homedir(), ".dsh"),
    platform = process.platform,
    maxLogBytes = 64 * 1024 * 1024,
  } = {},
) {
  if (!/^session-[a-f0-9-]+$/i.test(sessionId)) throw new Error("not a DSH session id");
  if (platform !== "linux" && typeof zstdDecompressSync !== "function")
    throw new Error("DSH export requires Node built-in zstd support");
  const projectsDir = path.join(home, "sessions");
  const matcher = /^session(?:\.v[1-9]\d*)?\.jsonl(?:\.zstd)?$/;
  let projects;
  try {
    projects = readdirSync(projectsDir, { withFileTypes: true });
  } catch (error) {
    if (error.code !== "ENOENT") throw error;
    throw new Error("no materialized DSH JSONL log; export from the host UI and use --export-file");
  }
  const candidates = projects
    .filter((entry) => entry.isDirectory())
    .map((entry) => ({ project: entry.name, dir: path.join(projectsDir, entry.name, sessionId) }))
    .filter((entry) => {
      try {
        return readdirSync(entry.dir).some((name) => matcher.test(name));
      } catch {
        return false;
      }
    });
  if (candidates.length !== 1)
    throw new Error(
      candidates.length
        ? "session id appears in multiple DSH stores"
        : "no materialized DSH JSONL log; export the current conversation from the host UI and use --export-file",
    );
  const dir = candidates[0].dir;
  // SQLite-only stores do not have a materialized JSONL log; this reader stays read-only.
  const log = readdirSync(dir)
    .filter((name) => matcher.test(name))
    .map((name) => ({ name, version: Number(name.match(/\.v(\d+)/)?.[1] ?? 0) }))
    .sort((a, b) => a.version - b.version)
    .at(-1);
  const file = path.join(dir, log.name);
  const maxBytes = log.name.endsWith(".zstd") ? maxLogBytes * 4 : maxLogBytes;
  if (!statSync(file).isFile() || statSync(file).size > maxBytes)
    throw new Error("DSH log exceeds read budget or is not a file");
  return {
    file,
    compressed: log.name.endsWith(".zstd"),
    project: pathsHash(candidates[0].project),
    platform,
    maxLogBytes,
  };
}

function pathsHash(name) {
  if (!name) return "";
  return createHash("sha256").update(name, "utf8").digest("hex").slice(0, 12);
}

function stableRead(file, compressed, maxLogBytes) {
  for (let attempt = 0; attempt < 3; attempt++) {
    const fd = openSync(file, constants.O_RDONLY);
    try {
      const before = fstatSync(fd, { bigint: true });
      if (!before.isFile() || before.size > BigInt(maxLogBytes))
        throw new Error("DSH log exceeds read budget or is not a file");
      const buf = Buffer.alloc(Number(before.size));
      let off = 0;
      while (off < buf.length) {
        const n = readSync(fd, buf, off, buf.length - off, off);
        if (n === 0) break;
        off += n;
      }
      const after = fstatSync(fd, { bigint: true });
      if (
        off !== buf.length ||
        before.ino !== after.ino ||
        before.dev !== after.dev ||
        before.size !== after.size ||
        before.mtimeNs !== after.mtimeNs ||
        before.ctimeNs !== after.ctimeNs
      )
        continue;
      return compressed
        ? zstdDecompressSync(buf, { maxOutputLength: maxLogBytes })
        : buf.subarray(0, off);
    } finally {
      closeSync(fd);
    }
  }
  throw new Error("DSH log changed while reading; retry export");
}

function safeText(value) {
  if (typeof value !== "string") return "";
  return value
    .replace(/\x1b\[[0-9;?]*[ -/]*[@-~]/g, "")
    .replace(/\u001b\][^\u0007\u001b]*(?:\u0007|\u001b\\)/g, "");
}

function visible(content) {
  if (typeof content === "string") return safeText(content);
  if (!Array.isArray(content)) return "";
  return content
    .map((block) => {
      if (block?.type === "text") return safeText(block.text);
      if (block?.type === "image") return "[image]";
      if (block?.type === "file") return "[file]";
      return "";
    })
    .join("\n");
}

function toolFailure(data, message, name) {
  const exitCodes = [...message.matchAll(/\[exit code: ([1-9]\d*)\]/g)].map((match) =>
    Number(match[1]),
  );
  const flag =
    data.message?.isError === true ||
    data.error != null ||
    (new Set(["pwsh", "shell", "PowerShell", "bash"]).has(name) && exitCodes.length > 0);
  const error =
    data.error?.reason ||
    data.error?.message ||
    data.error?.code ||
    exitCodes.map((code) => `EXIT_CODE_${code}`).join(", ");
  return { flag, error: safeText(String(error || "TOOL_ERROR")) };
}

/** Keep only evidence used by retro:summary; exported parts omit model reasoning, prompts and attachment bytes. */
export function extractDshEvents(log, sessionId, platform = process.platform) {
  if (platform !== "linux" && typeof zstdDecompressSync !== "function")
    throw new Error("DSH export requires Node built-in zstd support");
  const records = [];
  if (log.at(-1) !== 0x0a)
    throw new Error("incomplete DSH log record; a complete log revision is required");
  let offset = 0;
  while (offset < log.length) {
    const end = log.indexOf(0x0a, offset);
    const line = log.subarray(offset, end);
    if (!line.length) throw new Error("unexpected blank DSH record");
    const record = JSON.parse(line.toString("utf8"));
    if (!record || typeof record !== "object" || Array.isArray(record))
      throw new Error("invalid DSH record");
    if (!records.length && (record.type !== "session" || record.id !== sessionId))
      throw new Error("DSH log does not identify the requested session");
    if (records.length) {
      if (!Number.isSafeInteger(record.seq) || !Number.isFinite(record.time))
        throw new Error("DSH event missing sequence or time");
      // DSH evicts old event rows after compaction; a gap does not invalidate remaining committed events.
      const previous = records.at(-1);
      if (previous.type !== "session" && record.seq <= previous.seq)
        throw new Error("DSH event order went backwards");
    }
    records.push(record);
    offset = end + 1;
  }
  if (records.length < 1) throw new Error("empty DSH session log");
  return records;
}

export function normalizeDshEvents(records) {
  const header = records[0];
  const messages = [],
    calls = new Map(),
    executions = [],
    results = new Map();
  const createdAt = Number.isFinite(header.createdAt)
    ? header.createdAt
    : Date.parse(header.createdAt);
  let updated = createdAt;
  if (!Number.isFinite(updated)) throw new Error("DSH header missing creation time");
  for (let i = 1; i < records.length; i++) {
    const e = records[i];
    if (!Number.isFinite(e.time)) throw new Error("DSH event missing timestamp");
    updated = Math.max(updated, e.time);
    if (e.type === "session/end-seed" || e.type === "session/fork") continue;
    const created = e.time;
    if (e.type === "assistant/message") {
      const content = e.data?.message?.content ?? [];
      const parts = [];
      for (const block of content) {
        if (!["tool-call", "tool"].includes(block?.type)) continue;
        const id = String(block.callId ?? block.toolCallId ?? block.id ?? "");
        const name = safeText(block.name ?? block.toolName);
        if (!id || !/^[a-z][a-z0-9_-]*$/i.test(name)) continue;
        const entries = calls.get(id) ?? [];
        calls.set(id, entries);
        // Only assistant rows add calls to this index. Execution rows annotate them.
        const part = { type: "tool", id, name, state: { status: "pending", time: { created } } };
        const entry = { id, name, created, part, execution: false };
        entries.push(entry);
        parts.push(part);
      }
      const text = visible(content);
      if (text) parts.push({ type: "text", text });
      if (parts.length)
        messages.push({
          info: { id: `dsh-${e.seq}`, role: "assistant", time: { created, completed: created } },
          parts,
        });
    } else if (e.type === "tool/call") {
      const id = String(e.data?.callId ?? "");
      const name = safeText(e.data?.name);
      if (id && name) executions.push({ id, name, ran: e.time, seq: e.seq });
    } else if (e.type === "tool/result") {
      const data = e.data ?? {};
      const id = String(data.message?.toolCallId ?? "");
      if (!id) continue;
      const list = results.get(id) ?? [];
      const item = { id, time: e.time, seq: e.seq, data, message: visible(data.message?.content) };
      results.set(id, [...list, item]);
    } else if (e.type === "user/message" && e.data?.source?.kind === "user") {
      const text = visible(e.data?.content);
      if (text)
        messages.push({
          info: { id: `dsh-${e.seq}`, role: "user", time: { created } },
          parts: [{ type: "text", text }],
        });
    }
  }
  // Assistant declarations create calls. Execution and result rows can be
  // written later and out of order, so annotate one compatible declaration;
  // ambiguous or missing observations stay unpaired instead of attaching to
  // another tool or to the next invocation that reuses the id.
  for (const [id, entries] of calls) {
    if (!results.has(id)) continue;
    const found = results.get(id);
    const runs = executions.filter((execution) => execution.id === id);
    for (const entry of entries) {
      const result = found.find((item) => {
        if (item.used || item.time < entry.created) return false;
        const waiting = entries.filter((other) => other.created <= item.time && !other.result);
        return waiting.length === 1 && waiting[0] === entry;
      });
      if (!result) continue;
      const run = runs.find(
        (execution) =>
          execution.name === entry.name &&
          !execution.used &&
          execution.seq < result.seq &&
          !entries.some((other) => other.execution === execution),
      );
      const fail = toolFailure(result.data, result.message, entry.part.name);
      const ran = run?.ran;
      if (run) {
        run.used = entry;
        entry.ran = ran;
      }
      entry.result = result;
      const time = {
        created: entry.created,
        ...(Number.isFinite(ran) ? { ran } : {}),
        completed: result.time,
      };
      entry.part.state = {
        status: fail.flag ? "error" : "completed",
        time,
        ...(fail.flag ? { error: fail.error } : {}),
      };
      result.used = entry;
    }
  }
  for (const execution of executions) {
    if (execution.used) continue;
    messages.push({
      info: {
        id: `dsh-${execution.seq}`,
        role: "tool",
        time: { created: execution.ran, completed: execution.ran },
      },
      parts: [
        {
          type: "tool",
          name: "unpaired",
          state: {
            status: "error",
            error: `UNPAIRED_${execution.name}`,
            time: { created: execution.ran, completed: execution.ran },
          },
        },
      ],
    });
  }
  for (const result of [...results.values()].flat()) {
    if (result.used) continue;
    const fail = toolFailure(result.data, result.message, "");
    if (fail.flag)
      messages.push({
        info: {
          id: `dsh-${result.seq}`,
          role: "tool",
          time: { created: result.time, completed: result.time },
        },
        parts: [
          {
            type: "tool",
            name: "unpaired",
            state: {
              status: "error",
              error: fail.error,
              time: { created: result.time, completed: result.time },
            },
          },
        ],
      });
  }
  return {
    info: {
      id: header.id,
      time: { created: createdAt, updated },
      projectID: pathsHash(header.cwd),
    },
    messages,
  };
}

/** Drop message bodies and raw identifiers before writing a temporary summary. */
export function stripDshExport(full, { rawBodies = false } = {}) {
  const time = full.session?.time ?? {};
  const common = {
    ref: "dsh-sanitized",
    format: "retro-sanitized-v1",
    segmentStart: full.segmentStart ?? null,
    session: {
      id: full.session?.id ?? "",
      time: { created: time.created ?? 0, updated: time.updated ?? 0 },
      projectID: full.session?.projectID ?? "",
    },
  };
  const metadata = {
    ...common,
    userTimes: full.userTimes ?? [],
    messagesRedacted: true,
    messages: full.messagesRedacted
      ? (full.messages ?? 0)
      : typeof full.messages === "number"
        ? full.messages
        : (full.messages?.length ?? 0),
    tools: full.tools ?? 0,
    toolsEstimated: true,
    byType: full.byType ?? {},
    byName: full.byName ?? {},
    byStatus: full.byStatus ?? {},
    toolMs: null,
    toolMinutes: null,
    consecutiveSameName: full.consecutiveSameName ?? 0,

    shellOver60s: null,
    shellOver120s: null,
    errorCount: full.errorCount ?? 0,
    errorsByTool: full.errorsByTool ?? {},
    errors: (full.errors ?? []).map(({ name, created }) => ({ name, created })),
    errorsTruncated: full.errorsTruncated ?? false,
    errorMessages: full.errorMessages ?? [],
    errorMessagesTruncated: full.errorMessagesTruncated ?? false,
    repeats: (full.repeats ?? []).map(({ name, count, start }) => ({ name, count, start })),
    tokenPeaks: [],
    slowest: [],
    codegraphCalls: full.codegraphCalls ?? 0,
    shellCommands: [],
    shellCalls: full.shellCalls ?? 0,
    shellMatch:
      full.shellMatch?.mode === "none" || !full.shellMatch
        ? {
            mode: (full.shellCalls ?? 0) ? "window-only" : "none",
            matched: 0,
            candidates: 0,
            toleranceMs: null,
          }
        : {
            ...full.shellMatch,
            mode:
              full.shellMatch.mode === "session-shell-call-times"
                ? "window-only"
                : full.shellMatch.mode,
            matched: 0,
            candidates: 0,
            toleranceMs: full.shellMatch.toleranceMs ?? 1000,
          },
    timingNote:
      "DSH timing uses recorded call/result events, not step duration. Message bodies, raw ids and unmatched-call identities are omitted.",
  };
  return {
    ...metadata,
    messages: rawBodies ? [{ info: { id: "", role: "redacted", time: {} }, parts: [] }] : [],
  };
}

/** Convert one DSH log to the export shape, using paired call/result timestamps for shell windows. */
export function dshExport(
  file,
  sessionId,
  { compressed = false, maxLogBytes = 64 * 1024 * 1024, platform = process.platform } = {},
) {
  const raw = stableRead(file, compressed, maxLogBytes);
  return normalizeDshEvents(extractDshEvents(raw, sessionId, platform));
}
