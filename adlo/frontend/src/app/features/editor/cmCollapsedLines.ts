import { Decoration, EditorView, WidgetType } from '@codemirror/view';
import type { Extension, Text } from '@codemirror/state';
import type { CollapsedLineRange } from '@features/diff-viewer/heavyLineDiff';

class CollapsedLinesWidget extends WidgetType {
  constructor(
    private readonly count: number,
    private readonly label: string,
    private readonly onExpand: () => void,
  ) {
    super();
  }

  eq(other: CollapsedLinesWidget): boolean {
    return other.count === this.count && other.label === this.label;
  }

  toDOM(): HTMLElement {
    // 真实 button：键盘可聚焦并用 Enter/Space 展开，符合设计系统硬规则。
    const element = document.createElement('button');
    element.type = 'button';
    element.className = 'adl-cm-collapsed-lines';
    element.title = this.label;
    const text = document.createElement('span');
    text.className = 'adl-cm-collapsed-lines__text';
    text.textContent = this.label;
    element.appendChild(text);
    element.addEventListener('click', (event) => {
      event.preventDefault();
      event.stopPropagation();
      this.onExpand();
    });
    return element;
  }
}

/**
 * Replaces auto-collapsed unchanged blocks with a clickable dashed separator.
 * Manual folds from the fold gutter keep CodeMirror's own "…" placeholder.
 */
export function buildCollapsedLinesExtension(
  doc: Text,
  ranges: readonly CollapsedLineRange[],
  labelFor: (count: number) => string,
  onExpand: (range: CollapsedLineRange) => void,
): Extension {
  const decorations = ranges
    .filter(
      (range) => range.fromLine >= 1 && range.toLine >= range.fromLine && range.toLine <= doc.lines,
    )
    .map((range) => {
      const count = range.toLine - range.fromLine + 1;
      return Decoration.replace({
        block: true,
        widget: new CollapsedLinesWidget(count, labelFor(count), () => onExpand(range)),
      }).range(doc.line(range.fromLine).from, doc.line(range.toLine).to);
    });
  if (decorations.length === 0) {
    return [];
  }
  return EditorView.decorations.of(Decoration.set(decorations, true));
}
