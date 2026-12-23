/**
 * Review snapshot incremental state (used by review-snapshot and check:changed
 * --since-state). The state stores content hashes of every file changed at a
 * snapshot rev, so the next rev can run static gates only on files whose
 * contents actually changed since that snapshot (including untracked files,
 * which a plain `--base <commit>` cannot represent before commit).
 */
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import path from "node:path";

export const REVIEW_STATE_VERSION = 1;

/** SHA-256 of a file's bytes, or null when the path is missing / not a file. */
export function fileDigest(filePath) {
  try {
    if (!statSync(filePath).isFile()) return null;
    return createHash("sha256").update(readFileSync(filePath)).digest("hex");
  } catch {
    return null;
  }
}

export function buildReviewState({ repoRoot, base, files, recordedAt = new Date().toISOString() }) {
  const hashes = {};
  for (const file of [...new Set(files)].sort()) {
    hashes[file] = fileDigest(path.join(repoRoot, file));
  }
  return { version: REVIEW_STATE_VERSION, base, recordedAt, files: hashes };
}

export function writeReviewState(filePath, state) {
  mkdirSync(path.dirname(filePath), { recursive: true });
  writeFileSync(filePath, `${JSON.stringify(state, null, 2)}\n`, "utf8");
  return filePath;
}

export function parseReviewState(text) {
  let parsed;
  try {
    parsed = JSON.parse(text);
  } catch (error) {
    throw new Error(`invalid review state JSON: ${error.message}`);
  }
  if (
    !parsed ||
    typeof parsed !== "object" ||
    parsed.version !== REVIEW_STATE_VERSION ||
    !parsed.files ||
    typeof parsed.files !== "object" ||
    Array.isArray(parsed.files)
  ) {
    throw new Error("invalid review state: expected {version:1, files:{...}}");
  }
  for (const [file, hash] of Object.entries(parsed.files)) {
    if (hash !== null && typeof hash !== "string") {
      throw new Error(`invalid review state hash for ${file}`);
    }
  }
  return parsed;
}

export function readReviewState(filePath) {
  let text;
  try {
    text = readFileSync(filePath, "utf8");
  } catch (error) {
    throw new Error(`failed to read review state ${filePath}: ${error.message}`);
  }
  return parseReviewState(text);
}

/**
 * Select workspace files whose content differs from the previous snapshot.
 * `currentFiles` is the current diff-vs-base file set (for newly added files);
 * files only in the previous state are still checked so reverts/deletions are
 * noticed. Deleted files are returned separately and not sent to lint gates.
 */
export function selectChangedSinceState({ repoRoot, state, currentFiles = [] }) {
  const previous = state.files ?? {};
  const candidates = new Set([...Object.keys(previous), ...currentFiles]);
  const changedFiles = [];
  const unchangedFiles = [];
  const deletedFiles = [];
  for (const file of [...candidates].sort()) {
    const current = fileDigest(path.join(repoRoot, file));
    const hadPrevious = Object.hasOwn(previous, file);
    const prior = hadPrevious ? previous[file] : undefined;
    if (current === null) {
      if (hadPrevious && prior !== null) deletedFiles.push(file);
      continue;
    }
    if (hadPrevious && current === prior) {
      unchangedFiles.push(file);
    } else {
      changedFiles.push(file);
    }
  }
  return { changedFiles, unchangedFiles, deletedFiles };
}
