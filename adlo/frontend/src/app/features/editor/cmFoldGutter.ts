import { gutter, GutterMarker } from '@codemirror/view';
import { foldable, foldedRanges } from '@codemirror/language';

/** 折叠箭头的原生 `title` 文案；按折叠范围末行生成，交给浏览器原生 tooltip。 */
export interface FoldTitles {
  fold: (endLine: number) => string;
  unfold: (endLine: number) => string;
}

class FoldMarker extends GutterMarker {
  constructor(
    private open: boolean,
    private title: string | null,
  ) {
    super();
  }

  toDOM() {
    const marker = document.createElement('span');
    marker.className = `adl-cm-fold-marker adl-cm-fold-marker--${this.open ? 'open' : 'closed'}`;
    marker.setAttribute('aria-hidden', 'true');
    marker.dataset.open = String(this.open);
    // 原生 title 由浏览器渲染（变更面板要求，不再走项目自定义 tooltip）。
    if (this.title) {
      marker.title = this.title;
    }
    return marker;
  }

  eq(other: FoldMarker) {
    return this.open === other.open && this.title === other.title;
  }
}

export function createFoldGutterExtension(titles?: FoldTitles) {
  return gutter({
    class: 'cm-foldGutter',
    lineMarker(view, line) {
      try {
        const doc = view.state.doc;
        const lineNum = doc.lineAt(line.from).number;

        const range = foldable(view.state, line.from, line.to);
        if (range) {
          const endLine = doc.lineAt(range.to).number;
          return new FoldMarker(true, titles ? titles.fold(endLine) : null);
        }

        let foldedEndLine: number | null = null;
        foldedRanges(view.state).between(0, doc.length, (from, to) => {
          const startLine = doc.lineAt(from).number;
          if (lineNum === startLine) {
            foldedEndLine = doc.lineAt(to).number;
          }
        });
        if (foldedEndLine !== null) {
          return new FoldMarker(false, titles ? titles.unfold(foldedEndLine) : null);
        }

        return null;
      } catch {
        return null;
      }
    },
    initialSpacer: () => new FoldMarker(true, null),
  });
}
