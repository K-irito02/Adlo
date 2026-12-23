import { useEffect, useRef } from 'react';
import type { CommandMeta } from '../commands/defaultCommands';
import { isReservedSystemKeybind, recordKeybind, signatures } from '../../shared/keybinds';

export interface UseKeyCaptureArgs {
  activeId: string | null;
  commands: CommandMeta[];
  keybinds: Record<string, string | undefined>;
  onRecord: (id: string, keybind: string) => void;
  onConflict: (id: string, keybind: string, conflicts: CommandMeta[]) => void;
  /** 录到系统/输入法保留组合时调用（可选；不传则静默忽略）。 */
  onReserved?: (id: string, keybind: string) => void;
  onStop: () => void;
}

export function useKeyCapture(args: UseKeyCaptureArgs): void {
  const argsRef = useRef(args);
  argsRef.current = args;

  useEffect(() => {
    if (!args.activeId) {
      return;
    }

    const onKeyDown = (event: KeyboardEvent) => {
      event.preventDefault();
      event.stopPropagation();
      event.stopImmediatePropagation();

      const current = argsRef.current;
      const activeId = current.activeId;
      if (!activeId) {
        return;
      }

      // 输入法组字按键属于 IME，不录入为应用快捷键。
      if (event.isComposing || event.keyCode === 229) {
        return;
      }

      if (event.key === 'Escape') {
        current.onStop();
        return;
      }

      const hasModifier = event.ctrlKey || event.metaKey || event.altKey || event.shiftKey;
      if (!hasModifier && (event.key === 'Backspace' || event.key === 'Delete')) {
        current.onRecord(activeId, 'none');
        return;
      }

      const kb = recordKeybind(event);
      if (kb === null) {
        return;
      }

      if (isReservedSystemKeybind(kb)) {
        current.onReserved?.(activeId, kb);
        return;
      }

      const pressedSigs = signatures(kb);
      const conflicts = current.commands.filter((cmd) => {
        if (cmd.id === activeId) {
          return false;
        }
        const otherKb = current.keybinds[cmd.id] ?? cmd.defaultKeybind;
        if (!otherKb || otherKb === 'none') {
          return false;
        }
        const otherSigs = signatures(otherKb);
        return otherSigs.some((sig) => pressedSigs.includes(sig));
      });

      if (conflicts.length > 0) {
        current.onConflict(activeId, kb, conflicts);
        return;
      }

      current.onRecord(activeId, kb);
    };

    document.addEventListener('keydown', onKeyDown, true);
    return () => document.removeEventListener('keydown', onKeyDown, true);
  }, [args.activeId]);
}
