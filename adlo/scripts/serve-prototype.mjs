/**
 * Throwaway-prototype static server.
 *
 * Prototypes live under `adlo/frontend/prototype/<name>/index.html` and link the
 * real app stylesheet (`../../src/styles/index.css`), so the server root MUST be
 * `adlo/frontend/` — do not serve the prototype directory itself.
 *
 * The port is derived per worktree (main 5200, `slot-N` → 5200+N, override
 * `ADL_PROTOTYPE_PORT`) with a clear busy failure (a silent port drift would
 * make "my edit did nothing" debugging look like a code problem). The run registers a marker (`adlo/.adl-instance/prototype-server.json`)
 * and token endpoint so `dev:status` / `dev:stop` / `prototype:stop` can find it.
 *
 * Usage: `pnpm run prototype:serve` (from `adlo/`), Ctrl+C or `pnpm run prototype:stop`.
 */
import { randomUUID } from "node:crypto";
import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";
import { parsePortEnv, preferredPrototypePort } from "./dev-port.mjs";
import { resolveInstance } from "./instance-id.mjs";
import {
  clearInstanceMarker,
  readInstanceMarkerState,
  writeInstanceMarker,
} from "./dev-instance.mjs";
import {
  PROTOTYPE_TOKEN_PATH,
  prototypeMarkerPath,
  shouldClearPrototypeMarker,
} from "./prototype-instance.mjs";

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const FRONTEND_ROOT = path.join(repoRoot, "frontend");
const PROTOTYPE_ROOT = path.join(FRONTEND_ROOT, "prototype");
const instance = resolveInstance({ repoRoot });
const PORT =
  parsePortEnv(process.env.ADL_PROTOTYPE_PORT) ?? preferredPrototypePort(instance.suffix) ?? 5200;
const markerPath = prototypeMarkerPath(repoRoot, instance.stateDir);
const token = randomUUID();
let markerWritten = null;
let closing = false;

const MIME = {
  ".html": "text/html; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".mjs": "text/javascript; charset=utf-8",
  ".json": "application/json; charset=utf-8",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".jpg": "image/jpeg",
  ".jpeg": "image/jpeg",
  ".webp": "image/webp",
  ".woff2": "font/woff2",
};

function listPrototypes() {
  if (!fs.existsSync(PROTOTYPE_ROOT)) {
    return [];
  }
  return fs
    .readdirSync(PROTOTYPE_ROOT, { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map((entry) => entry.name)
    .filter((name) => fs.existsSync(path.join(PROTOTYPE_ROOT, name, "index.html")));
}

function cleanupMarker() {
  if (!markerWritten) {
    return;
  }
  const current = readInstanceMarkerState(markerPath);
  if (current.status === "ok" && shouldClearPrototypeMarker(markerWritten, current.marker)) {
    clearInstanceMarker(markerPath);
  }
}

function shutdown(exitCode = 0) {
  if (closing) {
    return;
  }
  closing = true;
  const finish = () => {
    cleanupMarker();
    process.exit(exitCode);
  };
  server.close(() => finish());
  setTimeout(finish, 500).unref();
}

const server = http.createServer((req, res) => {
  const url = new URL(req.url ?? "/", `http://127.0.0.1:${PORT}`);
  const pathname = decodeURIComponent(url.pathname);

  if (pathname === PROTOTYPE_TOKEN_PATH) {
    res.writeHead(200, { "Content-Type": "text/plain; charset=utf-8" });
    res.end(token);
    return;
  }

  if (pathname === "/" || pathname === "/prototype" || pathname === "/prototype/") {
    const names = listPrototypes();
    const body = names.length
      ? `<ul>${names.map((n) => `<li><a href="/prototype/${n}/index.html">${n}</a></li>`).join("")}</ul>`
      : "<p>No prototypes found under <code>adlo/frontend/prototype/</code>.</p>";
    res.writeHead(200, { "Content-Type": "text/html; charset=utf-8" });
    res.end(`<!doctype html><meta charset="utf-8"><title>prototypes</title>${body}`);
    return;
  }

  const absolute = path.resolve(FRONTEND_ROOT, `.${pathname}`);
  if (!absolute.startsWith(FRONTEND_ROOT)) {
    res.writeHead(403).end("forbidden");
    return;
  }
  fs.readFile(absolute, (error, data) => {
    if (error) {
      res.writeHead(404).end("not found");
      return;
    }
    res.writeHead(200, {
      "Content-Type": MIME[path.extname(absolute)] ?? "application/octet-stream",
    });
    res.end(data);
  });
});

server.on("error", (error) => {
  if (error.code === "EADDRINUSE") {
    console.error(
      `[prototype] port ${PORT} is busy — stop the other server first ` +
        "(run `pnpm run prototype:stop` or check `pnpm run dev:status`; no silent port drift).",
    );
    process.exit(1);
  }
  console.error(`[prototype] server error: ${String(error)}`);
  process.exit(1);
});

server.listen(PORT, "127.0.0.1", () => {
  markerWritten = {
    mode: "prototype",
    port: PORT,
    pid: process.pid,
    token,
    url: `http://127.0.0.1:${PORT}/`,
    startedAt: new Date().toISOString(),
  };
  try {
    writeInstanceMarker(markerPath, markerWritten);
  } catch (error) {
    console.warn(
      `[prototype] failed to write marker ${markerPath}: ${error instanceof Error ? error.message : String(error)}`,
    );
    markerWritten = null;
  }
  console.log(`[prototype] serving adlo/frontend on http://127.0.0.1:${PORT}/`);
  console.log(
    `[prototype] url=http://127.0.0.1:${PORT}/ token=${token.slice(0, 8)} pid=${process.pid}`,
  );
  for (const name of listPrototypes()) {
    console.log(`[prototype]   http://127.0.0.1:${PORT}/prototype/${name}/index.html`);
  }
  console.log("[prototype] Ctrl+C to stop");
});

process.on("SIGINT", () => shutdown(0));
process.on("SIGTERM", () => shutdown(0));
