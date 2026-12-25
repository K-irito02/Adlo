import {
  useEffect,
  useRef,
  useState,
  type KeyboardEvent,
  type MouseEvent,
  type PointerEvent,
  type ReactNode,
} from 'react';
import { IconAddTerminal } from '@icons';
import { TooltipSimple } from '@components/Tooltip';
import { useTCopy } from '@i18n/useTCopy';
import { useAppStore } from '@stores/slicedStore';
import { EMPTY_KEYBINDS } from '@shared/keybinds';
import {
  TERMINAL_SPLIT_COMMAND_IDS,
  TERMINAL_SPLIT_DIRECTIONS,
  directionFromPoint,
  type TerminalSplitDirection,
} from '@shared/terminalSplit';
import { TERMINAL_SPLIT_TITLE_KEYS, displayShortcut } from '../../commands/defaultCommands';

interface TerminalAddPaneButtonProps {
  /** 在活动窗格指定方向新建终端窗口。 */
  onAdd: (direction: TerminalSplitDirection) => void;
  disabled?: boolean;
}

const KEY_TO_DIR: Record<string, TerminalSplitDirection> = {
  ArrowUp: 'up',
  ArrowDown: 'down',
  ArrowLeft: 'left',
  ArrowRight: 'right',
};

const DIRECTION_ARROWS: Record<TerminalSplitDirection, string> = {
  up: '↑',
  down: '↓',
  left: '←',
  right: '→',
};

const DIRECTION_TOKEN_KEYS = {
  up: 'terminalSplitDirUp',
  down: 'terminalSplitDirDown',
  left: 'terminalSplitDirLeft',
  right: 'terminalSplitDirRight',
} as const;

/** tooltip 方向词高亮：把标签里的方向字/词包进蓝色直角底 token，并在两侧留细微间距。 */
function renderDirectionLabel(label: string, token: string): ReactNode {
  const index = token ? label.indexOf(token) : -1;
  if (index < 0) {
    return label;
  }
  return (
    <>
      {label.slice(0, index)}
      <span className="adl-terminal-add-pane__tip-token">{token}</span>
      {label.slice(index + token.length)}
    </>
  );
}

/** tooltip 快捷键里的方向箭头高亮：蓝色字体 + 四角直角蓝底。 */
function renderShortcut(shortcut: string): ReactNode {
  const match = /[↑↓←→]/.exec(shortcut);
  if (!match) {
    return shortcut;
  }
  const arrow = match[0];
  return (
    <>
      {shortcut.slice(0, match.index)}
      <span className="adl-terminal-add-pane__tip-arrow">{arrow}</span>
      {shortcut.slice(match.index + arrow.length)}
    </>
  );
}

/**
 * 工具栏「增加终端」整合按钮（用户 2026-12-25 选定方案 B · 四象限直点）。
 *
 * - 单颗 30px/28px 图标按钮：指针移到上/下/左/右象限（对角线切成四个三角区）→ 对应象限
 *   亮起 + tooltip 显示该方向动作与快捷键；点击直接按该方向分屏，不弹浮层。
 * - tooltip 只在指针悬停于四个象限之一时显示；方向字与快捷键箭头用蓝色直角底高亮。
 * - 键盘：聚焦按钮后按方向键直接分屏；Enter/Space 打开四向菜单（定位键盘用户可达性），
 *   菜单内上下键移动、Enter 选择、Esc 关闭并回焦按钮。
 * - 快捷键展示直接读当前 keybinds（用户改绑 / 清空后实时同步）。
 */
export function TerminalAddPaneButton({ onAdd, disabled = false }: TerminalAddPaneButtonProps) {
  const { t } = useTCopy();
  const keybinds = useAppStore((s) => s.appInfo?.config?.keybinds ?? EMPTY_KEYBINDS);
  const [hoverDir, setHoverDir] = useState<TerminalSplitDirection | null>(null);
  const [menuOpen, setMenuOpen] = useState(false);
  const wrapRef = useRef<HTMLDivElement | null>(null);
  const buttonRef = useRef<HTMLButtonElement | null>(null);
  const menuRef = useRef<HTMLDivElement | null>(null);
  const lastHoverDirRef = useRef<TerminalSplitDirection | null>(null);

  // 悬停提示打开期间按 Escape 关闭提示，但不 preventDefault / stopPropagation，避免吞掉全局 Escape。
  useEffect(() => {
    if (hoverDir === null) {
      return undefined;
    }
    const handleEscape = (event: globalThis.KeyboardEvent) => {
      if (event.key === 'Escape') {
        setHoverDir(null);
      }
    };
    window.addEventListener('keydown', handleEscape);
    return () => window.removeEventListener('keydown', handleEscape);
  }, [hoverDir]);

  const shortcutOf = (dir: TerminalSplitDirection): string | undefined =>
    displayShortcut(keybinds, TERMINAL_SPLIT_COMMAND_IDS[dir]);

  const pointerDirection = (event: PointerEvent<HTMLButtonElement>): TerminalSplitDirection => {
    const rect = event.currentTarget.getBoundingClientRect();
    return directionFromPoint(rect, event.clientX, event.clientY);
  };

  useEffect(() => {
    if (!menuOpen) {
      return undefined;
    }
    menuRef.current?.querySelector<HTMLButtonElement>('.adl-terminal-add-pane__menu-item')?.focus();
    const handlePointerDown = (event: globalThis.PointerEvent | globalThis.MouseEvent) => {
      if (!wrapRef.current?.contains(event.target as Node)) {
        setMenuOpen(false);
      }
    };
    document.addEventListener('pointerdown', handlePointerDown);
    return () => document.removeEventListener('pointerdown', handlePointerDown);
  }, [menuOpen]);

  const closeMenu = () => {
    setMenuOpen(false);
    buttonRef.current?.focus();
  };

  const handlePointerMove = (event: PointerEvent<HTMLButtonElement>) => {
    if (disabled || menuOpen) {
      return;
    }
    const dir = pointerDirection(event);
    setHoverDir((prev) => (prev === dir ? prev : dir));
  };

  const handleClick = (event: MouseEvent<HTMLButtonElement>) => {
    if (disabled) {
      return;
    }
    // 键盘 Enter / Space 触发的 click 没有指针坐标（detail === 0）：回退四向菜单。
    if (event.detail === 0) {
      setMenuOpen((open) => !open);
      return;
    }
    const dir = pointerDirection(event as unknown as PointerEvent<HTMLButtonElement>);
    setHoverDir(null);
    setMenuOpen(false);
    onAdd(dir);
  };

  const handleKeyDown = (event: KeyboardEvent<HTMLButtonElement>) => {
    if (disabled) {
      return;
    }
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) {
      return;
    }
    const dir = KEY_TO_DIR[event.key];
    if (dir && !menuOpen) {
      event.preventDefault();
      event.stopPropagation();
      setHoverDir(null);
      onAdd(dir);
      return;
    }
  };

  const handleWrapKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (!menuOpen) {
      return;
    }
    if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      closeMenu();
      return;
    }
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      event.stopPropagation();
      const items = Array.from(
        menuRef.current?.querySelectorAll<HTMLButtonElement>('.adl-terminal-add-pane__menu-item') ??
          [],
      );
      if (items.length === 0) {
        return;
      }
      const index = items.indexOf(document.activeElement as HTMLButtonElement);
      const delta = event.key === 'ArrowDown' ? 1 : -1;
      items[(index + delta + items.length) % items.length]?.focus();
    }
  };

  if (hoverDir !== null) {
    lastHoverDirRef.current = hoverDir;
  }
  // 关闭态保留最后一次方向内容，让退出过渡期间 tooltip 仍显示原文。
  const tooltipDir = hoverDir ?? lastHoverDirRef.current;
  const tooltipTitle = tooltipDir ? t[TERMINAL_SPLIT_TITLE_KEYS[tooltipDir]] : null;
  const tooltipToken = tooltipDir ? t[DIRECTION_TOKEN_KEYS[tooltipDir]] : '';
  const tooltipShortcut = tooltipDir ? shortcutOf(tooltipDir) : undefined;
  const tooltipContent =
    tooltipDir && tooltipTitle ? (
      <>
        {renderDirectionLabel(tooltipTitle, tooltipToken)}
        {tooltipShortcut ? ' · ' : null}
        {tooltipShortcut ? renderShortcut(tooltipShortcut) : null}
      </>
    ) : null;

  return (
    <div
      className="adl-terminal-add-pane"
      ref={wrapRef}
      data-hover-dir={hoverDir ?? undefined}
      onKeyDown={handleWrapKeyDown}
    >
      <TooltipSimple
        content={tooltipContent}
        open={hoverDir !== null}
        onOpenChange={(next) => {
          if (!next) {
            setHoverDir(null);
          }
        }}
        closeOnEscape={false}
        placement="top"
        maxWidth={280}
      >
        <button
          ref={buttonRef}
          type="button"
          className={`adl-tool-context__iconbtn adl-terminal-add-pane__btn${menuOpen ? ' is-open' : ''}`}
          aria-label={t.terminalAddPane}
          aria-haspopup="menu"
          aria-expanded={menuOpen}
          disabled={disabled}
          onPointerEnter={handlePointerMove}
          onPointerMove={handlePointerMove}
          onPointerLeave={() => setHoverDir(null)}
          onClick={handleClick}
          onKeyDown={handleKeyDown}
        >
          <span
            className="adl-terminal-add-pane__wedge adl-terminal-add-pane__wedge--up"
            aria-hidden="true"
          />
          <span
            className="adl-terminal-add-pane__wedge adl-terminal-add-pane__wedge--down"
            aria-hidden="true"
          />
          <span
            className="adl-terminal-add-pane__wedge adl-terminal-add-pane__wedge--left"
            aria-hidden="true"
          />
          <span
            className="adl-terminal-add-pane__wedge adl-terminal-add-pane__wedge--right"
            aria-hidden="true"
          />
          <span className="adl-terminal-add-pane__icon" aria-hidden="true">
            <IconAddTerminal size={14} decorative />
          </span>
        </button>
      </TooltipSimple>
      {menuOpen ? (
        <div
          className="adl-terminal-add-pane__menu"
          role="menu"
          aria-label={t.terminalSplitMenuLabel}
          ref={menuRef}
        >
          {TERMINAL_SPLIT_DIRECTIONS.map((dir) => {
            const shortcut = shortcutOf(dir);
            const label = t[TERMINAL_SPLIT_TITLE_KEYS[dir]];
            return (
              <button
                key={dir}
                type="button"
                role="menuitem"
                className="adl-terminal-add-pane__menu-item"
                data-direction={dir}
                aria-label={shortcut ? `${label} (${shortcut})` : label}
                onClick={(event) => {
                  event.stopPropagation();
                  setMenuOpen(false);
                  setHoverDir(null);
                  onAdd(dir);
                  buttonRef.current?.focus();
                }}
              >
                <span className="adl-terminal-add-pane__menu-arrow" aria-hidden="true">
                  {DIRECTION_ARROWS[dir]}
                </span>
                <span className="adl-terminal-add-pane__menu-label">{label}</span>
                {shortcut ? <kbd className="adl-terminal-add-pane__kbd">{shortcut}</kbd> : null}
              </button>
            );
          })}
        </div>
      ) : null}
    </div>
  );
}
