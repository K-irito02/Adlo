import { RangeSet, type Extension, type Range, type Text } from '@codemirror/state';
import { GutterMarker, lineNumberMarkers } from '@codemirror/view';

export interface LineNumberHighlight {
  /** 1-based CodeMirror document line numbers. */
  lines: ReadonlySet<number>;
  className: string;
}

class LineNumberHighlightMarker extends GutterMarker {
  elementClass: string;

  constructor(className: string) {
    super();
    this.elementClass = className;
  }

  eq(other: GutterMarker): boolean {
    return other instanceof LineNumberHighlightMarker && other.elementClass === this.elementClass;
  }
}

/**
 * Adds CSS classes to the line-number gutter elements for the requested lines.
 * No `toDOM` is defined, so the gutter still renders the real line number text.
 */
export function buildLineNumberHighlightsExtension(
  doc: Text,
  highlights: readonly LineNumberHighlight[],
): Extension {
  const markers: Range<GutterMarker>[] = [];
  for (const highlight of highlights) {
    for (const lineNumber of highlight.lines) {
      if (!Number.isInteger(lineNumber) || lineNumber < 1 || lineNumber > doc.lines) {
        continue;
      }
      markers.push(
        new LineNumberHighlightMarker(highlight.className).range(doc.line(lineNumber).from),
      );
    }
  }
  if (markers.length === 0) {
    return [];
  }
  return lineNumberMarkers.of(RangeSet.of(markers, true));
}
