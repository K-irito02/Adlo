/**
 * Static preview server and config injection for the Rune wasm32 browser preview.
 *
 * The preview server binds loopback on an ephemeral port and injects this run's
 * isolated `adl-server` URL into served HTML. Each dev run gets its own origin,
 * data dir, server port and preview port; separate worktrees use distinct
 * origins and backends.
 */
import fs from "node:fs";
import http from "node:http";
import path from "node:path";

const MIME_TYPES = new Map([
  [".html", "text/html; charset=utf-8"],
  [".js", "text/javascript; charset=utf-8"],
  [".mjs", "text/javascript; charset=utf-8"],
  [".css", "text/css; charset=utf-8"],
  [".json", "application/json; charset=utf-8"],
  [".map", "application/json; charset=utf-8"],
  [".wasm", "application/wasm"],
  [".svg", "image/svg+xml"],
  [".png", "image/png"],
  [".jpg", "image/jpeg"],
  [".jpeg", "image/jpeg"],
  [".gif", "image/gif"],
  [".webp", "image/webp"],
  [".ico", "image/x-icon"],
  [".ttf", "font/ttf"],
  [".otf", "font/otf"],
  [".woff", "font/woff"],
  [".woff2", "font/woff2"],
  [".txt", "text/plain; charset=utf-8"],
]);

const NO_STORE = "no-store";

/** Inject the run-scoped server URL into an HTML document before its module scripts run. */
export function injectPreviewConfig(html, { serverUrl, instanceId = null } = {}) {
  const assignments = ["window.__ADL_WEB_PREVIEW__ = true;"];
  if (serverUrl) {
    assignments.push(`window.__ADL_SERVER_URL__ = ${JSON.stringify(serverUrl)};`);
  }
  if (instanceId) {
    assignments.push(`window.__ADL_INSTANCE_ID__ = ${JSON.stringify(instanceId)};`);
  }
  const script = `<script>${assignments.join("")}</script>`;
  if (/<head[^>]*>/i.test(html)) {
    return html.replace(/<head[^>]*>/i, (head) => `${head}${script}`);
  }
  return `${script}${html}`;
}

function writePreviewLog(log, line) {
  if (typeof log === "function") {
    log(`${line}\n`);
  }
}

/**
 * Serve a built Rune web bundle on loopback.
 *
 * @param {{
 *   outDir: string,
 *   serverUrl: string,
 *   instanceId?: string | null,
 *   host?: string,
 *   port?: number,
 *   log?: (chunk: string) => void,
 * }} options
 */
export function startPreviewServer({
  outDir,
  serverUrl,
  instanceId = null,
  host = "127.0.0.1",
  port = 0,
  log = () => {},
}) {
  const root = path.resolve(outDir);
  return new Promise((resolve, reject) => {
    const server = http.createServer((request, response) => {
      const method = request.method ?? "GET";
      if (method !== "GET" && method !== "HEAD") {
        response.writeHead(405, {
          "content-type": "text/plain; charset=utf-8",
          "cache-control": NO_STORE,
          allow: "GET, HEAD",
        });
        response.end("Method Not Allowed");
        return;
      }
      let pathname;
      try {
        pathname = decodeURIComponent(new URL(request.url ?? "/", "http://127.0.0.1").pathname);
      } catch {
        response.writeHead(400, {
          "content-type": "text/plain; charset=utf-8",
          "cache-control": NO_STORE,
        });
        response.end("Bad Request");
        return;
      }
      if (pathname === "/") {
        pathname = "/index.html";
      }
      const absolute = path.resolve(root, pathname.replace(/^\/+/, ""));
      if (absolute !== root && !absolute.startsWith(root + path.sep)) {
        response.writeHead(403, {
          "content-type": "text/plain; charset=utf-8",
          "cache-control": NO_STORE,
        });
        response.end("Forbidden");
        writePreviewLog(log, `${method} ${pathname} 403`);
        return;
      }
      fs.readFile(absolute, (error, data) => {
        if (error) {
          response.writeHead(404, {
            "content-type": "text/plain; charset=utf-8",
            "cache-control": NO_STORE,
          });
          response.end("Not Found");
          writePreviewLog(log, `${method} ${pathname} 404`);
          return;
        }
        const extension = path.extname(absolute).toLowerCase();
        let body = data;
        if (extension === ".html") {
          body = Buffer.from(
            injectPreviewConfig(data.toString("utf8"), { serverUrl, instanceId }),
            "utf8",
          );
        }
        response.writeHead(200, {
          "content-type": MIME_TYPES.get(extension) ?? "application/octet-stream",
          "cache-control": NO_STORE,
          "content-length": body.length,
        });
        if (method === "HEAD") {
          response.end();
        } else {
          response.end(body);
        }
        writePreviewLog(log, `${method} ${pathname} 200`);
      });
    });
    server.once("error", reject);
    server.listen(port, host, () => {
      server.off("error", reject);
      const address = server.address();
      const actualPort = typeof address === "object" && address ? address.port : port;
      const url = `http://${host}:${actualPort}/`;
      writePreviewLog(log, `[web-preview] listening ${url} out=${root}\n`);
      resolve({
        server,
        url,
        host,
        port: actualPort,
        outDir: root,
        close: () =>
          new Promise((resolveClose) => {
            server.close(() => resolveClose());
            if (typeof server.closeAllConnections === "function") {
              server.closeAllConnections();
            }
          }),
      });
    });
  });
}
