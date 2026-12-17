import React from 'react';
import { createPortal } from 'react-dom';
import { useHintCard, HintCard } from './HintCard';
import { MenuScrollArea } from './MenuScrollArea';
import { useMenuSurface } from './menuSurface';

export interface ContextMenuItem {
  id: string;
  label?: string;
  icon?: React.ReactNode;
  /** 角标徽章（如"嵌套"）：渲染在文案右侧，替代写死在 label 内的 "[xxx]" 后缀。 */
  badge?: string;
  disabled?: boolean;
  danger?: boolean;
  separator?: boolean;
  action?: () => void;
  hint?: string;
}

interface ContextMenuProps {
  items: ContextMenuItem[];
  position: { x: number; y: number };
  onClose: () => void;
}

export function ContextMenu({ items, position, onClose }: ContextMenuProps) {
  const {
    hintState,
    showHint: showHintCard,
    hideHint,
    scheduleHide,
    hintCardProps,
  } = useHintCard();
  const surface = useMenuSurface({
    open: true,
    position: { top: position.y, left: position.x },
    onClose,
    onCleanup: hideHint,
  });

  const nonSeparatorItems = items.filter((item) => !item.separator);
  const firstItemIndex = nonSeparatorItems.findIndex((item) => !item.disabled);

  const handleShowHint = (e: React.MouseEvent, hintText: string) => {
    const buttonEl = (e.target as HTMLElement).closest('button');
    const originalTitle = buttonEl?.getAttribute('title');
    if (originalTitle) {
      buttonEl?.setAttribute('data-original-title', originalTitle);
      buttonEl?.removeAttribute('title');
    }
    const btnRect = buttonEl?.getBoundingClientRect();
    if (btnRect) {
      showHintCard(hintText, btnRect);
    }
  };

  return createPortal(
    <>
      <MenuScrollArea
        ref={surface.menuRef}
        className="adl-sidebar-menu"
        role="menu"
        style={surface.style}
        measureDeps={[items.length]}
      >
        {items.map((item) => {
          if (item.separator) {
            return <div key={item.id} className="adl-sidebar-menu__sep" role="separator" />;
          }
          return (
            <button
              key={item.id}
              type="button"
              role="menuitem"
              className={`adl-sidebar-menu__item${item.danger ? ' is-danger' : ''}`}
              disabled={item.disabled}
              tabIndex={item.disabled ? -1 : 0}
              autoFocus={nonSeparatorItems.indexOf(item) === firstItemIndex}
              onClick={() => {
                if (item.disabled) {
                  return;
                }
                item.action?.();
                onClose();
              }}
            >
              {item.icon ? <span className="adl-sidebar-menu__icon">{item.icon}</span> : null}
              <span>{item.label}</span>
              {item.badge ? <span className="adl-menu-item__badge">{item.badge}</span> : null}
              {item.hint ? (
                <span
                  className={`adl-menu-item__hint${item.danger ? ' is-danger' : ''}`}
                  onMouseEnter={(e) => handleShowHint(e, item.hint!)}
                  onMouseLeave={scheduleHide}
                >
                  !
                </span>
              ) : null}
            </button>
          );
        })}
      </MenuScrollArea>
      <HintCard {...hintCardProps} placement="right">
        {hintState?.content}
      </HintCard>
    </>,
    document.body,
  );
}
