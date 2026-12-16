import type { RevealScrollbarAxis, RevealScrollbarController } from '../hooks/useRevealScrollbar';

/** Marker attribute + selector shared with click-exemption consumers (decoupled from the CSS class name). */
export const REVEAL_SCROLLBAR_ATTR = 'data-reveal-scrollbar';
export const REVEAL_SCROLLBAR_SELECTOR = `[${REVEAL_SCROLLBAR_ATTR}]`;

/**
 * Thin overlay scrollbar (vertical by default; horizontal uses the same 3px -> 5px line).
 * Vertical and horizontal share the same controller shape from `useRevealScrollbar`.
 */
export function RevealScrollbar({
  controller,
  axis = 'vertical',
}: {
  controller: RevealScrollbarController;
  axis?: RevealScrollbarAxis;
}) {
  if (!controller.scrollable) {
    return null;
  }
  const { visible, thumbStyle, thumbListeners } = controller;
  return (
    <div
      className={`adl-reveal-scrollbar${axis === 'horizontal' ? ' adl-reveal-scrollbar--horizontal' : ''}`}
      data-reveal-scrollbar
      data-visible={visible}
      aria-hidden="true"
    >
      <div className="adl-reveal-scrollbar__thumb" style={thumbStyle} {...thumbListeners} />
    </div>
  );
}
