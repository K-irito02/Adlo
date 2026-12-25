import { useCallback, useEffect, useLayoutEffect, useRef, useState, type RefObject } from 'react';

export interface MenuSurfacePosition {
  top: number;
  left: number;
}

const MENU_SURFACE_MARGIN = 8;

interface UseMenuSurfaceOptions {
  /** Whether the menu is currently open; dismiss listeners run only while open. */
  open: boolean;
  /** Unclamped anchor position, or null when no menu is shown. */
  position: MenuSurfacePosition | null;
  /** Called on outside pointerdown/mousedown or Escape. Omit for surfaces whose owner handles dismissal. */
  onClose?: () => void;
  /** Dismiss when any descendant scrolls. Defaults to false. */
  closeOnScroll?: boolean;
  /** Trigger/header elements treated as inside for outside-click dismissal. */
  exemptRefs?: readonly RefObject<Element | null>[];
  /** Runs when the dismiss effect tears down (close or unmount), e.g. to hide hints. */
  onCleanup?: () => void;
  /** Notified when the menu element attaches/detaches (portal exclusion, etc.). */
  onElementChange?: (el: HTMLDivElement | null) => void;
  /** Viewport margin in px. Defaults to MENU_SURFACE_MARGIN. */
  margin?: number;
}

interface MenuSurface {
  /** Attach to the MenuScrollArea root element. */
  menuRef: (el: HTMLDivElement | null) => void;
  /** Fixed-position `top`/`left` after the layout-phase viewport clamp. */
  style: { top: number; left: number };
}

interface ClampedMeasurement {
  top: number;
  left: number;
  sourceTop: number;
  sourceLeft: number;
}

/**
 * Shared menu-surface behavior: owns the menu element ref, clamps to the viewport
 * with an 8px margin in the layout phase (before paint, no post-paint shift), and
 * dismisses on outside pointerdown/mousedown or Escape with optional close-on-scroll.
 * Compose with `MenuScrollArea`; menu components stay thin adapters for items and flags.
 */
export function useMenuSurface({
  open,
  position,
  onClose,
  closeOnScroll = false,
  exemptRefs,
  onCleanup,
  onElementChange,
  margin = MENU_SURFACE_MARGIN,
}: UseMenuSurfaceOptions): MenuSurface {
  const elementRef = useRef<HTMLDivElement | null>(null);
  const latestRef = useRef({ onClose, exemptRefs, onCleanup, onElementChange });
  latestRef.current = { onClose, exemptRefs, onCleanup, onElementChange };

  const menuRef = useCallback((el: HTMLDivElement | null) => {
    elementRef.current = el;
    latestRef.current.onElementChange?.(el);
  }, []);

  const [measured, setMeasured] = useState<ClampedMeasurement | null>(null);
  const top = position?.top;
  const left = position?.left;

  // Layout phase: measure and clamp before paint (2026-11-14 事项 5 / 2026-11-15 事项 5).
  useLayoutEffect(() => {
    const el = elementRef.current;
    if (!open || top === undefined || left === undefined || !el) {
      setMeasured((prev) => (prev === null ? prev : null));
      return;
    }
    const rect = el.getBoundingClientRect();
    const viewportWidth = window.innerWidth;
    const viewportHeight = window.innerHeight;
    const nextLeft =
      left + rect.width > viewportWidth - margin
        ? Math.max(margin, viewportWidth - rect.width - margin)
        : left;
    const nextTop =
      top + rect.height > viewportHeight - margin
        ? Math.max(margin, viewportHeight - rect.height - margin)
        : top;
    setMeasured((prev) =>
      prev &&
      prev.top === nextTop &&
      prev.left === nextLeft &&
      prev.sourceTop === top &&
      prev.sourceLeft === left
        ? prev
        : { top: nextTop, left: nextLeft, sourceTop: top, sourceLeft: left },
    );
  }, [open, top, left, margin]);

  const withListeners = Boolean(onClose);

  useEffect(() => {
    if (!open) {
      return;
    }
    const isInside = (target: Node) =>
      Boolean(elementRef.current?.contains(target)) ||
      Boolean(latestRef.current.exemptRefs?.some((ref) => ref.current?.contains(target)));
    // 捕获阶段监听 pointerdown：终端主内容区在 pointerdown 中 preventDefault（抑制兼容 mousedown）
    // 并 stopPropagation，冒泡阶段的 mousedown 到不了 window；指针菜单要跟随 pointerdown 关闭。
    const handlePointerDown = (event: PointerEvent) => {
      if (!isInside(event.target as Node)) {
        latestRef.current.onClose?.();
      }
    };
    // 同时保留冒泡阶段 mousedown：兼容只派发鼠标事件的环境（测试 / 旧 WebView），
    // 也覆盖普通外部点击；普通指针设备上 pointerdown 后会紧跟 mousedown，当前调用方 onClose 幂等。
    const handleMouseDown = (event: MouseEvent) => {
      if (!isInside(event.target as Node)) {
        latestRef.current.onClose?.();
      }
    };
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        latestRef.current.onClose?.();
      }
    };
    const handleScroll = () => {
      latestRef.current.onClose?.();
    };

    if (withListeners) {
      window.addEventListener('pointerdown', handlePointerDown, true);
      window.addEventListener('mousedown', handleMouseDown);
      window.addEventListener('keydown', handleKeyDown);
      if (closeOnScroll) {
        window.addEventListener('scroll', handleScroll, true);
      }
    }
    return () => {
      if (withListeners) {
        window.removeEventListener('pointerdown', handlePointerDown, true);
        window.removeEventListener('mousedown', handleMouseDown);
        window.removeEventListener('keydown', handleKeyDown);
        if (closeOnScroll) {
          window.removeEventListener('scroll', handleScroll, true);
        }
      }
      latestRef.current.onCleanup?.();
    };
  }, [open, withListeners, closeOnScroll]);

  // Only reuse the measurement bound to the current source coordinates.
  const style =
    top === undefined || left === undefined
      ? { top: 0, left: 0 }
      : measured && measured.sourceTop === top && measured.sourceLeft === left
        ? { top: measured.top, left: measured.left }
        : { top, left };

  return { menuRef, style };
}
