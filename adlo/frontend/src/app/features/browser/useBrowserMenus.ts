import { useRef, useState } from 'react';

export type BrowserMenuItem =
  | { id: string; separator: true }
  | { id: string; label: string; disabled?: boolean; hint?: string; action?: () => void };

interface UseBrowserMenusReturn {
  browserMenuOpen: boolean;
  setBrowserMenuOpen: React.Dispatch<React.SetStateAction<boolean>>;
  browserMenuRef: React.RefObject<HTMLDivElement | null>;
}

export function useBrowserMenus(): UseBrowserMenusReturn {
  const [browserMenuOpen, setBrowserMenuOpen] = useState(false);

  const browserMenuRef = useRef<HTMLDivElement | null>(null);

  return {
    browserMenuOpen,
    setBrowserMenuOpen,
    browserMenuRef,
  };
}
