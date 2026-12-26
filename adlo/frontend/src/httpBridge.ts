/**
 * httpBridge — a `DigitalLifeBridge` implementation that runs every business
 * domain over plain `fetch` against the standalone ad-server HTTP API
 * (`crates/server`). Every business method maps 1:1 to an `IpcResult`-shaped
 * route from `crates/server/src/router.rs`:
 *
 *   - request bodies are JSON objects with **camelCase** field names matching
 *     the frontend contract args (the handlers deserialize `rename_all =
 *     "camelCase"` structs),
 *   - responses are `IpcResult<T>` wire shapes (`{ ok, data }` /
 *     `{ ok: false, error: { code, message } }`),
 *   - a non-2xx response is a server-structured error and is passed through;
 *     a non-2xx with an unparseable body degrades to `HTTP__ERROR`, and a
 *     network failure to `NETWORK_ERROR`.
 *
 * System (shell) domains — `window`, `app` (health/diagnostics only; `getInfo` /
 * `updatePreferences` are real `/app/*` routes), `browser`, `pty`, `reserved`,
 * and the four `subscribe*` streams — have no fetch routes:
 * they are typed fallbacks here. The Tauri shell (`tauri-bridge`) and browser
 * preview (`preview-bridge`) override them with their real implementations.
 * The `subscribe*` streams run over the ad-server SSE `/event` endpoint
 * (`EventSource`): `subscribeModelStream` maps `message.part.delta` /
 * `message.updated`, `subscribeRunActivity` maps tool-part run phases,
 * `subscribeTerminalStream` maps bash tool output, and `subscribePtyOutput`
 * reuses the shared `/pty` WebSocket client.
 */
import type { BuiltinPluginEntry, PluginSummary } from './shared/ipc/plugin';
import type {
  AgentRunStatus,
  AppInfo,
  AppPreferencePatch,
  CiStatusSnapshot,
  ClipboardItem,
  FileOutlineItem,
  HealthSnapshot,
  IpcResult,
  ModelTokenUsage,
  RuntimeDiagnosticsSnapshot,
  SystemSnapshot,
  UpdatePreferencesResult,
} from '@adlo/kernel';
import type { DigitalLifeBridge } from './shared/ipc/digital-life';
import { IpcErrorCode } from './shared/ipc/shared';
import type { AppBridge } from './shared/ipc/app';
import type { PtyOutputEvent, PtySessionInfo } from './shared/ipc/pty';
import type { AcpConfig, CodeModeConfig, HttpApiConfig } from './shared/ipc/reserved';
import type {
  DigitalLifeModelStreamEventV1,
  DigitalLifeRunActivityEventV1,
  DigitalLifeTerminalStreamEventV1,
  GitBranchSummary,
  GitSnapshot,
  GitVisBranchGraph,
  GitVisBranchLabelState,
  GitVisCodeEvolution,
  GitVisCommitStats,
  GitVisContributorModules,
  GitVisFileHotspots,
  PatchApplicationResult,
  PatchSet,
  RecentWorkspaceEntry,
  RepoMapNode,
  RetrievalSnapshot,
  WorktreeInfo,
  WorkspaceChangePreview,
  WorkspaceFileChangedEvent,
  WorkspaceFileDocument,
  WorkspaceFilesChangedBatch,
  WorkspaceMediaSource,
  WorkspaceGitBranchChangeResult,
  WorkspaceGitBranchCreateInput,
  WorkspaceGitBranchSwitchInput,
  WorkspaceMeta,
  WorkspaceWorktreeEnsureInput,
  WorkspaceWorktreeEnsureResult,
  WorkspaceWorktreeRemoveInput,
  WorkspaceSearchPage,
  WorkspaceFileNameSearchPage,
  WorkspaceSearchFilter,
  WorkspaceSearchWindow,
  WorkspaceTreePayload,
  WorkspaceTreeChildrenPayload,
} from '@adlo/kernel';
import type { WorkspaceBridge } from './shared/ipc';
import type { SnapshotRecord, RevertResult } from './shared/ipc/snapshot';
import type { ReferenceConfig } from './shared/ipc/reference';
import type {
  DshOpenResult,
  DshVersionCatalog,
  DshVersionStatus,
  DshSourceStatus,
  DshSourceConfig,
  DshTestResult,
  DshRestartResult,
  DshRunningResult,
  DshSettingsSnapshot,
  DshVersionTaskResult,
} from './shared/ipc/dsh';
import type { OpencodeSourceStatus } from './shared/ipc/opencode';
import type { DurableSessionState } from './shared/ipc/durable';
import type { EnvBridge, EnvSourceMode, EnvStatus, WslDetectionResult } from './shared/ipc/env';
import type { ClipboardBridge } from './shared/ipc/clipboard';
import type { TranslateBridge, TranslateStatus } from './shared/ipc/translate';
import type { FileSaveBridge, FileSaveResult } from './shared/ipc/fileSave';
import type { SystemMonitorBridge } from './shared/ipc/system_monitor';
import type {
  StorageApplyResult,
  StorageBridge,
  StorageForeignScan,
  StoragePreflight,
  StorageStatus,
  TreeCacheOptions,
  TreeCacheStats,
} from './shared/ipc/storage';
import {
  createUnsupportedMediaSessionBridge,
  createUnsupportedUpdateBridge,
  UNAVAILABLE_DEFAULT_BROWSER_STATUS,
} from './shared/ipc/unsupported';
import { repoMapEntriesToTree } from './shared/repoMapFromEntries';
import {
  subscribeEventSource,
  SSE_LIVE_ONLY_AFTER,
  type EventSourceFactory,
} from './httpBridge/event-source';
import { createPtyWsClient, type PtyWsClient, type PtyWsClientOptions } from './shared/ipc/pty-ws';
import {
  createWorkspaceEventsClient,
  type WorkspaceEventsClient,
} from './shared/ipc/workspace-events-ws';

/** SSE wire event type (formerly in part-stream/partStoreTypes) */
export type SseWireEvent =
  | { type: 'message.created'; sessionID: string; info: { id: string } & Record<string, unknown> }
  | { type: 'message.updated'; sessionID: string; info: { id: string } & Record<string, unknown> }
  | {
      type: 'message.part.updated';
      sessionID: string;
      messageID: string;
      partID: string;
      part: Record<string, unknown>;
    }
  | {
      type: 'message.part.delta';
      sessionID: string;
      messageID: string;
      partID: string;
      field: string;
      delta: string;
    }
  | { type: 'session.status'; sessionID: string; status: string }
  | {
      type: 'question.asked';
      sessionID: string;
      requestID: string;
      questions: unknown[];
      tool?: unknown;
    }
  | { type: 'question.replied'; sessionID: string; requestID: string; answers: unknown[] };

/** Default ad-server address until the dev-script port injection (Task 9). */
export const DEFAULT_ADL_SERVER_BASE_URL = 'http://127.0.0.1:61234';

/**
 * Resolve the ad-server base URL: `VITE_ADL_SERVER_URL` wins when set,
 * otherwise the default `http://127.0.0.1:61234`. Task 9 replaces the fallback
 * with the port the dev script discovers.
 */
export function resolveAdlServerBaseUrl(): string {
  const fromEnv = (import.meta.env?.VITE_ADL_SERVER_URL as string | undefined)?.trim();
  if (fromEnv && fromEnv.length > 0) {
    return fromEnv.replace(/\/+$/, '');
  }
  return DEFAULT_ADL_SERVER_BASE_URL;
}

interface HttpBridgeOptions {
  baseUrl: string;
  /** Injectable EventSource constructor (defaults to the global one). */
  eventSourceFactory?: EventSourceFactory;
  /** Initial `?after=` resume point (event_log seq) for the `/event` stream. */
  lastEventId?: number;
  /** Options for the reused `/pty` WebSocket client (tests inject `wsFactory`). */
  ptyWsOptions?: PtyWsClientOptions;
  /** Injectable WebSocket constructor for the `/ws/workspace` files-changed client. */
  workspaceEventsWsFactory?: (url: string) => WebSocket;
}

const HTTP_ERROR_CODE = 'HTTP__ERROR';
const NETWORK_ERROR_CODE = 'NETWORK_ERROR';
const NOT_SUPPORTED_CODE = 'NOT_SUPPORTED';

function notSupported<T>(what: string): IpcResult<T> {
  return {
    ok: false,
    error: {
      code: NOT_SUPPORTED_CODE,
      message: `[httpBridge] ${what} is a Tauri shell capability with no ad-server HTTP route; the shell bridge overrides it.`,
    },
  };
}

/**
 * 浏览器模式没有 WebView 注入通道：内容脚本注入与标签页激活切换都只能回
 * `NOT_SUPPORTED`。文案只在这里维护一处，避免各方法各自写一份而漂移。
 */
function notSupportedInjection<T>(): IpcResult<T> {
  return {
    ok: false,
    error: {
      code: NOT_SUPPORTED_CODE,
      message:
        '[httpBridge] browser mode has no WebView injection channel; plugin activation and content-script injection require the desktop app.',
    },
  };
}

/**
 * 探测媒体/办公文件的可寻址来源（事项 7）：HEAD 只取元信息，不传字节。
 *
 * 返回的 `url` 是 Range 流式端点，`<img>/<audio>/<video>` 直接引用；Office/PDF
 * 预览再 `fetch` 成 ArrayBuffer。用 HEAD 而不是直接给 URL，是为了在打开阶段就能把
 * 「文件不存在」与「文件存在但解码失败」分开——前者显示友好错误，后者才给兜底入口。
 */
export async function probeMediaSource(
  endpoint: string,
  workspacePath: string,
  relativePath: string,
): Promise<IpcResult<WorkspaceMediaSource>> {
  const url = new URL(endpoint, typeof window !== 'undefined' ? window.location.origin : undefined);
  url.searchParams.set('workspacePath', workspacePath);
  url.searchParams.set('path', relativePath);
  const href = url.toString();
  try {
    const resp = await fetch(href, { method: 'HEAD' });
    if (resp.status === 404) {
      return {
        ok: false,
        error: { code: IpcErrorCode.NOT_FOUND, message: `file not found: ${relativePath}` },
      };
    }
    if (!resp.ok) {
      return {
        ok: false,
        error: {
          code: IpcErrorCode.IO_ERROR,
          message: `media probe failed (${resp.status}): ${relativePath}`,
        },
      };
    }
    const mime = (resp.headers.get('content-type') ?? 'application/octet-stream')
      .split(';')[0]
      .trim();
    const rawSize = Number(resp.headers.get('content-length') ?? '0');
    const rawMtime = Number(resp.headers.get('x-adl-mtime-ms') ?? '0');
    const lastModifiedAt = Number.isFinite(rawMtime) ? rawMtime : 0;
    // mtime 进查询串：同一路径的外部变更会换 URL，从而让 `<video>/<img>` 重新取帧，
    // 不必依赖元素自身的缓存策略（端点本身是 no-store，但元素不会主动重发）。
    const versioned = new URL(href);
    versioned.searchParams.set('v', String(lastModifiedAt));
    return {
      ok: true,
      data: {
        path: relativePath.replace(/\\/g, '/'),
        mime,
        size: Number.isFinite(rawSize) ? rawSize : 0,
        lastModifiedAt,
        url: versioned.toString(),
      },
    };
  } catch (error) {
    return {
      ok: false,
      error: {
        code: IpcErrorCode.NETWORK_ERROR,
        message: error instanceof Error ? error.message : String(error),
      },
    };
  }
}

/**
 * Perform a JSON fetch against `baseUrl + path` and decode the `IpcResult<T>`
 * wire shape. A non-2xx response from the ad-server is still a structured
 * `IpcResult` error body — it is passed through when parseable.
 */
async function call<T>(
  baseUrl: string,
  path: string,
  init: RequestInit,
  f: typeof fetch = fetch,
): Promise<IpcResult<T>> {
  try {
    const resp = await f(`${baseUrl}${path}`, {
      ...init,
      headers: { 'content-type': 'application/json', ...(init.headers ?? {}) },
    });
    if (!resp.ok) {
      try {
        const json = (await resp.json()) as IpcResult<T>;
        if (json && typeof json === 'object' && 'ok' in json) {
          return json;
        }
      } catch {
        // non-JSON error body — fall through to the generic HTTP error
      }
      return {
        ok: false,
        error: { code: HTTP_ERROR_CODE, message: `HTTP ${resp.status}` },
      };
    }
    return (await resp.json()) as IpcResult<T>;
  } catch (e) {
    const message = e instanceof Error ? e.message : String(e);
    return { ok: false, error: { code: NETWORK_ERROR_CODE, message } };
  }
}

const jsonBody = (body: unknown): string => JSON.stringify(body ?? {});

const GET = (): RequestInit => ({ method: 'GET' });
const POST = (body: unknown): RequestInit => ({ method: 'POST', body: jsonBody(body) });

/**
 * 检索过滤器转请求体（camelCase，与 Rust `SearchBody` 的 serde 命名一致）。
 * `filter` 缺省时返回空对象，保持旧请求体不变（后端字段均为 `#[serde(default)]`）。
 */
const filterBody = (filter?: WorkspaceSearchFilter): Record<string, unknown> => {
  if (!filter) {
    return {};
  }
  const body: Record<string, unknown> = {};
  // 空名单省略（与 preview 归一规则一致；后端缺省即空，事项 L3）。
  if (filter.excludedPaths !== undefined && filter.excludedPaths.length > 0) {
    body.excludedPaths = filter.excludedPaths;
  }
  if (filter.useGitignore !== undefined) {
    body.useGitignore = filter.useGitignore;
  }
  return body;
};

const taskNotSupported = <T>(what: string): Promise<IpcResult<T>> =>
  Promise.resolve(notSupported<T>(what));

// ═══════════════════════════════════════════════════════════════════════════
// Task 8 — SSE `/event` → v1 stream mapping.
//
// The ad-server `/event` stream (crates/server/src/sse_server.rs) carries
// `SessionPartEvent` JSON records (camelCase, `type` discriminator):
//   message.part.updated / message.part.delta / message.created /
//   message.updated / session.status / question.asked / question.replied
// Each record also carries the event_log `id:` (Last-Event-ID resume point).
// These helpers map the wire records into the frontend v1 stream contracts.
// ═══════════════════════════════════════════════════════════════════════════

/** Decode an SSE `data:` JSON payload, or `null` for malformed records. */
function parseSseWire(data: string): Record<string, unknown> | null {
  try {
    const wire = JSON.parse(data) as unknown;
    if (wire !== null && typeof wire === 'object' && !Array.isArray(wire)) {
      return wire as Record<string, unknown>;
    }
  } catch {
    // malformed record — ignore
  }
  return null;
}

/**
 * Narrow a decoded `/event` wire record into a `SseWireEvent` by its `type`
 * discriminator. This is the boundary cast: the SSE infra delivers records as
 * `Record<string, unknown>`, and the S2 PartStore consumes the FULL raw wire
 * (no v1 mapping — unlike the Task 8 model/activity/terminal mappers, which
 * drop message.created / question.*). Records whose `type` is not part of the
 * SessionPartEvent union are dropped at the boundary.
 */
function parseSessionPartEvent(wire: Record<string, unknown>): SseWireEvent | null {
  const t = wire.type;
  if (
    t !== 'message.created' &&
    t !== 'message.updated' &&
    t !== 'message.part.updated' &&
    t !== 'message.part.delta' &&
    t !== 'session.status' &&
    t !== 'question.asked' &&
    t !== 'question.replied'
  ) {
    return null;
  }
  return wire as unknown as SseWireEvent;
}

/**
 * Create the model-stream wire mapper. Stateful: tracks each part's type from
 * its `message.part.updated` announcement so `message.part.delta` records can
 * be classified.
 *
 *   - `message.part.updated` → records the part type (text / reasoning / tool)
 *   - `message.part.delta` (field "text", part type text or unknown) → text delta
 *   - `message.part.delta` (field "text", part type reasoning) → **dropped**:
 *     the loop executor publishes reasoning increments with `field: "text"`
 *     (server-side conflation, see task-8-report), and reasoning must not leak
 *     into the chat text. This mirrors the desktop `reasoning-delta` channel,
 *     which the v1 UI ignores (so desktop never shows reasoning in chat).
 *   - `message.updated` info.error → error; info.usage → usage; finish → done
 *
 * The `runId` is the assistant `messageID` (ad-server sets assistant message
 * id == run id, so the streaming deltas carry the run id on the wire).
 */
function createModelStreamMapper(): (
  wire: Record<string, unknown>,
  seq: number,
) => DigitalLifeModelStreamEventV1[] {
  // partID → part type, learned from `message.part.updated` announcements. The
  // map is bounded (each run has a handful of parts) and re-learned whenever a
  // `message.part.updated` record arrives, so it never needs manual eviction.
  const partTypes = new Map<string, string>();
  return (wire, seq) => {
    if (wire.type === 'message.part.updated') {
      const part = (wire.part ?? {}) as Record<string, unknown>;
      const data = (part.data ?? {}) as Record<string, unknown>;
      if (typeof wire.partID === 'string' && typeof data.type === 'string') {
        partTypes.set(wire.partID, data.type);
      }
      return [];
    }
    if (wire.type === 'message.part.delta') {
      const field = wire.field as string | undefined;
      const delta = wire.delta as string | undefined;
      const messageID = wire.messageID as string | undefined;
      if (field !== 'text' || typeof delta !== 'string' || typeof messageID !== 'string') {
        return [];
      }
      // A part announced as `reasoning` streams its increments with field
      // "text"; drop them so reasoning never appears in the assistant text.
      // Unknown parts (e.g. a stream resumed mid-part) default to text so no
      // legitimate text delta is lost.
      if (typeof wire.partID === 'string' && partTypes.get(wire.partID) === 'reasoning') {
        return [];
      }
      return [{ v: 1, runId: messageID, seq, type: 'delta', text: delta }];
    }
    if (wire.type === 'message.updated') {
      const info = (wire.info ?? {}) as {
        id?: string;
        finish?: string;
        usage?: ModelTokenUsage;
        error?: string;
      };
      const runId = info.id ?? (wire.sessionID as string | undefined);
      if (!runId) {
        return [];
      }
      if (typeof info.error === 'string') {
        return [{ v: 1, runId, seq, type: 'error', message: info.error }];
      }
      // Lossless: mirror the old Tauri stream which emitted `usage` then `done`
      // at the end of a successful run.
      const events: DigitalLifeModelStreamEventV1[] = [];
      if (info.usage) {
        events.push({ v: 1, runId, seq, type: 'usage', usage: info.usage });
      }
      if (info.finish === 'completed') {
        events.push({ v: 1, runId, seq: seq + events.length, type: 'done' });
      }
      return events;
    }
    return [];
  };
}

/**
 * Map a terminal `session.status` value onto the v1 `run-done` `AgentRunStatus`
 * vocabulary. The ad-server canonicalizes loop outcomes to `"active"` (idle),
 * `"cancelled"` and `"error"` (see `agent_loop.rs` `canonical_terminal_status`).
 */
function terminalSessionStatus(status: string): AgentRunStatus | undefined {
  switch (status) {
    case 'active':
      return 'succeeded';
    case 'cancelled':
      return 'aborted';
    case 'error':
      return 'failed';
    default:
      return undefined;
  }
}

/**
 * Create the run-activity wire mapper. Stateful: tracks which sessions went
 * `busy` in this subscription so a terminal `session.status` only synthesizes a
 * `run-done` for a transition we actually observed (a resting session replayed
 * at subscribe time must not emit a spurious run-done). Also tracks each busy
 * session's **run id** (learned from the message events the loop publishes —
 * `message.part.updated` / `message.part.delta` carry `messageID`, and
 * `message.created` / `message.updated` carry `info.id`, where the assistant
 * message id == run id on the converged wire) so the terminal `run-done` is
 * keyed by the run id, not the session id (Finding 3: `runActivityByRunId`
 * must hold every event of the run, including the terminal line).
 *
 * Tool parts (`message.part.updated`) map to the agent run phases (command /
 * search / file-read / patch / approval). The remaining v1 event types that are
 * synthesizable from the wire:
 *   - `message.updated.info.usage` → `{type:'model', phase:'done', usage}`
 *     (runId = assistant messageID == run id) so `setRunUsage` fires.
 *   - `message.updated.info.error` → `{type:'model', phase:'error', message}`
 *   - `session.status` busy → terminal → `{type:'run-done', status}`
 *   - `question.replied` → `{type:'approval', phase:'decided'}`
 * Wire-impossible gaps (flagged for Task 9/10): `run-start` (needs `scenario`),
 * `context-added`, and `patch.phase:'rolled-back'` (apply_patch only publishes
 * pending/running/completed/error on the wire).
 */
function createRunActivityMapper(): (
  wire: Record<string, unknown>,
  seq: number,
) => DigitalLifeRunActivityEventV1[] {
  const busySessions = new Set<string>();
  const sessionRunIds = new Map<string, string>();
  return (wire, seq) => {
    const sessionID = wire.sessionID as string | undefined;
    // Learn the run id for a busy session from any message event the loop
    // publishes (assistant message id == run id on the converged wire).
    if (typeof sessionID === 'string' && typeof wire.messageID === 'string') {
      sessionRunIds.set(sessionID, wire.messageID);
    } else if (typeof sessionID === 'string' && wire.type === 'message.updated') {
      const info = (wire.info ?? {}) as { id?: string };
      if (typeof info.id === 'string') {
        sessionRunIds.set(sessionID, info.id);
      }
    }
    if (wire.type === 'session.status') {
      const sessionID = wire.sessionID as string | undefined;
      const status = wire.status as string | undefined;
      if (!sessionID || !status) {
        return [];
      }
      if (status === 'busy') {
        busySessions.add(sessionID);
        return [];
      }
      if (!busySessions.has(sessionID)) {
        return [];
      }
      busySessions.delete(sessionID);
      const runStatus = terminalSessionStatus(status);
      if (!runStatus) {
        return [];
      }
      const runId = sessionRunIds.get(sessionID) ?? sessionID;
      sessionRunIds.delete(sessionID);
      return [{ v: 1, runId, seq, ts: Date.now(), type: 'run-done', status: runStatus }];
    }
    if (wire.type === 'question.replied') {
      const sessionID = wire.sessionID as string | undefined;
      const requestID = wire.requestID as string | undefined;
      if (!sessionID || !requestID) {
        return [];
      }
      // A reply with no answers is a rejection; otherwise the answers are opaque
      // values the wire cannot classify as approved/rejected.
      const answers = Array.isArray(wire.answers) ? wire.answers : [];
      const decision: 'approved' | 'rejected' | undefined =
        answers.length === 0 ? 'rejected' : undefined;
      return [
        decision
          ? {
              v: 1,
              runId: sessionID,
              seq,
              ts: Date.now(),
              type: 'approval',
              phase: 'decided',
              approvalId: requestID,
              decision,
            }
          : {
              v: 1,
              runId: sessionID,
              seq,
              ts: Date.now(),
              type: 'approval',
              phase: 'decided',
              approvalId: requestID,
            },
      ];
    }
    if (wire.type === 'message.updated') {
      const info = (wire.info ?? {}) as {
        id?: string;
        error?: unknown;
        usage?: ModelTokenUsage;
      };
      const runId = info.id ?? (wire.sessionID as string | undefined);
      if (!runId) {
        return [];
      }
      if (info.error !== undefined && info.error !== null) {
        return [
          {
            v: 1,
            runId,
            seq,
            ts: Date.now(),
            type: 'model',
            phase: 'error',
            message: String(info.error),
          },
        ];
      }
      if (info.usage) {
        return [
          { v: 1, runId, seq, ts: Date.now(), type: 'model', phase: 'done', usage: info.usage },
        ];
      }
      return [];
    }
    if (wire.type !== 'message.part.updated') {
      return [];
    }
    const part = (wire.part ?? {}) as Record<string, unknown>;
    const data = (part.data ?? {}) as Record<string, unknown>;
    if (data.type !== 'tool' || typeof data.tool !== 'string') {
      return [];
    }
    const state = (data.state ?? {}) as Record<string, unknown>;
    const status = typeof state.status === 'string' ? state.status : '';
    const runId = (wire.messageID as string | undefined) ?? (part.messageID as string | undefined);
    if (!runId) {
      return [];
    }
    const ts = Date.now();
    const input = (state.input ?? {}) as Record<string, unknown>;
    const metadata = (state.metadata ?? {}) as Record<string, unknown>;
    const tool = data.tool;

    switch (tool) {
      case 'bash': {
        const command = typeof input.command === 'string' ? input.command : '';
        const exitCode = typeof metadata.exitCode === 'number' ? metadata.exitCode : undefined;
        const phase: 'start' | 'done' = status === 'running' ? 'start' : 'done';
        return [{ v: 1, runId, seq, ts, type: 'command', phase, command, exitCode }];
      }
      case 'read': {
        const path = typeof input.path === 'string' ? input.path : '';
        return [{ v: 1, runId, seq, ts, type: 'file-read', path }];
      }
      case 'grep':
      case 'glob':
      case 'list': {
        const query = typeof input.pattern === 'string' ? input.pattern : '';
        return [{ v: 1, runId, seq, ts, type: 'search', query }];
      }
      case 'apply_patch':
      case 'edit':
      case 'write': {
        const patchSetId =
          (data.callID as string | undefined) ?? (wire.partID as string | undefined) ?? '';
        // Only a completed apply_patch is `applied`; pending/running announce the
        // proposed change, and the wire carries no rolled-back state.
        const phase: 'proposed' | 'applied' = status === 'completed' ? 'applied' : 'proposed';
        return [{ v: 1, runId, seq, ts, type: 'patch', phase, patchSetId }];
      }
      case 'question': {
        const approvalId =
          (data.callID as string | undefined) ?? (wire.partID as string | undefined) ?? '';
        return [{ v: 1, runId, seq, ts, type: 'approval', phase: 'requested', approvalId }];
      }
      default:
        return [];
    }
  };
}

/**
 * Map a wire record to terminal-stream v1 events (`DigitalLifeTerminalStreamEventV1`).
 * A bash tool part carries the governed-command output; completed → stdout +
 * done, error → error. `executionId` is the tool `callID` (falling back to the
 * part id).
 */
function mapTerminalStreamWire(
  wire: Record<string, unknown>,
  seq: number,
): DigitalLifeTerminalStreamEventV1[] {
  if (wire.type !== 'message.part.updated') {
    return [];
  }
  const part = (wire.part ?? {}) as Record<string, unknown>;
  const data = (part.data ?? {}) as Record<string, unknown>;
  if (data.type !== 'tool' || data.tool !== 'bash') {
    return [];
  }
  const state = (data.state ?? {}) as Record<string, unknown>;
  const status = typeof state.status === 'string' ? state.status : '';
  const executionId =
    (data.callID as string | undefined) ?? (wire.partID as string | undefined) ?? '';
  if (!executionId) {
    return [];
  }
  if (status === 'completed') {
    const output = typeof state.output === 'string' ? state.output : '';
    const metadata = (state.metadata ?? {}) as Record<string, unknown>;
    const exitCode = typeof metadata.exitCode === 'number' ? metadata.exitCode : null;
    const events: DigitalLifeTerminalStreamEventV1[] = [];
    if (output) {
      events.push({ v: 1, executionId, seq, type: 'stdout', text: output });
    }
    events.push({
      v: 1,
      executionId,
      seq: seq + 1,
      type: 'done',
      exitCode,
      success: exitCode === 0,
      summary: `bash: exit ${exitCode ?? 'unknown'}`,
    });
    return events;
  }
  if (status === 'error') {
    const message = typeof state.error === 'string' ? state.error : 'bash tool failed';
    return [{ v: 1, executionId, seq, type: 'error', message }];
  }
  return [];
}

/**
 * Parse the SSE record `id:` (the event_log seq) into a positive integer, or
 * `undefined` when the record carries none (e.g. a malformed/absent id line).
 */
function parseRecordId(recordId: string | undefined): number | undefined {
  if (!recordId) {
    return undefined;
  }
  const n = Number(recordId);
  return Number.isSafeInteger(n) && n > 0 ? n : undefined;
}

/**
 * Open an `/event` EventSource and route mapped v1 events to `listener`.
 * Returns the synchronous `() => void` unsubscribe from the EventSource
 * wrapper. `seq` is a per-subscription monotonic counter (v1 semantics).
 *
 * `lastSeqRef.current` is the largest event_log seq this bridge has observed
 * (shared by all SSE streams). Every subscribe passes it as `?after=` so the
 * server replays nothing older than the resume point. A COLD subscribe (no
 * last-seen seq yet) opens `?after=latest` — the live-only sentinel — so it
 * streams events from now on instead of replaying the whole durable event_log
 * (the Task 8 flood). Each record's `id:` advances the ref.
 */
function subscribeSseMapped<T>(
  baseUrl: string,
  eventSourceFactory: EventSourceFactory | undefined,
  lastSeqRef: { current: number | undefined },
  mapper: (wire: Record<string, unknown>, seq: number) => T[],
): (listener: (event: T) => void) => () => void {
  return (listener) => {
    let seq = 0;
    const after = lastSeqRef.current;
    return subscribeEventSource({
      baseUrl,
      eventSourceFactory,
      // Cold subscribe (after === undefined) → `?after=latest` live-only;
      // otherwise resume from the last observed seq.
      lastEventId: after ?? SSE_LIVE_ONLY_AFTER,
      onEvent: (data, recordId) => {
        const recordSeq = parseRecordId(recordId);
        if (
          recordSeq !== undefined &&
          (lastSeqRef.current === undefined || recordSeq > lastSeqRef.current)
        ) {
          lastSeqRef.current = recordSeq;
        }
        // Defensive: never re-deliver a record at/before the resume point even
        // if a misbehaving server replays one (the server guarantees seq > after).
        // Skipped on the live-only cold path where there is no resume point.
        if (after !== undefined && recordSeq !== undefined && recordSeq <= after) {
          return;
        }
        const wire = parseSseWire(data);
        if (!wire) {
          return;
        }
        const events = mapper(wire, seq + 1);
        if (events.length === 0) {
          return;
        }
        seq += events.length;
        for (const event of events) {
          listener(event);
        }
      },
    });
  };
}

/**
 * 构造剪贴板静态资产 URL（缩略图 / 原图 / HTML / RTF 共用）。
 * 取 basename 保证安全：后端 `/clipboard/<segment>/:filename` 会对 filename 做 basename
 * 归一化，前端同样只取文件名，避免把本地绝对路径塞进 URL。
 */
function clipboardAssetUrl(
  baseUrl: string,
  segment: 'thumb' | 'image' | 'html' | 'rtf',
  filePath: string,
): string {
  if (!filePath) {
    return '';
  }
  const name = filePath.split(/[\\/]/).pop() ?? '';
  return name ? `${baseUrl}/clipboard/${segment}/${encodeURIComponent(name)}` : '';
}

export function createHttpBridge({
  baseUrl,
  eventSourceFactory,
  lastEventId,
  ptyWsOptions,
  workspaceEventsWsFactory,
}: HttpBridgeOptions): DigitalLifeBridge {
  // The `/pty` WebSocket client is shared across all `subscribePtyOutput`
  // listeners for this bridge instance (one socket, fanned out by pty-ws).
  let ptyClient: PtyWsClient | null = null;
  const getPtyClient = (): PtyWsClient => {
    ptyClient ??= createPtyWsClient(baseUrl, ptyWsOptions);
    return ptyClient;
  };
  // The `/ws/workspace` files-changed client is shared across all
  // `onFilesChanged` listeners for this bridge instance (one socket, fanned
  // out by workspace-events-ws; connects only while subscribers exist).
  let workspaceEvents: WorkspaceEventsClient | null = null;
  const getWorkspaceEvents = (): WorkspaceEventsClient => {
    workspaceEvents ??= createWorkspaceEventsClient(baseUrl, {
      wsFactory: workspaceEventsWsFactory,
    });
    return workspaceEvents;
  };

  // Largest event_log seq this bridge has observed, shared by all three SSE
  // subscriptions so a fresh subscribe opens `?after=<lastSeen>` (live-only)
  // instead of replaying the durable history. Seeded by the explicit option.
  const lastSeqRef: { current: number | undefined } = { current: lastEventId };

  return {
    // ── Stream subscriptions: EventSource against the ad-server /event SSE
    // stream (see crates/server/src/sse_server.rs). Each subscription opens its
    // own EventSource and maps the SessionPartEvent wire records to the v1
    // stream contract; `subscribePtyOutput` reuses the shared `/pty` WebSocket
    // client instead (Task 6).
    subscribeModelStream: subscribeSseMapped(
      baseUrl,
      eventSourceFactory,
      lastSeqRef,
      createModelStreamMapper(),
    ),
    subscribeRunActivity: subscribeSseMapped(
      baseUrl,
      eventSourceFactory,
      lastSeqRef,
      createRunActivityMapper(),
    ),
    subscribeTerminalStream: subscribeSseMapped(
      baseUrl,
      eventSourceFactory,
      lastSeqRef,
      mapTerminalStreamWire,
    ),
    // Raw SessionPartEvent subscription (S2 Part 渲染内核): reuses the same
    // `/event` EventSource infra + lastSeqRef as the mapped streams above, but
    // forwards EVERY parsed record verbatim (no v1 mapping) so the PartStore
    // reducer sees message.created / message.part.* / session.status /
    // question.*. The listener filters by `sessionID` itself.
    subscribeSessionPartEvents: subscribeSseMapped<SseWireEvent>(
      baseUrl,
      eventSourceFactory,
      lastSeqRef,
      (wire) => {
        const evt = parseSessionPartEvent(wire);
        return evt ? [evt] : [];
      },
    ),
    subscribePtyOutput: (listener: (event: PtyOutputEvent) => void) =>
      getPtyClient().subscribePtyOutput(listener),

    // ── System (shell) domains: typed fallbacks — the shell bridges override.
    window: {
      minimize: () => Promise.resolve(),
      maximize: () => Promise.resolve(),
      close: () => Promise.resolve(),
      isMaximized: () => Promise.resolve(false),
      setTitle: () => Promise.resolve(),
      show: () => Promise.resolve(),
      onResized: () => () => {},
      openExternal: (url: string) => {
        if (typeof window !== 'undefined') {
          window.open(url, '_blank', 'noopener,noreferrer');
        }
        return Promise.resolve();
      },
      // 系统能力（打开本地目录）没有 HTTP 路由；浏览器模式由 preview-bridge 覆盖实现。
      openPath: (_path: string) => taskNotSupported<boolean>('window.openPath'),
      getDefaultBrowserStatus: () => Promise.resolve(UNAVAILABLE_DEFAULT_BROWSER_STATUS),
      openDefaultBrowserSettings: () => Promise.resolve(UNAVAILABLE_DEFAULT_BROWSER_STATUS),
      takePendingExternalOpen: () => Promise.resolve([]),
      onExternalOpenReady: () => () => {},
    },
    app: {
      // `getInfo` / `updatePreferences` are REAL over HTTP (`/app/info` +
      // `/app/preferences`, crates/server/src/handlers/app.rs): config.json is the
      // single source of truth for preferences on both surfaces, so the browser
      // settings panel renders and persists exactly like the desktop one. The
      // remaining `app.*` methods stay typed fallbacks (health/diagnostics come
      // from the preview/mock diagnostic bridge).
      getInfo: () => call<AppInfo>(baseUrl, '/app/info', { method: 'GET' }),
      getHealth: () => taskNotSupported<HealthSnapshot>('app.getHealth'),
      getDiagnostics: () => taskNotSupported<RuntimeDiagnosticsSnapshot>('app.getDiagnostics'),
      updatePreferences: (patch: AppPreferencePatch) =>
        call<UpdatePreferencesResult>(baseUrl, '/app/preferences', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify(patch),
        }),
    } satisfies AppBridge,
    browser: {
      createForTab: () => Promise.resolve(null),
      activateTab: () => Promise.resolve(),
      destroyTab: () => Promise.resolve(),
      navigateTab: () => Promise.resolve(),
      setTabBounds: () => Promise.resolve(),
      memoryPressure: () => Promise.resolve(false),
      goBackTab: () => Promise.resolve(false),
      goForwardTab: () => Promise.resolve(false),
      canGoBackTab: () => Promise.resolve(false),
      canGoForwardTab: () => Promise.resolve(false),
      reloadTab: () => Promise.resolve(),
      onUrlChanged: () => () => {},
      onMetaChanged: () => () => {},
      onPageReady: () => () => {},
      onOpenNewTab: () => () => {},
      onAgentLink: () => () => {},
      setAgentIntercept: () => Promise.resolve(),
      muteTab: () => Promise.resolve(),
      onAudioStateChanged: () => () => {},
      // 事项 17 路线 A：浏览器模式没有 Rust SMTC，系统卡片由 navigator.mediaSession 负责。
      onMediaStateChanged: () => () => {},
      mediaControlTab: () => Promise.resolve(),
      setBrowserColorScheme: () => Promise.resolve(),
      setZoom: () => Promise.resolve(),
      // 原生 WebView 专属能力：浏览器模式没有可调试/可清理的 WebView。菜单项在
      // 预览模式下已禁用，这里与相邻方法一样保持 no-op（不抛错，避免误触发
      // 未捕获拒绝）。
      hardReloadTab: () => Promise.resolve(),
      openDevtools: () => Promise.resolve(),
      clearSiteCookies: () => Promise.resolve(),
      clearCookies: () => Promise.resolve(),
      clearCache: () => Promise.resolve(),
      clearSiteCache: () => Promise.resolve(),
    },
    pty: {
      create: () => taskNotSupported<{ sessionId: string }>('pty.create'),
      input: () => taskNotSupported<boolean>('pty.input'),
      resize: () => taskNotSupported<boolean>('pty.resize'),
      kill: () => taskNotSupported<boolean>('pty.kill'),
      list: () => taskNotSupported<PtySessionInfo[]>('pty.list'),
      sendKey: () => {},
      sendMouse: () => {},
      sendFocus: () => {},
      scroll: () => {},
      search: () => {},
      setTheme: () => {},
      paste: () => taskNotSupported<boolean>('pty.paste'),
      setVisibility: () => {},
      subscribeFrames: () => () => {},
      subscribeEvents: () => () => {},
    },
    reserved: {
      acpGetStatus: () => taskNotSupported<unknown>('reserved.acpGetStatus'),
      acpGetConfig: () => taskNotSupported<AcpConfig>('reserved.acpGetConfig'),
      httpApiGetStatus: () => taskNotSupported<unknown>('reserved.httpApiGetStatus'),
      httpApiGetConfig: () => taskNotSupported<HttpApiConfig>('reserved.httpApiGetConfig'),
      codemodeExecute: () => taskNotSupported<unknown>('reserved.codemodeExecute'),
      codemodeGetConfig: () => taskNotSupported<CodeModeConfig>('reserved.codemodeGetConfig'),
    },

    // ── Workspace domain (workspace_* + sidebar + git + git-vis).
    workspace: {
      listRecent: () => call<RecentWorkspaceEntry[]>(baseUrl, '/sidebar/list', POST({})),
      open: (workspacePath: string, options?: { create?: boolean }) =>
        call<WorkspaceMeta>(
          baseUrl,
          '/workspace/open',
          POST({ workspacePath, ...(options?.create ? { create: true } : {}) }),
        ),
      addToSidebar: (workspacePath: string) =>
        call<RecentWorkspaceEntry>(baseUrl, '/workspace/add', POST({ workspacePath })),
      clearCurrent: () => call<boolean>(baseUrl, '/workspace/clear-current', POST({})),
      pickDirectory: () => taskNotSupported<string | undefined>('workspace.pickDirectory'),
      removeFromSidebar: (workspaceId: string) =>
        call<RecentWorkspaceEntry[]>(baseUrl, '/sidebar/remove', POST({ workspaceId })),
      reorderSidebar: (orderedIds: string[]) =>
        call<RecentWorkspaceEntry[]>(baseUrl, '/sidebar/reorder', POST({ orderedIds })),
      // 树载荷两方法统一显式 pick（不透传未知字段；force 优先——后端
      // `allow_stale = allowStale && !force`，并存时按全量扫执行）。
      listTreeForWorkspace: (
        workspacePath: string,
        options?: { force?: boolean; allowStale?: boolean },
      ) =>
        call<WorkspaceTreePayload>(
          baseUrl,
          '/workspace/tree',
          POST(
            options?.force || options?.allowStale
              ? {
                  workspacePath,
                  ...(options?.force ? { force: true } : {}),
                  ...(options?.allowStale && !options?.force ? { allowStale: true } : {}),
                }
              : { workspacePath },
          ),
        ),
      listTreeChildrenForWorkspace: (workspacePath: string, relativePath = '') =>
        call<WorkspaceTreeChildrenPayload>(
          baseUrl,
          '/workspace/tree-children',
          POST({ workspacePath, relativePath }),
        ),
      listGitStatusForWorkspace: (workspacePath: string) =>
        call<GitSnapshot>(baseUrl, '/workspace/git/status', POST({ workspacePath })),
      initGitRepo: (workspacePath: string) =>
        call<GitSnapshot>(baseUrl, '/workspace/git/init', POST({ workspacePath })),
      revealInFileManager: (_workspacePath: string) =>
        taskNotSupported<boolean>('workspace.revealInFileManager'),
      // 纯壳层能力：ad-server 没有该路由；桌面走 Tauri invoke，浏览器预览由
      // preview-bridge 覆盖为 `/system/open-file`（不会落到这个 NOT_SUPPORTED 兜底）。
      openInDefaultApp: (_workspacePath: string, _relativePath: string) =>
        taskNotSupported<boolean>('workspace.openInDefaultApp'),
      createFile: (relativePath: string, content = '', workspacePath?: string) =>
        call<WorkspaceFileDocument>(
          baseUrl,
          '/workspace/file',
          POST({ relativePath, content, workspacePath }),
        ),
      createFolder: (relativePath: string, workspacePath?: string) =>
        call<boolean>(baseUrl, '/workspace/folder', POST({ relativePath, workspacePath })),
      readFile: (relativePath: string) =>
        call<WorkspaceFileDocument>(baseUrl, '/workspace/read', POST({ relativePath })),
      readFileForWorkspace: (workspacePath: string, relativePath: string) =>
        call<WorkspaceFileDocument>(
          baseUrl,
          '/workspace/read',
          POST({ workspacePath, relativePath }),
        ),
      mediaSource: (workspacePath: string, relativePath: string) =>
        probeMediaSource(`${baseUrl}/workspace/media`, workspacePath, relativePath),
      getChangePreview: (relativePath: string) =>
        call<WorkspaceChangePreview>(baseUrl, '/workspace/change-preview', POST({ relativePath })),
      getChangePreviewForWorkspace: (workspacePath: string, relativePath: string) =>
        call<WorkspaceChangePreview>(
          baseUrl,
          '/workspace/change-preview',
          POST({ workspacePath, relativePath }),
        ),
      listTree: (options?: { force?: boolean; allowStale?: boolean }) =>
        call<WorkspaceTreePayload>(
          baseUrl,
          '/workspace/tree',
          // force 优先（见上；后端 `allow_stale = allowStale && !force`）。
          POST(
            options?.force || options?.allowStale
              ? {
                  ...(options?.force ? { force: true } : {}),
                  ...(options?.allowStale && !options?.force ? { allowStale: true } : {}),
                }
              : {},
          ),
        ),
      search: (
        query: string,
        window?: WorkspaceSearchWindow,
        filter?: WorkspaceSearchFilter,
        workspacePath?: string,
      ) =>
        call<WorkspaceSearchPage>(
          baseUrl,
          '/workspace/search',
          POST({
            query,
            ...window,
            ...filterBody(filter),
            ...(workspacePath ? { workspacePath } : {}),
          }),
        ),
      searchInFiles: (
        paths: string[],
        query: string,
        window?: WorkspaceSearchWindow,
        filter?: WorkspaceSearchFilter,
        workspacePath?: string,
      ) =>
        call<WorkspaceSearchPage>(
          baseUrl,
          '/workspace/search-in-files',
          POST({
            paths,
            query,
            ...window,
            ...filterBody(filter),
            ...(workspacePath ? { workspacePath } : {}),
          }),
        ),
      searchFileNames: (
        query: string,
        window?: WorkspaceSearchWindow,
        filter?: WorkspaceSearchFilter,
        workspacePath?: string,
        options?: { matchCase?: boolean },
      ) =>
        call<WorkspaceFileNameSearchPage>(
          baseUrl,
          '/workspace/search-file-names',
          POST({
            query,
            ...window,
            ...filterBody(filter),
            ...(workspacePath ? { workspacePath } : {}),
            ...(options?.matchCase ? { matchCase: true } : {}),
          }),
        ),
      outline: (relativePath: string) =>
        call<FileOutlineItem[]>(baseUrl, '/workspace/outline', POST({ relativePath })),
      setEditorDirtyPaths: (relativePaths: string[]) =>
        call<boolean>(baseUrl, '/workspace/editor-dirty-paths', POST({ relativePaths })),
      renameFile: (relativePath: string, newName: string, workspacePath?: string) =>
        call<boolean>(baseUrl, '/workspace/rename', POST({ relativePath, newName, workspacePath })),
      deleteFile: (relativePath: string, workspacePath?: string) =>
        call<boolean>(baseUrl, '/workspace/delete', POST({ relativePath, workspacePath })),
      duplicateFile: (srcRelativePath: string, dstRelativePath: string, workspacePath?: string) =>
        call<boolean>(
          baseUrl,
          '/workspace/duplicate',
          POST({ relativePath: srcRelativePath, newPath: dstRelativePath, workspacePath }),
        ),
      getAbsolutePath: (relativePath: string, workspacePath?: string) =>
        call<string>(baseUrl, '/workspace/absolute-path', POST({ relativePath, workspacePath })),
      moveFile: (relativePath: string, newPath: string, workspacePath?: string) =>
        call<boolean>(baseUrl, '/workspace/move', POST({ relativePath, newPath, workspacePath })),
      moveFileAcross: (input: {
        sourceWorkspacePath: string;
        sourceRelativePath: string;
        targetWorkspacePath: string;
        targetRelativePath: string;
      }) => call<boolean>(baseUrl, '/workspace/move-across', POST(input)),
      copyFileAcross: (input: {
        sourceWorkspacePath: string;
        sourceRelativePath: string;
        targetWorkspacePath: string;
        targetRelativePath: string;
      }) => call<boolean>(baseUrl, '/workspace/copy-across', POST(input)),
      updateFileContent: (relativePath: string, content: string, workspacePath?: string) =>
        call<WorkspaceFileDocument>(
          baseUrl,
          '/workspace/update-file',
          POST({ relativePath, content, workspacePath }),
        ),
      onFileChanged: (_listener: (event: WorkspaceFileChangedEvent) => void) => {
        console.warn(
          '[httpBridge] workspace.onFileChanged is deferred to Task 8 (SSE event bridge); no-op for now.',
        );
        return () => {};
      },
      onFilesChanged: (listener: (batch: WorkspaceFilesChangedBatch) => void) =>
        getWorkspaceEvents().onFilesChanged(listener),
      // 桌面/HTTP：监听根由 adl-server 按侧栏数据库自行派生，前端声明为 no-op。
      setFilesChangedRoots: (_roots: string[]) => {},
      getGitStatus: () => call<GitSnapshot>(baseUrl, '/workspace/git/status', POST({})),
      listGitBranches: (rootPath?: string) =>
        call<GitBranchSummary[]>(
          baseUrl,
          '/workspace/git/branches',
          POST({ workspacePath: rootPath }),
        ),
      switchGitBranch: (input: WorkspaceGitBranchSwitchInput) =>
        call<WorkspaceGitBranchChangeResult>(baseUrl, '/workspace/git/switch', POST({ input })),
      createGitBranch: (input: WorkspaceGitBranchCreateInput) =>
        call<WorkspaceGitBranchChangeResult>(baseUrl, '/workspace/git/create', POST({ input })),
      stageFile: (relativePath: string, workspacePath?: string) =>
        call<void>(baseUrl, '/workspace/git/stage', POST({ relativePath, workspacePath })),
      unstageFile: (relativePath: string, workspacePath?: string) =>
        call<void>(baseUrl, '/workspace/git/unstage', POST({ relativePath, workspacePath })),
      discardFile: (relativePath: string, workspacePath?: string) =>
        call<void>(baseUrl, '/workspace/git/discard', POST({ relativePath, workspacePath })),
      stageAllFiles: (workspacePath?: string) =>
        call<void>(baseUrl, '/workspace/git/stage-all', POST({ workspacePath })),
      unstageAllFiles: (workspacePath?: string) =>
        call<void>(baseUrl, '/workspace/git/unstage-all', POST({ workspacePath })),
      discardAllFiles: (workspacePath?: string) =>
        call<void>(baseUrl, '/workspace/git/discard-all', POST({ workspacePath })),
      commitChanges: (message: string, workspacePath?: string) =>
        call<void>(baseUrl, '/workspace/git/commit', POST({ message, workspacePath })),
      pushChanges: (workspacePath?: string) =>
        call<void>(baseUrl, '/workspace/git/push', POST({ workspacePath })),
      pullChanges: (workspacePath?: string) =>
        call<void>(baseUrl, '/workspace/git/pull', POST({ workspacePath })),
      listWorktrees: (workspacePath?: string) =>
        call<WorktreeInfo[]>(baseUrl, '/workspace/git/worktrees', POST({ workspacePath })),
      ensureWorktree: (input: WorkspaceWorktreeEnsureInput, workspacePath?: string) =>
        call<WorkspaceWorktreeEnsureResult>(
          baseUrl,
          '/workspace/git/worktree-ensure',
          POST({ input, workspacePath }),
        ),
      removeWorktree: (input: WorkspaceWorktreeRemoveInput, workspacePath?: string) =>
        call<void>(baseUrl, '/workspace/git/worktree-remove', POST({ input, workspacePath })),
      pruneWorktrees: (workspacePath?: string) =>
        call<void>(baseUrl, '/workspace/git/worktree-prune', POST({ workspacePath })),
      gitVisCommitStats: (rootPath: string, since?: string, until?: string) =>
        call<GitVisCommitStats>(
          baseUrl,
          '/workspace/git-vis/commit-stats',
          POST({ rootPath, since, until }),
        ),
      gitVisCodeEvolution: (rootPath: string, since?: string, until?: string) =>
        call<GitVisCodeEvolution>(
          baseUrl,
          '/workspace/git-vis/code-evolution',
          POST({ rootPath, since, until }),
        ),
      gitVisContributorModules: (rootPath: string, since?: string, until?: string) =>
        call<GitVisContributorModules>(
          baseUrl,
          '/workspace/git-vis/contributor-modules',
          POST({ rootPath, since, until }),
        ),
      gitVisBranchGraph: (rootPath: string) =>
        call<GitVisBranchGraph>(baseUrl, '/workspace/git-vis/branch-graph', POST({ rootPath })),
      gitVisBranchLabelStateGet: () =>
        call<GitVisBranchLabelState>(baseUrl, '/workspace/git-vis/branch-label-state', GET()),
      gitVisBranchLabelStateSet: (state: GitVisBranchLabelState) =>
        call<void>(baseUrl, '/workspace/git-vis/branch-label-state', POST(state)),
      gitVisFileHotspots: (rootPath: string, since?: string, until?: string) =>
        call<GitVisFileHotspots>(
          baseUrl,
          '/workspace/git-vis/file-hotspots',
          POST({ rootPath, since, until }),
        ),
      gitVisFirstCommitYear: (rootPath: string) =>
        call<number | null>(baseUrl, '/workspace/git-vis/first-commit-year', POST({ rootPath })),
    } satisfies WorkspaceBridge,

    // ── Retrieval domain.
    retrieval: {
      getStatus: () => call<RetrievalSnapshot | undefined>(baseUrl, '/retrieval/status', GET()),
      getRepoMap: async (): Promise<IpcResult<RepoMapNode[]>> => {
        const snapshot = await call<RetrievalSnapshot | undefined>(
          baseUrl,
          '/retrieval/status',
          GET(),
        );
        if (!snapshot.ok) {
          return snapshot;
        }
        return { ok: true, data: repoMapEntriesToTree(snapshot.data?.repoMap ?? []) };
      },
      rebuildIndex: () => call<boolean>(baseUrl, '/retrieval/rebuild', POST({})),
    },

    // ── dsh 宿主壳 domain (/dsh/*, crates/server handlers/dsh.rs).
    dsh: {
      open: (force?: boolean) =>
        call<DshOpenResult>(baseUrl, '/dsh/open', POST(force ? { force: true } : {})),
      restart: () => call<DshRestartResult>(baseUrl, '/dsh/restart', POST({})),
      getVersionTask: () => call<DshVersionTaskResult>(baseUrl, '/dsh/version-task', POST({})),
      cancelVersionTask: () => call<boolean>(baseUrl, '/dsh/cancel-version-task', POST({})),
      getVersionStatus: () => call<DshVersionStatus>(baseUrl, '/dsh/get-version-status', POST({})),
      getVersionCatalog: () => call<DshVersionCatalog>(baseUrl, '/dsh/version-catalog', POST({})),
      installVersion: (version: string, select?: boolean) =>
        call<string>(baseUrl, '/dsh/install-version', POST({ version, select })),
      update: () => call<string>(baseUrl, '/dsh/update', POST({})),
      revert: (version: string) => call<string>(baseUrl, '/dsh/revert', POST({ version })),
      uninstall: (version: string) => call<boolean>(baseUrl, '/dsh/uninstall', POST({ version })),
      reinstall: () => call<string>(baseUrl, '/dsh/reinstall', POST({})),
      getSourceStatus: (force?: boolean) =>
        call<DshSourceStatus>(baseUrl, '/dsh/source-status', POST(force ? { force: true } : {})),
      getRunning: () => call<DshRunningResult>(baseUrl, '/dsh/running', POST({})),
      getSettingsSnapshot: () =>
        call<DshSettingsSnapshot>(baseUrl, '/dsh/settings-snapshot', POST({})),
      saveSourceConfig: (config: DshSourceConfig) =>
        call<boolean>(baseUrl, '/dsh/source-config', POST(config)),
      testSource: (url: string) => call<DshTestResult>(baseUrl, '/dsh/test-source', POST({ url })),
    },

    // ── OpenCode CLI harness domain (/opencode/*, crates/server handlers/harness.rs).
    opencode: {
      getVersionTask: () => call<DshVersionTaskResult>(baseUrl, '/opencode/version-task', POST({})),
      cancelVersionTask: () => call<boolean>(baseUrl, '/opencode/cancel-version-task', POST({})),
      getVersionStatus: (options?: { localOnly?: boolean }) =>
        call<DshVersionStatus>(
          baseUrl,
          '/opencode/get-version-status',
          POST({
            localOnly: options?.localOnly === true,
          }),
        ),
      getVersionCatalog: () =>
        call<DshVersionCatalog>(baseUrl, '/opencode/version-catalog', POST({})),
      installVersion: (version: string, select?: boolean) =>
        call<string>(baseUrl, '/opencode/install-version', POST({ version, select })),
      update: () => call<string>(baseUrl, '/opencode/update', POST({})),
      revert: (version: string) => call<string>(baseUrl, '/opencode/revert', POST({ version })),
      uninstall: (version: string) =>
        call<boolean>(baseUrl, '/opencode/uninstall', POST({ version })),
      reinstall: () => call<string>(baseUrl, '/opencode/reinstall', POST({})),
      getSourceStatus: () =>
        call<OpencodeSourceStatus>(baseUrl, '/opencode/source-status', POST({})),
      saveVersionSource: (mode) =>
        call<boolean>(baseUrl, '/opencode/version-source', POST({ mode })),
      setIsolatedSessionDb: (enabled) =>
        call<boolean>(baseUrl, '/opencode/isolated-session-db', POST({ enabled })),
    },

    // ── env 环境依赖 domain (`GET /env/status` + `POST /env/*`,
    // crates/server handlers/env.rs). 请求体与 Task 2 锁定的后端口径一致：
    // install `{ dep, version? }`、select-source `{ dep, mode }`、
    // set-custom-path `{ dep, path }`、recheck `{ deps?: string[] }`（空数组/缺省
    // 即全量重检，返回合并后的 EnvStatus——行级/块级刷新据此只更新本块）。
    env: {
      getStatus: () => call<EnvStatus>(baseUrl, '/env/status', GET()),
      install: (dep: string, version?: string) =>
        call<{ started: boolean }>(baseUrl, '/env/install', POST({ dep, version })),
      uninstall: (dep: string, version?: string) =>
        call<{ started: boolean }>(baseUrl, '/env/uninstall', POST({ dep, version })),
      selectSource: (dep: string, mode: EnvSourceMode) =>
        call<boolean>(baseUrl, '/env/select-source', POST({ dep, mode })),
      setCustomPath: (dep: string, path: string) =>
        call<boolean>(baseUrl, '/env/set-custom-path', POST({ dep, path })),
      recheck: (deps?: string[]) =>
        call<EnvStatus>(
          baseUrl,
          '/env/recheck',
          POST(deps !== undefined && deps.length > 0 ? { deps } : {}),
        ),
      detectWsl: () => call<WslDetectionResult>(baseUrl, '/env/wsl-detect', POST({})),
    } satisfies EnvBridge,

    // ── Workspace domain (workspace_* + sidebar + git + git-vis).
    patch: {
      getPatchSet: (patchSetId: string) =>
        call<PatchSet | undefined>(baseUrl, `/patch/${patchSetId}`, GET()),
      setHunkDecision: (input: {
        patchSetId: string;
        hunkId: string;
        decision: 'pending' | 'accepted' | 'rejected';
      }) => call<PatchSet>(baseUrl, '/patch/hunk-decision', POST(input)),
      applyPatchSet: (patchSetId: string) =>
        call<PatchApplicationResult>(baseUrl, '/patch/apply', POST({ patchSetId })),
      rollbackPatchSet: (patchSetId: string) =>
        call<PatchSet>(baseUrl, '/patch/rollback', POST({ patchSetId })),
    },

    // ── Snapshot domain.
    snapshot: {
      createSnapshot: (params: {
        workspaceId: string;
        workspaceRoot: string;
        messageId: string;
        sessionId: string;
      }) => call<SnapshotRecord>(baseUrl, '/snapshot/create', POST(params)),
      listSnapshots: (workspaceId: string, workspaceRoot: string) =>
        call<SnapshotRecord[]>(baseUrl, '/snapshot/list', POST({ workspaceId, workspaceRoot })),
      revertToSnapshot: (workspaceId: string, workspaceRoot: string, snapshotId: string) =>
        call<RevertResult>(
          baseUrl,
          '/snapshot/revert',
          POST({ workspaceId, workspaceRoot, snapshotId }),
        ),
      pruneSnapshots: (workspaceId: string, workspaceRoot: string) =>
        call<number>(baseUrl, '/snapshot/prune', POST({ workspaceId, workspaceRoot })),
    },

    // ── Plugin domain (APS registry; import needs a desktop folder picker).
    plugin: {
      list: () => call<PluginSummary[]>(baseUrl, '/plugin/list', GET()),
      listBuiltin: () => call<BuiltinPluginEntry[]>(baseUrl, '/plugin/builtin', GET()),
      restore: (id: string) => call<PluginSummary>(baseUrl, '/plugin/restore', POST({ id })),
      importFolder: (sourcePath: string) =>
        call<PluginSummary>(baseUrl, '/plugin/import', POST({ sourcePath })),
      setStatus: (id: string, status: string) =>
        call<PluginSummary>(baseUrl, '/plugin/status', POST({ id, status })),
      setGrants: (id: string, grants: string[]) =>
        call<PluginSummary>(baseUrl, '/plugin/grants', POST({ id, grants })),
      uninstall: (id: string) => call<void>(baseUrl, '/plugin/uninstall', POST({ id })),
      readStorage: (id: string, key: string) =>
        call<string | null>(baseUrl, '/plugin/storage/get', POST({ id, key })),
      writeStorage: (id: string, key: string, value: string) =>
        call<void>(baseUrl, '/plugin/storage/set', POST({ id, key, value })),
      deleteStorage: (id: string, key: string) =>
        call<boolean>(baseUrl, '/plugin/storage/delete', POST({ id, key })),
      clearStorage: (id: string) => call<number>(baseUrl, '/plugin/storage/clear', POST({ id })),
      // 浏览器模式没有 WebView 注入通道：明确回 NOT_SUPPORTED，不假装成功。
      injectContent: async () => notSupportedInjection(),
      // 标签页激活切换与配置推送同样依赖 WebView 注入通道，沿用同一形状与文案。
      toggleActivation: async () => notSupportedInjection(),
      pushConfig: async () => notSupportedInjection(),
      // 没有可激活的标签页时自然就是空表，不必报错让界面处理。
      activePluginsForTab: async () => ({ ok: true, data: [] }),
      // 浏览器模式不可用的能力（与上面的 injectContent 判定同源）：内容脚本注入。
      capabilityUnsupportedReason: (capabilityId: string) =>
        capabilityId === 'browser.contentScript' ? 'NOT_SUPPORTED_IN_BROWSER' : null,
      panelUrl: (pluginId: string, entry: string) =>
        `${baseUrl}/plugin-asset?id=${encodeURIComponent(pluginId)}&path=${encodeURIComponent(entry)}`,
      // 这份规范是桌面壳自带的本地文件（编译期嵌入 + 写数据根），浏览器端没有宿主
      // 文件系统可打开，明确回 NOT_SUPPORTED 而不是伪造路径。
      localSpecDoc: async () => ({
        ok: false,
        error: {
          code: 'NOT_SUPPORTED',
          message:
            '[httpBridge] browser mode has no local plugin spec file; use the desktop app to open it in the file panel.',
        },
      }),
    },

    // ── GitHub / CI domain (token is write-only — set/clear/has only).
    github: {
      getStatus: (config) => call<CiStatusSnapshot>(baseUrl, '/ci/status', POST(config)),
      getStatusWithoutToken: (owner: string, repo: string, branch: string) =>
        call<CiStatusSnapshot>(baseUrl, '/ci/status-without-token', POST({ owner, repo, branch })),
      setAccessToken: (token: string) =>
        call<boolean>(baseUrl, '/ci/access-token', POST({ token })),
      clearAccessToken: () => call<boolean>(baseUrl, '/ci/access-token/clear', POST({})),
      hasAccessToken: () => call<boolean>(baseUrl, '/ci/access-token/has', POST({})),
      getJobLogs: (config, runId) =>
        call<Record<number, string>>(baseUrl, '/ci/job-logs', POST({ config, runId })),
    },

    // ── Reference domain.
    reference: {
      listReferences: (dataDir: string) =>
        call<ReferenceConfig[]>(baseUrl, '/reference/list', POST({ dataDir })),
      addReference: (dataDir: string, reference: ReferenceConfig) =>
        call<ReferenceConfig[]>(baseUrl, '/reference/add', POST({ dataDir, reference })),
      removeReference: (dataDir: string, name: string) =>
        call<ReferenceConfig[]>(baseUrl, '/reference/remove', POST({ dataDir, name })),
      getReferencesPrompt: (dataDir: string) =>
        call<string>(baseUrl, '/reference/prompt', POST({ dataDir })),
    },

    // ── Durable-session domain.
    durable: {
      registerDurableSession: (sessionId: string, runId: string) =>
        call<void>(baseUrl, '/durable/register', POST({ sessionId, runId })),
      heartbeatDurableSession: (sessionId: string) =>
        call<void>(baseUrl, '/durable/heartbeat', POST({ sessionId })),
      findCrashedSessions: () => call<DurableSessionState[]>(baseUrl, '/durable/crashed', POST({})),
      recoverSession: (sessionId: string) =>
        call<boolean>(baseUrl, '/durable/recover', POST({ sessionId })),
    },

    // ── 通用「另存为」：壳层能力，ad-server 无对应路由。
    // 桌面由 tauri-bridge 用 Tauri invoke 覆盖，浏览器预览由 preview-bridge 走
    // dev 预览服务覆盖（同 workspace.pickDirectory 的处理）。
    fileSave: {
      saveToFile: async () => notSupported<FileSaveResult>('fileSave.saveToFile'),
    } as FileSaveBridge,

    // ── Clipboard domain.
    clipboard: {
      list: (limit?: number) =>
        call<ClipboardItem[]>(
          baseUrl,
          '/clipboard/list' + (limit != null ? `?limit=${limit}` : ''),
          GET(),
        ),
      remove: (id: string) => call<boolean>(baseUrl, '/clipboard/remove', POST({ id })),
      clear: () => call<number>(baseUrl, '/clipboard/clear', POST({})),
      write: (id: string) => call<boolean>(baseUrl, '/clipboard/write', POST({ id })),
      update: (id: string, content: string) =>
        call<ClipboardItem>(baseUrl, '/clipboard/update', POST({ id, content })),
      exportUrl: (id: string) => `${baseUrl}/clipboard/export?id=${encodeURIComponent(id)}`,
      getThumbUrl: (thumbPath: string) => clipboardAssetUrl(baseUrl, 'thumb', thumbPath),
      getImageUrl: (imagePath: string) => clipboardAssetUrl(baseUrl, 'image', imagePath),
      getHtmlUrl: (htmlPath: string) => clipboardAssetUrl(baseUrl, 'html', htmlPath),
      getRtfUrl: (rtfPath: string) => clipboardAssetUrl(baseUrl, 'rtf', rtfPath),
      onChanged: (listener: () => void) => getWorkspaceEvents().onClipboardChanged(listener),
    } satisfies ClipboardBridge,

    // ── Translation domain（端侧离线翻译；推理在宿主进程内完成）。
    translate: {
      status: () => call<TranslateStatus>(baseUrl, '/translate/status', GET()),
      install: (source: string, target: string) =>
        call<{ installed: boolean; alreadyInstalled: boolean }>(
          baseUrl,
          '/translate/install',
          POST({ source, target }),
        ),
      uninstall: (source: string, target: string) =>
        call<{ removed: boolean }>(baseUrl, '/translate/uninstall', POST({ source, target })),
    } satisfies TranslateBridge,

    // ── System-monitor domain.
    systemMonitor: {
      snapshot: () => call<SystemSnapshot>(baseUrl, '/sysmon/snapshot', GET()),
    } satisfies SystemMonitorBridge,

    // ── App self-update: no ad-server route exists and the browser has no
    // installable body to replace, so check/staged/download/install are all
    // NOT_SUPPORTED here.
    // The desktop shell overrides it with `createTauriUpdateBridge()`; the
    // preview/mock bridges use the same shared unsupported implementation.
    update: createUnsupportedUpdateBridge(),

    // ── 系统媒体卡片：桌面由 Rust SMTC 实现（`createTauriMediaSessionBridge`），
    // 浏览器模式由标准 `navigator.mediaSession` 承担，这里用共享的不支持端实现。
    mediaSession: createUnsupportedMediaSessionBridge(),

    // ── Storage domain (crates/server/src/handlers/storage.rs). B5: no
    // `/storage/restart-backend` route exists — adl-server never restarts
    // itself, and the browser cannot restart the host process, so `restartApp`
    // is a `NOT_SUPPORTED` fallback (the desktop shell overrides it with
    // `app_restart`). The body nesting matches the locked Task 2 contract:
    // preflight `{ patch }`, set-paths `{ patch, applyNow }`; status /
    // scan-foreign / cancel-pending take no body.
    storage: {
      getStatus: () => call<StorageStatus>(baseUrl, '/storage/status', POST({})),
      scanForeign: () => call<StorageForeignScan[]>(baseUrl, '/storage/scan-foreign', POST({})),
      preflight: (patch) => call<StoragePreflight>(baseUrl, '/storage/preflight', POST({ patch })),
      setPaths: (patch, applyNow) =>
        call<StorageApplyResult>(baseUrl, '/storage/set-paths', POST({ patch, applyNow })),
      cancelPending: () => call<void>(baseUrl, '/storage/cancel-pending', POST({})),
      restartApp: () => taskNotSupported<void>('storage.restartApp'),
      // 工作区树缓存（`StorageBridge` 三方法）：路由见
      // `crates/server/src/router.rs`（`/storage/tree-cache/*`）与
      // `crates/server/src/handlers/storage.rs`，Tauri 命令见 `commands/storage.rs`。
      getTreeCacheStats: () => call<TreeCacheStats>(baseUrl, '/storage/tree-cache/stats', POST({})),
      setTreeCacheOptions: (opts: TreeCacheOptions) =>
        call<void>(baseUrl, '/storage/tree-cache/options', POST(opts)),
      clearTreeCache: () => call<void>(baseUrl, '/storage/tree-cache/clear', POST({})),
    } satisfies StorageBridge,
  };
}
