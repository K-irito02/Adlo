import fs from "node:fs";
import process from "node:process";

/** Resolve the local Edge/Chrome executable; explicit env override wins over platform candidates. */
export function resolveBrowserPath(env = process.env) {
  const explicit = env.ADL_PROBE_BROWSER || env.EDGE_PATH || env.CHROME_PATH;
  if (explicit && fs.existsSync(explicit)) return explicit;
  const candidates =
    process.platform === "win32"
      ? [
          "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
          "C:/Program Files/Microsoft/Edge/Application/msedge.exe",
          "C:/Program Files/Google/Chrome/Application/chrome.exe",
          "C:/Program Files (x86)/Google/Chrome/Application/chrome.exe",
        ]
      : process.platform === "darwin"
        ? [
            "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
          ]
        : ["/usr/bin/microsoft-edge", "/usr/bin/google-chrome", "/usr/bin/chromium"];
  return candidates.find((candidate) => fs.existsSync(candidate)) ?? "";
}
