/** 发布后自检用的 fetch 重试：只对 HTTP 非 2xx 重试（CDN 缓存 404），网络错误立即报错。 */

export const DEFAULT_FETCH_ATTEMPTS = 6;
export const DEFAULT_FETCH_DELAY_MS = 20_000;

const NETWORK_ERROR_HINT =
  "Node fetch 不会自动读取 git http.proxy；release 脚本会自动按 git 代理重启，" +
  "若仍失败请设置 HTTPS_PROXY / HTTP_PROXY 并确保 NODE_USE_ENV_PROXY=1 后重跑";

/** 把 `fetch failed` 展开成含底层错误码与代理提示的可操作消息。 */
export function formatFetchFailure(error) {
  const causeCode = error?.cause?.code ?? error?.code ?? "";
  const message = error instanceof Error ? error.message : String(error);
  const detail = causeCode ? `${message} (${causeCode})` : message;
  return `${detail}。${NETWORK_ERROR_HINT}`;
}

function defaultSleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

/**
 * 重试直到响应 ok。
 * - HTTP 非 2xx：按 delayMs 重试（发布后 GitHub `releases/latest` 可能缓存发布前 404）；
 * - fetch 抛错（DNS/代理/超时）：不重试，立即抛出带代理提示的错误，避免白等 6 轮。
 */
export async function fetchWithRetry(
  url,
  options = {},
  {
    attempts = DEFAULT_FETCH_ATTEMPTS,
    delayMs = DEFAULT_FETCH_DELAY_MS,
    fetchImpl = fetch,
    sleep = defaultSleep,
  } = {},
) {
  let lastStatus = "unknown error";
  for (let attempt = 1; attempt <= attempts; attempt += 1) {
    let response;
    try {
      response = await fetchImpl(url, { redirect: "follow", ...options });
    } catch (error) {
      throw new Error(formatFetchFailure(error));
    }
    if (response.ok) {
      return response;
    }
    lastStatus = `HTTP ${response.status}`;
    if (attempt < attempts) {
      await sleep(delayMs);
    }
  }
  throw new Error(lastStatus);
}
