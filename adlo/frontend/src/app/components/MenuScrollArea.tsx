import React, { forwardRef, useCallback, type DependencyList, type HTMLAttributes } from 'react';
import { useRevealScrollbar } from '../hooks/useRevealScrollbar';
import { RevealScrollbar } from './RevealScrollbar';

interface MenuScrollAreaProps extends HTMLAttributes<HTMLDivElement> {
  children: React.ReactNode;
  /** 内容 / 打开态变化时触发滚动几何重测。 */
  measureDeps?: DependencyList;
  /** 内层滚动容器的附加类名。 */
  scrollClassName?: string;
}

/**
 * Menu-card scroll host: hides the native scrollbar and overlays the project's
 * thin vertical + horizontal scrollbars (same 3px -> 5px line visual).
 */
export const MenuScrollArea = forwardRef<HTMLDivElement, MenuScrollAreaProps>(
  function MenuScrollArea(
    { children, measureDeps = [], scrollClassName, className, onMouseEnter, onMouseLeave, ...rest },
    ref,
  ) {
    const vertical = useRevealScrollbar(measureDeps, 'vertical');
    const horizontal = useRevealScrollbar(measureDeps, 'horizontal');
    const { scrollRef: verticalRef } = vertical;
    const { scrollRef: horizontalRef } = horizontal;
    const setScrollRef = useCallback(
      (el: HTMLDivElement | null) => {
        verticalRef.current = el;
        horizontalRef.current = el;
      },
      [verticalRef, horizontalRef],
    );

    return (
      <div
        ref={ref}
        className={`adl-menu-scroll-host${className ? ` ${className}` : ''}`}
        onMouseEnter={(event) => {
          vertical.hoverProps.onMouseEnter();
          horizontal.hoverProps.onMouseEnter();
          onMouseEnter?.(event);
        }}
        onMouseLeave={(event) => {
          vertical.hoverProps.onMouseLeave();
          horizontal.hoverProps.onMouseLeave();
          onMouseLeave?.(event);
        }}
        {...rest}
      >
        <div
          ref={setScrollRef}
          className={`adl-menu-scroll-area${scrollClassName ? ` ${scrollClassName}` : ''}`}
        >
          {children}
        </div>
        <RevealScrollbar
          controller={vertical.scrollable ? { ...vertical, visible: true } : vertical}
        />
        <RevealScrollbar
          axis="horizontal"
          controller={horizontal.scrollable ? { ...horizontal, visible: true } : horizontal}
        />
      </div>
    );
  },
);
