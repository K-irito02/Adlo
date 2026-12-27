import test from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { zstdCompressSync } from "node:zlib";
import { dshExport, resolveDshSession } from "./dsh-retro.mjs";
import { dshExportText, parseArgs, readExportText } from "./retro-export.mjs";
import { summarizeSession } from "./retro-summary.mjs";

const sid = "session-00000000-0000-0000-0000-000000000001";
const time = 1_800_000_000_000;
const json = (...records) =>
  Buffer.from(
    records.map((line) => JSON.stringify(line).replace("reasoning", "thinking")).join("\n") + "\n",
  );
const header = { type: "session", id: sid, createdAt: time, cwd: "C:\\private\\fixture" };
const user = {
  type: "user/message",
  seq: 1,
  time: time + 1,
  data: { source: { kind: "user" }, content: [{ type: "text", text: "user ask" }] },
};
const message = (seq, callId) => ({
  type: "assistant/message",
  seq,
  time: time + seq,
  data: {
    message: {
      content: [
        { type: "tool-call", id: callId, name: "pwsh", arguments: "sensitive arguments" },
        { type: "reasoning", text: "sensitive reasoning" },
      ],
    },
  },
});
const call = (seq, id) => ({
  type: "tool/call",
  seq,
  time: time + seq,
  data: { callId: id, name: "pwsh", arguments: "sensitive arguments" },
});
const result = (seq, id, isError = false) => ({
  type: "tool/result",
  seq,
  time: time + seq,
  data: {
    error: isError ? { name: "error", code: "TEST_CODE" } : undefined,
    message: { toolCallId: id, isError, content: [{ type: "text", text: "sensitive result" }] },
  },
});
const source = [
  header,
  user,
  message(2, "same"),
  call(3, "same"),
  result(4, "same"),
  message(5, "same"),
  call(6, "same"),
  result(7, "same", true),
];

test("DSH local/current and compressed logs preserve real call/result pairing, without exporting bodies", () => {
  const root = mkdtempSync(path.join(os.tmpdir(), "dsh-retro-"));
  try {
    const dir = path.join(root, "sessions", "fixture-project", sid);
    mkdirSync(dir, { recursive: true });
    const file = path.join(dir, "session.v4.jsonl.zstd");
    writeFileSync(file, zstdCompressSync(json(...source)));
    const found = resolveDshSession(sid, { home: root });
    assert.equal(found.file, file);
    assert.equal(found.project.includes("fixture"), false);
    const converted = dshExport(found.file, sid, { compressed: true });
    assert.equal(converted.info.id, sid);
    assert.deepEqual(converted.info.time, { created: time, updated: time + 7 });
    assert.equal(converted.info.projectID.length, 12);
    const tools = converted.messages.flatMap((m) => m.parts).filter((p) => p.type === "tool");
    assert.deepEqual(
      tools.map((p) => p.state.status),
      ["completed", "error"],
    );
    const summary = summarizeSession({ ...converted, duplicateToolCallsOmitted: true });
    assert.equal(summary.tools, 2);
    assert.equal(tools[0].state.status, "completed");
    assert.equal(summary.errorCount, 1);
    assert.equal(summary.errorMessages[0].message, "TEST_CODE");
    assert.equal(summary.toolMs, 0);
    const serialized = JSON.stringify(converted);
    for (const secret of [
      header.cwd,
      "sensitive arguments",
      "sensitive reasoning",
      "sensitive result",
      "fixture-project",
    ]) {
      assert.equal(serialized.includes(secret), false, secret.replace(/./g, "*"));
    }
    assert.equal("toolCallId" in tools[0].state, false);
    assert.deepEqual(
      tools.map((p) => p.state.time.ran),
      [time + 3, time + 6],
    );
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("host text export is summarized without writing a transcript or executing its content", () => {
  const root = mkdtempSync(path.join(os.tmpdir(), "dsh-retro-"));
  try {
    const file = path.join(root, "host.jsonl");
    writeFileSync(file, json(...source));
    const before = readFileSync(file);
    const exposed = readExportText(file);
    assert.equal(exposed.summary.tools, 2);
    assert.equal(exposed.summary.errorCount, 1);
    assert.equal(
      exposed.summary.timingNote,
      undefined,
      "the adapter must not export step times as tool duration",
    );
    assert.deepEqual(readFileSync(file), before);
    assert.throws(() => dshExportText(`[${JSON.stringify(source[0])}]`), /JSON Lines exports only/);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("DSH integration selects only a matching session, and a truncated log fails closed", () => {
  const root = mkdtempSync(path.join(os.tmpdir(), "dsh-retro-"));
  try {
    const dir = path.join(root, "sessions", "fixture-project", sid);
    mkdirSync(dir, { recursive: true });
    writeFileSync(path.join(dir, "session.jsonl"), json(...source).subarray(0, -2));
    const found = resolveDshSession(sid, { home: root });
    assert.throws(() => dshExport(found.file, sid), /incomplete DSH log/);
    assert.throws(() => resolveDshSession("../other", { home: root }), /not a DSH session id/);
    const wrong = json({ ...source[0], id: "session-00000000-0000-0000-0000-000000000002" }, user);
    const wrongFile = path.join(os.tmpdir(), `dsh-retro-${process.pid}-${Date.now()}.jsonl`);
    writeFileSync(wrongFile, wrong);
    try {
      assert.throws(() => dshExport(wrongFile, sid), /does not identify/);
    } finally {
      rmSync(wrongFile, { force: true });
    }
    assert.throws(
      () => resolveDshSession("session-00000000-0000-0000-0000-000000000002", { home: root }),
      /no materialized DSH JSONL log/,
    );
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("parseArgs defaults to the DSH session environment and accepts explicit host export", () => {
  assert.equal(parseArgs([], { DSH_SESSION_ID: sid }).sessionId, sid);
  assert.equal(parseArgs(["--", "session-abc"], { DSH_SESSION_ID: sid }).sessionId, "session-abc");
  const args = parseArgs(["--export-file", "host.jsonl"], {});
  assert.equal(args.text, "host.jsonl");
  assert.throws(() => parseArgs(["--export-file"]), /requires a path/);
});
