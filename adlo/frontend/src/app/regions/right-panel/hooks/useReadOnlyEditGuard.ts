import { useCallback, useRef, type PointerEvent as ReactPointerEvent } from 'react';
import { useAppStore } from '@stores/slicedStore';
import { useTCopy } from '@i18n/useTCopy';

const INTERACTIVE_SELECTOR = [
  'a',
  'button',
  'input',
  'textarea',
  'select',
  'option',
  'video',
  'audio',
  'iframe',
  '[contenteditable="true"]',
  '[role="button"]',
  '[role="link"]',
  '[role="textbox"]',
  '[role="slider"]',
  '[role="checkbox"]',
  '[role="menuitem"]',
  '[role="tab"]',
].join(',');

const KEY_INTERACTIVE_SELECTOR = [
  'a',
  'button',
  'input',
  'textarea',
  'select',
  'option',
  'video',
  'audio',
  'iframe',
  '[role="button"]',
  '[role="link"]',
  '[role="slider"]',
  '[role="checkbox"]',
  '[role="menuitem"]',
  '[role="tab"]',
].join(',');

const EDIT_KEYS = new Set(['Backspace', 'Delete', 'Enter', 'Clear']);
const TOAST_THROTTLE_MS = 1500;

function isInteractiveTarget(target: EventTarget | null, selector: string): boolean {
  const element = target as Element | null;
  return !!(element && typeof element.closest === 'function' && element.closest(selector));
}

/**
 * 只读内容面的编辑尝试拦截：预览模式下点击主内容区后可聚焦到容器，键入/粘贴/剪切/
 * 拖放/IME 组合等真实编辑动作会以警告 toast 提示切换编辑模式（文件面板与变更面板共用）。
 * 普通点击选择、滚动、复制、链接/媒体控件交互不触发提示。
 */
export function useReadOnlyEditGuard(active: boolean, message?: string) {
  const { t } = useTCopy();
  const containerRef = useRef<HTMLDivElement | null>(null);
  const lastToastAtRef = useRef(0);
  const tRef = useRef(t);
  tRef.current = t;
  const messageRef = useRef(message);
  messageRef.current = message;

  const notify = useCallback(() => {
    const now = Date.now();
    if (now - lastToastAtRef.current < TOAST_THROTTLE_MS) {
      return;
    }
    lastToastAtRef.current = now;
    useAppStore
      .getState()
      .showToast(messageRef.current ?? tRef.current.filePreviewReadOnlyToast, 'warning');
  }, []);

  const onPointerDownCapture = useCallback(
    (event: ReactPointerEvent<HTMLDivElement>) => {
      if (!active) {
        return;
      }
      if (isInteractiveTarget(event.target, INTERACTIVE_SELECTOR)) {
        return;
      }
      const container = containerRef.current;
      if (container && typeof container.focus === 'function') {
        container.focus({ preventScroll: true });
      }
    },
    [active],
  );

  const onKeyDownCapture = useCallback(
    (event: React.KeyboardEvent<HTMLDivElement>) => {
      if (!active || event.nativeEvent.isComposing) {
        return;
      }
      if (isInteractiveTarget(event.target, KEY_INTERACTIVE_SELECTOR)) {
        return;
      }
      if (event.ctrlKey || event.metaKey || event.altKey) {
        return;
      }
      const { key } = event;
      if (key.length !== 1 && !EDIT_KEYS.has(key)) {
        return;
      }
      event.preventDefault();
      notify();
    },
    [active, notify],
  );

  const blockEditEvent = useCallback(
    (event: React.SyntheticEvent<HTMLDivElement>) => {
      if (!active || isInteractiveTarget(event.target, KEY_INTERACTIVE_SELECTOR)) {
        return;
      }
      event.preventDefault();
      notify();
    },
    [active, notify],
  );

  const onCompositionStartCapture = useCallback(
    (event: React.CompositionEvent<HTMLDivElement>) => {
      if (!active || isInteractiveTarget(event.target, KEY_INTERACTIVE_SELECTOR)) {
        return;
      }
      event.preventDefault();
      notify();
    },
    [active, notify],
  );

  return {
    ref: containerRef,
    tabIndex: active ? -1 : undefined,
    onPointerDownCapture,
    onKeyDownCapture,
    onPasteCapture: blockEditEvent,
    onCutCapture: blockEditEvent,
    onDropCapture: blockEditEvent,
    onCompositionStartCapture,
  };
}
