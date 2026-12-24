/**
 * Shared OS probes for dev tooling: TCP reachability, instance token fetch and
 * the Windows listener table. Callers inject `createConnection` / `fetchImpl` /
 * `runner` in tests so probes run without real sockets or `netstat`.
 */
import net from "node:net";
import { spawnSync } from "node:child_process";

/** Resolve true when a TCP connection to host:port connects within timeoutMs. */
export function isPortOpen(
  host,
  port,
  { timeoutMs = 300, createConnection = net.createConnection } = {},
) {
  return new Promise((resolve) => {
    let socket;
    let settled = false;
    const finish = (open) => {
      if (settled) {
        return;
      }
      settled = true;
      try {
        socket?.destroy();
      } catch {
        // socket already closed
      }
      resolve(open);
    };
    try {
      socket = createConnection({ host, port });
    } catch {
      finish(false);
      return;
    }
    socket.setTimeout(timeoutMs);
    socket.once("connect", () => finish(true));
    socket.once("timeout", () => finish(false));
    socket.once("error", () => finish(false));
  });
}

/**
 * Fetch a trimmed instance token from `url`, folding non-2xx and network errors
 * to `null`. An empty 2xx body returns `null` when `emptyAsNull` is true (default)
 * and `""` when false (callers that treat any 2xx response as "someone answered").
 */
export async function readToken(
  url,
  { timeoutMs = 1000, fetchImpl = fetch, emptyAsNull = true } = {},
) {
  try {
    const response = await fetchImpl(url, { signal: AbortSignal.timeout(timeoutMs) });
    if (!response?.ok) {
      return null;
    }
    const text = String(await response.text()).trim();
    if (text) {
      return text;
    }
    return emptyAsNull ? null : "";
  } catch {
    return null;
  }
}

function localPort(endpoint) {
  const index = endpoint.lastIndexOf(":");
  if (index < 0) {
    return null;
  }
  const port = Number(endpoint.slice(index + 1));
  return Number.isInteger(port) && port > 0 ? port : null;
}

function parseListenerTable(text) {
  const pids = new Map();
  for (const raw of String(text ?? "").split(/\r?\n/)) {
    const columns = raw.trim().split(/\s+/);
    if (columns.length < 5) {
      continue;
    }
    const [proto, local, , state, pid] = columns;
    if (proto.toUpperCase() !== "TCP" || state.toUpperCase() !== "LISTENING") {
      continue;
    }
    if (!/^\d+$/.test(pid)) {
      continue;
    }
    const port = localPort(local);
    if (port === null || pids.has(port)) {
      continue;
    }
    pids.set(port, pid);
  }
  return pids;
}

/**
 * Resolve PIDs for the requested listening ports from one Windows `netstat`
 * snapshot. Returns an empty map when `ports` is empty or off Windows; callers
 * that pass only ports already detected as listening pay the snapshot only when
 * at least one listener was found.
 */
export function readListenerPids(ports, { platform = process.platform, runner = spawnSync } = {}) {
  const wanted = new Set(
    (Array.isArray(ports) ? ports : [])
      .map(Number)
      .filter((port) => Number.isInteger(port) && port > 0),
  );
  if (platform !== "win32" || wanted.size === 0) {
    return new Map();
  }
  let result;
  try {
    result = runner("netstat", ["-ano", "-p", "TCP"], { encoding: "utf8" });
  } catch {
    return new Map();
  }
  if (!result || result.status !== 0 || result.stdout == null) {
    return new Map();
  }
  const stdout = Buffer.isBuffer(result.stdout)
    ? result.stdout.toString("utf8")
    : String(result.stdout);
  const all = parseListenerTable(stdout);
  const filtered = new Map();
  for (const port of wanted) {
    if (all.has(port)) {
      filtered.set(port, all.get(port));
    }
  }
  return filtered;
}

/**
 * Probe two port ranges and resolve every open port's PID from one listener
 * snapshot. `dev-status` passes the dev-frontend ports and prototype ports;
 * `isOpenImpl` / `listenerPids` are injectable for tests.
 */
export async function probeInstancePorts(
  devPorts,
  prototypePorts,
  {
    host = "127.0.0.1",
    timeoutMs = 300,
    isOpenImpl = isPortOpen,
    listenerPids = readListenerPids,
  } = {},
) {
  const collectOpen = async (ports) => {
    const open = [];
    for (const port of ports) {
      if (await isOpenImpl(host, port, { timeoutMs })) {
        open.push(port);
      }
    }
    return open;
  };
  const openDevPorts = await collectOpen(devPorts);
  const openPrototypePorts = await collectOpen(prototypePorts);
  const pids = listenerPids([...openDevPorts, ...openPrototypePorts]);
  return { openDevPorts, openPrototypePorts, pids };
}
