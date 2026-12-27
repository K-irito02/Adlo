#!/usr/bin/env node
/** Read a materialized DSH JSONL file for retro:export; records are parsed as data, not executed. */
import { createHash } from "node:crypto";
import { closeSync, constants, fstatSync, openSync, readdirSync, readSync } from "node:fs";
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
  const candidates = readdirSync(projectsDir, { withFileTypes: true })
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
    .sort((a, b) => Number(a.match(/\.v(\d+)/)?.[1] ?? 0) - Number(b.match(/\.v(\d+)/)?.[1] ?? 0))
    .at(-1);
  return {
    file: path.join(dir, log),
    compressed: log.endsWith(".zstd"),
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
    toolResults = new Map();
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
        if (block?.type !== "tool-call") continue;
        const id = String(block.callId ?? block.toolCallId ?? block.id ?? "");
        const name = safeText(block.name ?? block.toolName);
        if (!id || !/^[a-z][a-z0-9_-]*$/i.test(name)) continue;
        const part = { type: "tool", id, name, state: { status: "pending", time: { created } } };
        parts.push(part);
        // A provider's call id can repeat in another turn or after a restart.
        const previous = calls.get(id);
        if (previous && name !== previous.at(-1).name) previous.at(-1).closed = true;
        (previous ?? calls.set(id, []).get(id)).push({
          part,
          created,
          time: {},
          name,
          closed: false,
        });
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
      const call = calls
        .get(id)
        ?.findLast((entry) => !entry.closed && !entry.time.completed && entry.name === name);
      if (call) call.time = { ran: e.time };
    } else if (e.type === "tool/result") {
      const data = e.data ?? {};
      const id = String(data.message?.toolCallId ?? "");
      const isError = data.message?.isError === true || data.error != null;
      const failure = data.error?.reason || data.error?.message || data.error?.code || "";
      const call = calls.get(id)?.findLast((entry) => !entry.closed && !entry.time.completed);
      if (call) {
        const { ran } = call.time;
        call.time = { ...(ran !== undefined ? { ran } : {}), completed: e.time };
        call.part.state = {
          status: isError ? "error" : "completed",
          time: { created: call.created, ...call.time },
          ...(isError ? { error: safeText(String(failure)) } : {}),
        };
      } else {
        toolResults.set(id, { isError, error: safeText(String(failure)), completed: e.time });
      }
      if (isError)
        messages.push({
          info: { id: `dsh-${e.seq}`, role: "tool", time: { created, completed: created } },
          parts: [{ type: "tool-result", toolCallId: id, isError: true }],
        });
    } else if (e.type === "user/message" && e.data?.source?.kind === "user") {
      const text = visible(e.data?.content);
      if (text)
        messages.push({
          info: { id: `dsh-${e.seq}`, role: "user", time: { created } },
          parts: [{ type: "text", text }],
        });
    }
  }
  // Results can finalize an already emitted assistant message after the fact.
  for (const [id, entries] of calls) {
    const result = toolResults.get(id);
    if (!result) continue;
    const completed = entries.filter((entry) => entry.time.completed);
    if (!result.isError && completed.length >= 2) completed.at(-1).part.duplicate = true;
    const call = entries.findLast((entry) => !entry.time.completed);
    if (!call) continue;
    call.time = {
      ...(call.time.ran !== undefined ? { ran: call.time.ran } : {}),
      completed: result.completed,
    };
    call.part.state = {
      status: result.isError ? "error" : "completed",
      time: { created: call.created, ...call.time },
      ...(result.isError ? { error: result.error } : {}),
    };
    toolResults.delete(id);
  }
  for (const [id, result] of toolResults) {
    if (!result.isError)
      messages.push({
        info: { id: `dsh-orphan-${id}`, role: "tool-result", time: { created: result.completed } },
        parts: [{ type: "tool-result", toolCallId: id, isError: false }],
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
    tools: full.tools ?? 0,
    toolsEstimated: full.toolsEstimated === true,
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
    repeats: full.repeats ?? [],
    tokenPeaks: [],
    slowest: [],
    codegraphCalls: full.codegraphCalls ?? 0,
    shellCommands: full.shellCommands ?? [],
    shellMatch: full.shellMatch ?? { mode: "none", matched: 0, candidates: 0, toleranceMs: null },
    timingNote:
      "DSH step times are not tool duration; durations and slowest are unavailable. Body arrays and raw identifiers are omitted.",
  };
  return {
    ...metadata,
    messages: rawBodies ? [{ info: { id: "", role: "redacted", time: {} }, parts: [] }] : [],
  };
}

/**
 * Convert one DSH log to the existing export shape. Unlike an OpenCode export,
 * there is no durable historical duration in `tool/call`; such tool durations stay unknown (zero).
 */
export function dshExport(
  file,
  sessionId,
  { compressed = false, maxLogBytes = 64 * 1024 * 1024, platform = process.platform } = {},
) {
  const raw = stableRead(file, compressed, maxLogBytes);
  return normalizeDshEvents(extractDshEvents(raw, sessionId, platform));
}
