// Pure helpers for live evidence runs: naming, mark parsing, assertion
// evaluation and declarative spec validation. No process or filesystem I/O.

import { isDeepStrictEqual } from 'node:util';

export const ARTIFACTS = ['png', 'tree', 'ui-state', 'sessions', 'workspaces', 'current', 'log'];

export const ARTIFACT_EXTENSIONS = {
  png: '.png',
  tree: '.tree.json',
  'ui-state': '.ui-state.json',
  sessions: '.sessions.json',
  workspaces: '.workspaces.json',
  current: '.current.json',
  log: '.log',
};

const ARTIFACT_ALIASES = new Map([
  ['png', 'png'],
  ['snap', 'png'],
  ['.png', 'png'],
  ['tree', 'tree'],
  ['tree.json', 'tree'],
  ['.tree.json', 'tree'],
  ['ui-state', 'ui-state'],
  ['ui_state', 'ui-state'],
  ['uiState', 'ui-state'],
  ['ui-state.json', 'ui-state'],
  ['.ui-state.json', 'ui-state'],
  ['sessions', 'sessions'],
  ['pty', 'sessions'],
  ['sessions.json', 'sessions'],
  ['.sessions.json', 'sessions'],
  ['workspaces', 'workspaces'],
  ['workspace', 'workspaces'],
  ['workspaces.json', 'workspaces'],
  ['.workspaces.json', 'workspaces'],
  ['current', 'current'],
  ['current.json', 'current'],
  ['.current.json', 'current'],
  ['log', 'log'],
  ['log.json', 'log'],
  ['.log', 'log'],
]);

const THEMES = new Set(['dark', 'light']);

function isPlainObject(value) {
  return value !== null && typeof value === 'object' && !Array.isArray(value);
}

function check(ok, message, name) {
  return { ok: Boolean(ok), name: name || message, message };
}

export function normalizeArtifactName(value) {
  if (typeof value !== 'string' || value.trim() === '') {
    throw new Error(`artifact name must be a non-empty string, received ${JSON.stringify(value)}`);
  }
  const kind = ARTIFACT_ALIASES.get(value.trim());
  if (!kind) {
    throw new Error(
      `unknown artifact ${JSON.stringify(value)} (expected one of: ${ARTIFACTS.join(', ')})`,
    );
  }
  return kind;
}

export function normalizeSuffix(value) {
  if (typeof value !== 'string' || value.length === 0) {
    throw new Error(`variant suffix must be a non-empty string, received ${JSON.stringify(value)}`);
  }
  if (!value.startsWith('-')) {
    throw new Error(`variant suffix must start with "-": ${JSON.stringify(value)}`);
  }
  if (!/^-[A-Za-z0-9][A-Za-z0-9._-]*$/.test(value)) {
    throw new Error(`variant suffix contains unsupported characters: ${JSON.stringify(value)}`);
  }
  return value;
}

export function suffixForTheme(theme) {
  if (!THEMES.has(theme)) {
    throw new Error(`unsupported theme: ${JSON.stringify(theme)} (expected dark or light)`);
  }
  return theme === 'light' ? '-light-live' : '-live';
}

export function artifactFilenames(prefix, suffix) {
  if (typeof prefix !== 'string' || prefix.length === 0) {
    throw new Error('artifact prefix must be a non-empty string');
  }
  if (typeof suffix !== 'string' || suffix.length === 0) {
    throw new Error('artifact suffix must be a non-empty string');
  }
  const filenames = {};
  for (const kind of ARTIFACTS) filenames[kind] = `${prefix}${suffix}${ARTIFACT_EXTENSIONS[kind]}`;
  return filenames;
}

// --- marks -----------------------------------------------------------------

const MARK_RE = /^\s*rune-mark\s+(\S+)\s+(-?\d+(?:\.\d+)?)\s*$/;

export function parseMarks(text) {
  const marks = [];
  for (const line of String(text ?? '').split(/\r?\n/)) {
    const match = MARK_RE.exec(line);
    if (!match) continue;
    const t = Number(match[2]);
    if (!Number.isFinite(t)) continue;
    marks.push({ name: match[1], t });
  }
  return marks;
}

export function markNames(marks) {
  return (marks ?? []).map((mark) => (typeof mark === 'string' ? mark : mark?.name)).filter(Boolean);
}

// --- tree helpers ----------------------------------------------------------

export function treeElements(tree) {
  if (Array.isArray(tree)) return tree;
  if (isPlainObject(tree) && Array.isArray(tree.elements)) return tree.elements;
  return [];
}

function normalizeElementKey(key) {
  return typeof key === 'string' && key.length > 0 ? key : null;
}

export function findElement(tree, key) {
  const wanted = normalizeElementKey(key);
  if (!wanted) return null;
  const elements = treeElements(tree);
  const byKey = elements.find((el) => isPlainObject(el) && el.key === wanted);
  if (byKey) return byKey;
  const byPath = elements.find((el) => isPlainObject(el) && el.path === wanted);
  if (byPath) return byPath;
  const suffix = `/${wanted}`;
  const byPathSuffix = elements.find(
    (el) => isPlainObject(el) && typeof el.path === 'string' && el.path.endsWith(suffix),
  );
  if (byPathSuffix) return byPathSuffix;
  return elements.find((el) => isPlainObject(el) && el.id === wanted) ?? null;
}

export function elementLabel(element) {
  if (!isPlainObject(element)) return null;
  if (typeof element.label === 'string') return element.label;
  if (typeof element.text === 'string') return element.text;
  return null;
}

function normalizeRectValue(raw) {
  if (Array.isArray(raw) && raw.length >= 4 && raw.slice(0, 4).every((n) => Number.isFinite(n))) {
    return { x: raw[0], y: raw[1], width: raw[2], height: raw[3] };
  }
  if (isPlainObject(raw)) {
    if (['x', 'y', 'width', 'height'].every((field) => Number.isFinite(raw[field]))) {
      return { x: raw.x, y: raw.y, width: raw.width, height: raw.height };
    }
    if (['x', 'y', 'w', 'h'].every((field) => Number.isFinite(raw[field]))) {
      return { x: raw.x, y: raw.y, width: raw.w, height: raw.h };
    }
    if (['left', 'top', 'right', 'bottom'].every((field) => Number.isFinite(raw[field]))) {
      return {
        x: raw.left,
        y: raw.top,
        width: raw.right - raw.left,
        height: raw.bottom - raw.top,
      };
    }
  }
  return null;
}

export function elementRect(element) {
  if (!isPlainObject(element)) return null;
  return normalizeRectValue(element.rect ?? element.bounds ?? element.layoutRect);
}

function normalizeElementChecks(value) {
  if (value === undefined || value === null) return [];
  if (typeof value === 'string') return [{ key: value }];
  if (Array.isArray(value)) {
    const out = [];
    for (const item of value) {
      if (typeof item === 'string') out.push({ key: item });
      else if (isPlainObject(item)) {
        const key = normalizeElementKey(item.key ?? item.path);
        if (key) out.push({ ...item, key });
      }
    }
    return out;
  }
  if (isPlainObject(value)) {
    return Object.entries(value).map(([key, extra]) => {
      if (isPlainObject(extra)) return { ...extra, key };
      if (typeof extra === 'string') return { key, label: extra };
      return { key };
    });
  }
  return [];
}

function normalizeRectChecks(value) {
  if (value === undefined || value === null) return [];
  const out = [];
  if (Array.isArray(value)) {
    for (const item of value) {
      if (!isPlainObject(item)) continue;
      const key = normalizeElementKey(item.key ?? item.path);
      if (key) out.push({ ...item, key });
    }
    return out;
  }
  if (isPlainObject(value)) {
    for (const [key, spec] of Object.entries(value)) {
      if (Array.isArray(spec)) out.push({ key, rect: spec });
      else if (isPlainObject(spec)) out.push({ ...spec, key });
    }
  }
  return out;
}

function normalizeLabelChecks(value) {
  if (value === undefined || value === null) return [];
  if (Array.isArray(value)) {
    return value
      .filter((item) => isPlainObject(item) && normalizeElementKey(item.key))
      .map((item) => ({ key: item.key, expected: item.label ?? item.expected ?? item.equals }));
  }
  if (isPlainObject(value)) {
    return Object.entries(value).map(([key, expected]) => ({ key, expected }));
  }
  return [];
}

function isMatcher(expected) {
  return (
    isPlainObject(expected) &&
    Object.keys(expected).length > 0 &&
    Object.keys(expected).every((key) => key.startsWith('$'))
  );
}

function matchExpected(actual, expected, { found = true } = {}) {
  if (isMatcher(expected)) {
    for (const [op, operand] of Object.entries(expected)) {
      if (op === '$equals') {
        if (!found || !isDeepStrictEqual(actual, operand)) {
          return { ok: false, description: `expected $equals ${JSON.stringify(operand)}, got ${found ? JSON.stringify(actual) : 'missing path'}` };
        }
      } else if (op === '$exists') {
        if (Boolean(found) !== Boolean(operand)) {
          return { ok: false, description: `expected $exists ${Boolean(operand)}, path is ${found ? 'present' : 'missing'}` };
        }
      } else if (op === '$notNull') {
        const notNull = found && actual !== null && actual !== undefined;
        if (notNull !== Boolean(operand)) {
          return { ok: false, description: `expected $notNull ${Boolean(operand)}, got ${JSON.stringify(actual)}` };
        }
      } else if (op === '$startsWith') {
        if (!found || typeof actual !== 'string' || !actual.startsWith(String(operand))) {
          return { ok: false, description: `expected string starting with ${JSON.stringify(operand)}, got ${found ? JSON.stringify(actual) : 'missing path'}` };
        }
      } else if (op === '$contains') {
        if (!found || !String(actual ?? '').includes(String(operand))) {
          return { ok: false, description: `expected value containing ${JSON.stringify(operand)}, got ${found ? JSON.stringify(actual) : 'missing path'}` };
        }
      } else if (op === '$regex') {
        const pattern = operand instanceof RegExp ? operand : new RegExp(String(operand));
        if (!found || !pattern.test(String(actual ?? ''))) {
          return { ok: false, description: `expected value matching /${pattern.source}/, got ${found ? JSON.stringify(actual) : 'missing path'}` };
        }
      } else if (op === '$in') {
        if (!found || !Array.isArray(operand) || !operand.some((item) => isDeepStrictEqual(item, actual))) {
          return { ok: false, description: `expected value in ${JSON.stringify(operand)}, got ${found ? JSON.stringify(actual) : 'missing path'}` };
        }
      } else {
        return { ok: false, description: `unknown matcher ${op}` };
      }
    }
    return { ok: true, description: 'matched' };
  }
  if (!found) {
    return { ok: false, description: `missing path (expected ${JSON.stringify(expected)})` };
  }
  if (isDeepStrictEqual(actual, expected)) {
    return { ok: true, description: `= ${JSON.stringify(actual)}` };
  }
  return {
    ok: false,
    description: `expected ${JSON.stringify(expected)}, got ${JSON.stringify(actual)}`,
  };
}

export function evaluateTree(tree, spec = {}) {
  const checks = [];
  if (!isPlainObject(spec)) return checks;
  const elements = treeElements(tree);

  for (const want of normalizeElementChecks(spec.has)) {
    const element = findElement(elements, want.key);
    if (!element) {
      checks.push(check(false, `tree.has: missing element ${want.key}`, `tree.has:${want.key}`));
      continue;
    }
    const problems = [];
    if (want.role !== undefined && element.role !== want.role) {
      problems.push(`role ${JSON.stringify(element.role)} != ${JSON.stringify(want.role)}`);
    }
    if (want.label !== undefined) {
      const actual = elementLabel(element);
      const matched = matchExpected(actual, want.label, { found: actual !== null });
      if (!matched.ok) problems.push(`label ${JSON.stringify(actual)}: ${matched.description}`);
    }
    if (want.focused !== undefined && Boolean(element.focused) !== Boolean(want.focused)) {
      problems.push(`focused ${JSON.stringify(Boolean(element.focused))} != ${JSON.stringify(Boolean(want.focused))}`);
    }
    if (want.hover !== undefined && Boolean(element.hover) !== Boolean(want.hover)) {
      problems.push(`hover ${JSON.stringify(Boolean(element.hover))} != ${JSON.stringify(Boolean(want.hover))}`);
    }
    if (want.disabled !== undefined && Boolean(element.disabled) !== Boolean(want.disabled)) {
      problems.push(`disabled ${JSON.stringify(Boolean(element.disabled))} != ${JSON.stringify(Boolean(want.disabled))}`);
    }
    checks.push(
      check(
        problems.length === 0,
        problems.length === 0
          ? `tree.has: ${want.key}`
          : `tree.has: ${want.key}: ${problems.join('; ')}`,
        `tree.has:${want.key}`,
      ),
    );
  }

  for (const want of normalizeElementChecks(spec.absent)) {
    const element = findElement(elements, want.key);
    checks.push(
      check(
        !element,
        element ? `tree.absent: element ${want.key} is present` : `tree.absent: ${want.key}`,
        `tree.absent:${want.key}`,
      ),
    );
  }

  for (const want of normalizeRectChecks(spec.rects)) {
    const element = findElement(elements, want.key);
    if (!element) {
      checks.push(check(false, `tree.rects: missing element ${want.key}`, `tree.rects:${want.key}`));
      continue;
    }
    const actual = elementRect(element);
    if (!actual) {
      checks.push(check(false, `tree.rects: element ${want.key} has no rect`, `tree.rects:${want.key}`));
      continue;
    }
    const expected = normalizeRectValue(want.rect) ?? {};
    for (const [aliases, field] of [
      [['x'], 'x'],
      [['y'], 'y'],
      [['width', 'w'], 'width'],
      [['height', 'h'], 'height'],
    ]) {
      for (const alias of aliases) {
        if (want[alias] !== undefined) {
          if (!Number.isFinite(Number(want[alias]))) {
            checks.push(check(false, `tree.rects: ${want.key}.${alias} is not a number`, `tree.rects:${want.key}`));
            expected[field] = Number.NaN;
          } else if (expected[field] === undefined) {
            expected[field] = Number(want[alias]);
          }
          break;
        }
      }
    }
    const tolerance = Number.isFinite(Number(want.tolerance)) ? Number(want.tolerance) : 0.01;
    const problems = [];
    for (const field of ['x', 'y', 'width', 'height']) {
      if (expected[field] === undefined) continue;
      if (!Number.isFinite(expected[field])) {
        problems.push(`${field} expectation is not numeric`);
      } else if (Math.abs(actual[field] - expected[field]) > tolerance) {
        problems.push(`${field} ${actual[field]} != ${expected[field]}`);
      }
    }
    const rangeChecks = [
      ['minX', 'x', (value, bound) => value >= bound],
      ['maxX', 'x', (value, bound) => value <= bound],
      ['minY', 'y', (value, bound) => value >= bound],
      ['maxY', 'y', (value, bound) => value <= bound],
      ['minWidth', 'width', (value, bound) => value >= bound],
      ['maxWidth', 'width', (value, bound) => value <= bound],
      ['minHeight', 'height', (value, bound) => value >= bound],
      ['maxHeight', 'height', (value, bound) => value <= bound],
    ];
    for (const [key, field, predicate] of rangeChecks) {
      if (want[key] === undefined) continue;
      const bound = Number(want[key]);
      if (!Number.isFinite(bound) || !predicate(actual[field], bound)) {
        problems.push(`${field} ${actual[field]} fails ${key} ${want[key]}`);
      }
    }
    if (!problems.length && !Object.keys(expected).length && !rangeChecks.some(([key]) => want[key] !== undefined)) {
      problems.push('no rect constraint supplied');
    }
    const rectText = `[${actual.x}, ${actual.y}, ${actual.width}, ${actual.height}]`;
    checks.push(
      check(
        problems.length === 0,
        problems.length === 0
          ? `tree.rects: ${want.key} ${rectText}`
          : `tree.rects: ${want.key} ${rectText}: ${problems.join('; ')}`,
        `tree.rects:${want.key}`,
      ),
    );
  }

  const labelSpec = spec.label ?? spec.labels;
  for (const want of normalizeLabelChecks(labelSpec)) {
    const element = findElement(elements, want.key);
    if (!element) {
      checks.push(check(false, `tree.label: missing element ${want.key}`, `tree.label:${want.key}`));
      continue;
    }
    const actual = elementLabel(element);
    const matched = matchExpected(actual, want.expected, { found: actual !== null });
    checks.push(
      check(
        matched.ok,
        matched.ok
          ? `tree.label: ${want.key} = ${JSON.stringify(actual)}`
          : `tree.label: ${want.key} ${JSON.stringify(actual)}: ${matched.description}`,
        `tree.label:${want.key}`,
      ),
    );
  }

  return checks;
}

// --- sessions --------------------------------------------------------------

export function evaluateSessions(sessions, spec = {}) {
  const checks = [];
  if (!isPlainObject(spec)) return checks;
  const isArray = Array.isArray(sessions);
  const list = isArray ? sessions : [];

  if (spec.count !== undefined) {
    checks.push(
      check(
        isArray && list.length === spec.count,
        isArray
          ? `sessions.count: expected ${spec.count}, got ${list.length}`
          : `sessions.count: expected ${spec.count}, sessions payload is not an array`,
        'sessions.count',
      ),
    );
  }
  if (spec.running !== undefined) {
    if (typeof spec.running === 'boolean') {
      const runningFlags = list.map((session) => Boolean(session?.running));
      const ok = spec.running
        ? list.length > 0 && runningFlags.every(Boolean)
        : runningFlags.every((flag) => !flag);
      checks.push(
        check(
          isArray && ok,
          `sessions.running: expected ${spec.running ? 'all sessions running' : 'no running sessions'}, got ${JSON.stringify(runningFlags)}`,
          'sessions.running',
        ),
      );
    } else if (Number.isInteger(spec.running)) {
      const count = list.filter((session) => session?.running === true).length;
      checks.push(
        check(
          isArray && count === spec.running,
          `sessions.running: expected ${spec.running} running sessions, got ${count}`,
          'sessions.running',
        ),
      );
    }
  }
  if (spec.shell !== undefined) {
    const allowed = Array.isArray(spec.shell) ? spec.shell : [spec.shell];
    const shells = list.map((session) => session?.shell);
    const ok = list.length > 0 && shells.every((shell) => allowed.includes(shell));
    checks.push(
      check(
        isArray && ok,
        `sessions.shell: expected ${JSON.stringify(allowed)}, got ${JSON.stringify(shells)}`,
        'sessions.shell',
      ),
    );
  }
  return checks;
}

// --- ui state --------------------------------------------------------------

export function getPathValue(root, path) {
  const normalized = String(path ?? '').replace(/\[(\d+)\]/g, '.$1');
  const parts = normalized.split('.').filter((part) => part.length > 0);
  let current = root;
  for (const part of parts) {
    if (current === null || current === undefined) return { found: false, value: undefined };
    if (typeof current !== 'object' && typeof current !== 'function') {
      return { found: false, value: undefined };
    }
    if (!Object.prototype.hasOwnProperty.call(current, part)) {
      return { found: false, value: undefined };
    }
    current = current[part];
  }
  return { found: true, value: current };
}

export function evaluateUiState(uiState, spec = {}) {
  const checks = [];
  if (!isPlainObject(spec)) return checks;
  const pathEquals = spec.pathEquals;
  if (!isPlainObject(pathEquals)) return checks;
  for (const [path, expected] of Object.entries(pathEquals)) {
    const { found, value } = getPathValue(uiState, path);
    const matched = matchExpected(value, expected, { found });
    checks.push(
      check(
        matched.ok,
        matched.ok
          ? `uiState ${path} ${matched.description}`
          : `uiState ${path}: ${matched.description}`,
        `uiState:${path}`,
      ),
    );
  }
  return checks;
}

// --- marks and artifacts ---------------------------------------------------

export function evaluateMarks(marks, spec) {
  let required = [];
  if (Array.isArray(spec)) required = spec;
  else if (typeof spec === 'string') required = [spec];
  else if (isPlainObject(spec) && Array.isArray(spec.required)) required = spec.required;
  const present = new Set(markNames(marks));
  return required.map((name) =>
    check(present.has(name), `marks: required mark ${JSON.stringify(name)} ${present.has(name) ? 'present' : 'missing'}`, `marks:${name}`),
  );
}

function lookupAvailability(availability, kind) {
  if (!availability) return null;
  if (availability instanceof Set) return availability.has(kind);
  if (Array.isArray(availability)) {
    return availability.some((entry) => {
      if (typeof entry !== 'string') return false;
      try {
        return normalizeArtifactName(entry) === kind;
      } catch {
        return false;
      }
    });
  }
  if (isPlainObject(availability)) {
    if (Object.prototype.hasOwnProperty.call(availability, kind)) return availability[kind];
    const extension = ARTIFACT_EXTENSIONS[kind];
    for (const [key, value] of Object.entries(availability)) {
      if (key.endsWith(extension)) return value;
    }
  }
  return null;
}

export function evaluateArtifacts(availability, required = ARTIFACTS) {
  const checks = [];
  for (const item of required ?? ARTIFACTS) {
    const kind = normalizeArtifactName(item);
    const entry = lookupAvailability(availability, kind);
    let exists = false;
    let size;
    if (typeof entry === 'boolean') exists = entry;
    else if (typeof entry === 'number') {
      size = entry;
      exists = entry > 0;
    } else if (isPlainObject(entry)) {
      size = Number.isFinite(Number(entry.size)) ? Number(entry.size) : undefined;
      exists = entry.exists !== undefined ? Boolean(entry.exists) : (size ?? 0) > 0;
      if (entry.path !== undefined && entry.exists === undefined && size === undefined) exists = Boolean(entry.path);
    }
    const ok = exists && (size === undefined || size > 0);
    checks.push(
      check(
        ok,
        `artifacts: ${kind} ${ok ? 'present' : 'missing or empty'}`,
        `artifacts:${kind}`,
      ),
    );
  }
  return checks;
}

export function evaluateAssertions({
  tree = null,
  uiState = null,
  sessions = null,
  marks = [],
  assertions = {},
  artifacts = null,
} = {}) {
  const checks = [];
  if (!isPlainObject(assertions)) assertions = {};
  if (isPlainObject(assertions.tree)) checks.push(...evaluateTree(tree, assertions.tree));
  if (isPlainObject(assertions.sessions)) checks.push(...evaluateSessions(sessions, assertions.sessions));
  if (isPlainObject(assertions.uiState)) checks.push(...evaluateUiState(uiState, assertions.uiState));
  if (assertions.marks !== undefined) checks.push(...evaluateMarks(marks, assertions.marks));
  if (assertions.artifacts !== undefined) {
    const list = Array.isArray(assertions.artifacts) ? assertions.artifacts : [assertions.artifacts];
    checks.push(...evaluateArtifacts(artifacts, list));
  }
  return { ok: checks.every((entry) => entry.ok), checks };
}

// --- schema validation -----------------------------------------------------

function validateEventsInto(events, errors, field) {
  if (!Array.isArray(events)) {
    errors.push(`${field} must be an array`);
    return;
  }
  events.forEach((event, index) => {
    const where = `${field}[${index}]`;
    if (!isPlainObject(event)) {
      errors.push(`${where} must be an object`);
      return;
    }
    if (!Number.isFinite(event.t)) {
      errors.push(`${where}.t must be a finite number`);
    } else if (event.t < 0) {
      errors.push(`${where}.t must be non-negative`);
    }
    if (event.type !== undefined && (typeof event.type !== 'string' || event.type.length === 0)) {
      errors.push(`${where}.type must be a non-empty string`);
    }
    if (event.type === 'mark' && (typeof event.name !== 'string' || event.name.length === 0)) {
      errors.push(`${where}.name is required for mark events`);
    }
  });
}

export function extractEvents(raw, context = 'script') {
  let events;
  if (Array.isArray(raw)) events = raw;
  else if (isPlainObject(raw) && Array.isArray(raw.events)) events = raw.events;
  else throw new Error(`${context}: expected an events array or an object with an events array`);
  const errors = [];
  validateEventsInto(events, errors, `${context}.events`);
  if (errors.length) throw new Error(errors.join('; '));
  return events;
}

function normalizeVariantsFromSpec(raw, errors) {
  const hasVariants = raw.variants !== undefined;
  const hasThemes = raw.themes !== undefined;
  if (hasVariants && hasThemes) {
    errors.push('specify either variants or themes, not both');
    return [];
  }
  if (!hasVariants && !hasThemes) {
    return [{ theme: 'dark', suffix: suffixForTheme('dark') }];
  }
  let source = hasVariants ? raw.variants : raw.themes;
  if (hasThemes && typeof source === 'string') source = [source];
  if (!Array.isArray(source) || source.length === 0) {
    errors.push(`${hasVariants ? 'variants' : 'themes'} must be a non-empty array`);
    return [];
  }
  const variants = [];
  const seenSuffixes = new Set();
  source.forEach((item, index) => {
    let entry;
    if (typeof item === 'string') entry = { theme: item };
    else if (isPlainObject(item)) entry = item;
    else {
      errors.push(`${hasVariants ? 'variants' : 'themes'}[${index}] must be an object or theme string`);
      return;
    }
    const theme = entry.theme ?? 'dark';
    if (!THEMES.has(theme)) {
      errors.push(`variants[${index}].theme must be "dark" or "light", received ${JSON.stringify(theme)}`);
      return;
    }
    let suffix;
    if (entry.suffix !== undefined) {
      try {
        suffix = normalizeSuffix(entry.suffix);
      } catch (error) {
        errors.push(`variants[${index}].suffix: ${error.message}`);
        return;
      }
    } else {
      suffix = suffixForTheme(theme);
    }
    if (seenSuffixes.has(suffix)) {
      errors.push(`duplicate variant suffix ${JSON.stringify(suffix)}`);
      return;
    }
    seenSuffixes.add(suffix);
    variants.push({ theme, suffix });
  });
  return variants;
}

function normalizeWorkspaceFiles(raw, errors) {
  const candidates = [];
  if (raw.workspaceFiles !== undefined) candidates.push(['workspaceFiles', raw.workspaceFiles]);
  if (raw.seedFiles !== undefined) candidates.push(['seedFiles', raw.seedFiles]);
  if (raw.files !== undefined) candidates.push(['files', raw.files]);
  if (raw.workspace !== undefined) {
    if (!isPlainObject(raw.workspace)) {
      errors.push('workspace must be an object with seed files');
    } else if (raw.workspace.files !== undefined) {
      candidates.push(['workspace.files', raw.workspace.files]);
    } else {
      candidates.push(['workspace', raw.workspace]);
    }
  }
  if (candidates.length > 1) {
    errors.push(`ambiguous workspace seed files: use only one of ${candidates.map(([name]) => name).join(', ')}`);
    return {};
  }
  if (candidates.length === 0) return {};
  const [label, files] = candidates[0];
  if (!isPlainObject(files)) {
    errors.push(`${label} must be an object mapping relative paths to file contents`);
    return {};
  }
  const normalized = {};
  for (const [rawPath, content] of Object.entries(files)) {
    if (typeof rawPath !== 'string' || rawPath.length === 0) {
      errors.push(`${label} contains an empty path`);
      continue;
    }
    const portable = rawPath.replace(/\\/g, '/');
    if (/^[A-Za-z]:/.test(portable) || portable.startsWith('/')) {
      errors.push(`${label} path must be relative: ${JSON.stringify(rawPath)}`);
      continue;
    }
    const segments = portable.split('/');
    if (segments.some((segment) => segment === '' || segment === '.' || segment === '..')) {
      errors.push(`${label} path contains an unsafe segment: ${JSON.stringify(rawPath)}`);
      continue;
    }
    if (typeof content !== 'string') {
      errors.push(`${label} content for ${JSON.stringify(rawPath)} must be a string`);
      continue;
    }
    normalized[segments.join('/')] = content;
  }
  return normalized;
}

function validateTreeCollection(errors, value, field) {
  if (value === undefined) return;
  if (typeof value === 'string') {
    if (!value) errors.push(`${field} must not be empty`);
    return;
  }
  if (Array.isArray(value)) {
    value.forEach((item, index) => {
      if (typeof item === 'string' && item.length > 0) return;
      if (isPlainObject(item) && typeof item.key === 'string' && item.key.length > 0) return;
      errors.push(`${field}[${index}] must be an element key or an object with key`);
    });
    return;
  }
  if (isPlainObject(value)) return;
  errors.push(`${field} must be an array, string, or object`);
}

function validateRectList(errors, value, field) {
  if (value === undefined) return;
  if (Array.isArray(value)) {
    value.forEach((item, index) => {
      if (!isPlainObject(item) || typeof item.key !== 'string' || item.key.length === 0) {
        errors.push(`${field}[${index}] must be an object with a non-empty key`);
      }
    });
    return;
  }
  if (isPlainObject(value)) {
    for (const [key, entry] of Object.entries(value)) {
      if (!key || (!Array.isArray(entry) && !isPlainObject(entry))) {
        errors.push(`${field}.${key} must be a rect array or object`);
      }
    }
    return;
  }
  errors.push(`${field} must be an array or object`);
}

function validateLabelSpec(errors, value, field) {
  if (value === undefined) return;
  if (Array.isArray(value)) {
    value.forEach((item, index) => {
      if (!isPlainObject(item) || typeof item.key !== 'string' || item.key.length === 0) {
        errors.push(`${field}[${index}] must be an object with key`);
      } else if (item.label === undefined && item.expected === undefined && item.equals === undefined) {
        errors.push(`${field}[${index}] needs label, expected, or equals`);
      }
    });
    return;
  }
  if (isPlainObject(value)) return;
  errors.push(`${field} must be an object or array`);
}

function validateMarksSpec(errors, value, field) {
  if (value === undefined) return;
  if (typeof value === 'string') {
    if (!value) errors.push(`${field} must not be empty`);
    return;
  }
  if (Array.isArray(value)) {
    value.forEach((item, index) => {
      if (typeof item !== 'string' || item.length === 0) {
        errors.push(`${field}[${index}] must be a non-empty mark name`);
      }
    });
    return;
  }
  if (isPlainObject(value)) {
    const keys = Object.keys(value);
    if (keys.some((key) => key !== 'required')) {
      errors.push(`${field} only supports the required key`);
      return;
    }
    if (!Array.isArray(value.required)) {
      errors.push(`${field}.required must be an array of mark names`);
      return;
    }
    value.required.forEach((item, index) => {
      if (typeof item !== 'string' || item.length === 0) {
        errors.push(`${field}.required[${index}] must be a non-empty mark name`);
      }
    });
    return;
  }
  errors.push(`${field} must be an array, string, or {required: [...]}`);
}

function validateArtifactList(errors, value, field) {
  if (value === undefined) return undefined;
  if (!Array.isArray(value)) {
    errors.push(`${field} must be an array`);
    return undefined;
  }
  const out = [];
  value.forEach((item, index) => {
    try {
      const kind = normalizeArtifactName(item);
      if (!out.includes(kind)) out.push(kind);
    } catch (error) {
      errors.push(`${field}[${index}]: ${error.message}`);
    }
  });
  return out;
}

function normalizeAssertions(raw, errors) {
  if (raw === undefined) return {};
  if (!isPlainObject(raw)) {
    errors.push('assertions must be an object');
    return {};
  }
  const allowed = new Set(['tree', 'sessions', 'uiState', 'marks', 'artifacts']);
  for (const key of Object.keys(raw)) {
    if (!allowed.has(key)) errors.push(`assertions.${key} is not supported`);
  }
  const assertions = {};
  if (raw.tree !== undefined) {
    if (!isPlainObject(raw.tree)) {
      errors.push('assertions.tree must be an object');
    } else {
      const allowedTree = new Set(['has', 'absent', 'rects', 'label', 'labels']);
      for (const key of Object.keys(raw.tree)) {
        if (!allowedTree.has(key)) errors.push(`assertions.tree.${key} is not supported`);
      }
      validateTreeCollection(errors, raw.tree.has, 'assertions.tree.has');
      validateTreeCollection(errors, raw.tree.absent, 'assertions.tree.absent');
      validateRectList(errors, raw.tree.rects, 'assertions.tree.rects');
      validateLabelSpec(errors, raw.tree.label, 'assertions.tree.label');
      validateLabelSpec(errors, raw.tree.labels, 'assertions.tree.labels');
      assertions.tree = raw.tree;
    }
  }
  if (raw.sessions !== undefined) {
    if (!isPlainObject(raw.sessions)) {
      errors.push('assertions.sessions must be an object');
    } else {
      const allowedSessions = new Set(['count', 'running', 'shell']);
      for (const key of Object.keys(raw.sessions)) {
        if (!allowedSessions.has(key)) errors.push(`assertions.sessions.${key} is not supported`);
      }
      if (raw.sessions.count !== undefined && (!Number.isInteger(raw.sessions.count) || raw.sessions.count < 0)) {
        errors.push('assertions.sessions.count must be a non-negative integer');
      }
      if (
        raw.sessions.running !== undefined &&
        typeof raw.sessions.running !== 'boolean' &&
        (!Number.isInteger(raw.sessions.running) || raw.sessions.running < 0)
      ) {
        errors.push('assertions.sessions.running must be a boolean or non-negative integer');
      }
      if (raw.sessions.shell !== undefined) {
        const shells = Array.isArray(raw.sessions.shell) ? raw.sessions.shell : [raw.sessions.shell];
        if (shells.length === 0 || shells.some((shell) => typeof shell !== 'string' || shell.length === 0)) {
          errors.push('assertions.sessions.shell must be a non-empty string or array of strings');
        }
      }
      assertions.sessions = raw.sessions;
    }
  }
  if (raw.uiState !== undefined) {
    if (!isPlainObject(raw.uiState)) {
      errors.push('assertions.uiState must be an object');
    } else {
      const keys = Object.keys(raw.uiState);
      for (const key of keys) {
        if (key !== 'pathEquals') errors.push(`assertions.uiState.${key} is not supported`);
      }
      if (raw.uiState.pathEquals !== undefined) {
        if (!isPlainObject(raw.uiState.pathEquals)) {
          errors.push('assertions.uiState.pathEquals must be an object mapping paths to expected values');
        } else {
          for (const path of Object.keys(raw.uiState.pathEquals)) {
            if (!path) errors.push('assertions.uiState.pathEquals contains an empty path');
          }
        }
      }
      assertions.uiState = raw.uiState;
    }
  }
  if (raw.marks !== undefined) {
    validateMarksSpec(errors, raw.marks, 'assertions.marks');
    assertions.marks = raw.marks;
  }
  if (raw.artifacts !== undefined) {
    const list = validateArtifactList(errors, raw.artifacts, 'assertions.artifacts');
    if (list) assertions.artifacts = list;
  }
  return assertions;
}

export function validateSpec(raw, fallbackName) {
  const errors = [];
  if (!isPlainObject(raw)) {
    throw new Error('invalid live spec: expected a JSON object');
  }
  const label =
    typeof raw.name === 'string' && raw.name
      ? ` ${raw.name}`
      : typeof fallbackName === 'string' && fallbackName
        ? ` ${fallbackName}`
        : '';
  const fail = (message) => errors.push(message);

  let name = raw.name ?? fallbackName;
  if (typeof name !== 'string' || name.length === 0) {
    fail('name is required (non-empty string)');
    name = '';
  } else if (!/^[A-Za-z0-9][A-Za-z0-9._-]*$/.test(name)) {
    fail('name may only contain letters, digits, ".", "_" and "-"');
  }

  if (typeof raw.prefix !== 'string' || raw.prefix.length === 0) {
    fail('prefix is required (non-empty string)');
  } else if (!/^[A-Za-z0-9][A-Za-z0-9._-]*$/.test(raw.prefix)) {
    fail('prefix may only contain letters, digits, ".", "_" and "-"');
  }

  let scene = 'shell';
  if (raw.scene === undefined) scene = 'shell';
  else if (raw.scene === null || raw.scene === 'none' || raw.scene === 'default') scene = null;
  else if (typeof raw.scene !== 'string' || raw.scene.length === 0) fail('scene must be a non-empty string or null');
  else scene = raw.scene;

  let size = '1280x800';
  if (raw.size !== undefined) {
    const match = /^(\d+)x(\d+)$/i.exec(String(raw.size).trim());
    if (!match) {
      fail(`size must be WxH, received ${JSON.stringify(raw.size)}`);
    } else {
      const width = Number(match[1]);
      const height = Number(match[2]);
      if (width < 64 || height < 64 || width > 8192 || height > 8192) {
        fail(`size out of range: ${raw.size}`);
      } else {
        size = `${width}x${height}`;
      }
    }
  }

  let scale = 1;
  if (raw.scale !== undefined) {
    const parsed = Number(raw.scale);
    if (!Number.isFinite(parsed) || parsed <= 0 || parsed > 4) {
      fail(`scale must be a number above 0 and at most 4, received ${JSON.stringify(raw.scale)}`);
    } else {
      scale = parsed;
    }
  }

  const variants = normalizeVariantsFromSpec(raw, errors);
  const workspaceFiles = normalizeWorkspaceFiles(raw, errors);

  let events = [];
  if (raw.events === undefined) {
    events = [];
  } else if (!Array.isArray(raw.events)) {
    fail('events must be an array');
  } else {
    validateEventsInto(raw.events, errors, 'events');
    events = raw.events;
  }

  let clipboardCheck = null;
  if (raw.clipboardCheck !== undefined) {
    if (typeof raw.clipboardCheck !== 'string') fail('clipboardCheck must be a string');
    else clipboardCheck = raw.clipboardCheck;
  }

  let httpFixture = null;
  if (raw.httpFixture !== undefined) {
    if (!isPlainObject(raw.httpFixture)) {
      fail('httpFixture must be an object');
    } else {
      const port = Number(raw.httpFixture.port);
      if (!Number.isInteger(port) || port < 1024 || port > 65535) {
        fail('httpFixture.port must be an integer between 1024 and 65535');
      } else if (!isPlainObject(raw.httpFixture.files) || Object.keys(raw.httpFixture.files).length === 0) {
        fail('httpFixture.files must be a non-empty object');
      } else {
        const files = {};
        for (const [route, value] of Object.entries(raw.httpFixture.files)) {
          if (typeof value === 'string') {
            files[route] = { body: value, contentType: route.endsWith('.html') ? 'text/html; charset=utf-8' : 'application/octet-stream' };
          } else if (isPlainObject(value) && (typeof value.body === 'string' || isPlainObject(value.stream))) {
            let stream = undefined;
            if (value.stream !== undefined) {
              if (!isPlainObject(value.stream)) {
                fail('httpFixture.files[' + JSON.stringify(route) + '].stream must be an object');
              } else {
                const chunkSize = Number(value.stream.chunkSize);
                const count = Number(value.stream.count);
                const delayMs = Number(value.stream.delayMs ?? 40);
                if (!Number.isInteger(chunkSize) || chunkSize < 1 || chunkSize > 1024 * 1024) {
                  fail('httpFixture stream chunkSize must be an integer between 1 and 1048576');
                } else if (!Number.isInteger(count) || count < 1 || count > 100000) {
                  fail('httpFixture stream count must be an integer between 1 and 100000');
                } else if (!Number.isFinite(delayMs) || delayMs < 0 || delayMs > 60000) {
                  fail('httpFixture stream delayMs must be between 0 and 60000');
                } else {
                  stream = {
                    chunk: typeof value.stream.chunk === 'string' && value.stream.chunk.length > 0 ? value.stream.chunk : 'x',
                    chunkSize,
                    count,
                    delayMs,
                  };
                }
              }
            }
            files[route] = {
              body: typeof value.body === 'string' ? value.body : '',
              contentType: typeof value.contentType === 'string' ? value.contentType : 'text/html; charset=utf-8',
              status: Number.isInteger(value.status) ? value.status : 200,
              headers: isPlainObject(value.headers) ? value.headers : undefined,
              ...(stream ? { stream } : {}),
            };
          } else {
            fail('httpFixture.files[' + JSON.stringify(route) + '] must be a string or {body, contentType, stream}');
          }
        }
        httpFixture = { port, files };
      }
    }
  }

  let artifacts = [...ARTIFACTS];
  const normalizedArtifacts = validateArtifactList(errors, raw.artifacts, 'artifacts');
  if (normalizedArtifacts) artifacts = normalizedArtifacts;

  const assertions = normalizeAssertions(raw.assertions, errors);

  if (errors.length) {
    throw new Error(`invalid live spec${label}: ${errors.join('; ')}`);
  }

  return {
    name,
    prefix: raw.prefix,
    scene,
    size,
    scale,
    variants,
    workspaceFiles,
    events,
    artifacts,
    assertions,
    ...(httpFixture ? { httpFixture } : {}),
    ...(clipboardCheck !== null ? { clipboardCheck } : {}),
    ...(typeof raw.description === 'string' ? { description: raw.description } : {}),
  };
}
