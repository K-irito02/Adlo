import { Compartment, EditorState } from '@codemirror/state';
import type { Extension } from '@codemirror/state';
import {
  EditorView,
  lineNumbers,
  highlightActiveLineGutter,
  highlightActiveLine,
  keymap,
} from '@codemirror/view';
import { history } from '@codemirror/commands';
import { indentOnInput, bracketMatching, codeFolding } from '@codemirror/language';
import { search } from '@codemirror/search';
import { closeBrackets, closeBracketsKeymap } from '@codemirror/autocomplete';
import { getThemeExtension, getPhrasesExtension, type CmPhrases } from '../editor/cmTheme';
import { createFoldGutterExtension, type FoldTitles } from '../editor/cmFoldGutter';
import { editorCloseBracketsLanguageData } from '../editor/closeBracketsConfig';
import { gutterHoverSync } from '../editor/gutterHoverSync';
import { scrollLeftSyncExtension } from '../editor/cmScrollSync';
import type { getChunks } from '@codemirror/merge';

export const lineNumbersCompartment = new Compartment();
export const wordWrapCompartment = new Compartment();
export const foldGutterCompartment = new Compartment();
/** 语法扩展与只读态走 compartment：切换文件 / 语言 / 删除态时原位重配，不重建编辑器。 */
export const languageCompartment = new Compartment();
export const readOnlyCompartment = new Compartment();

export const COLLAPSE_UNCHANGED_CONFIG = { margin: 3, minSize: 8 } as const;

type MergeChunksResult = Exclude<ReturnType<typeof getChunks>, null>;
export type MergeChunk = MergeChunksResult['chunks'][number];

export function buildSharedExtensions(
  theme: 'light' | 'dark',
  readOnly: boolean,
  lineNumbersEnabled: boolean,
  wordWrap: boolean,
  phrases: CmPhrases,
  langExtensions: Extension[] = [],
  foldTitles?: FoldTitles,
): Extension[] {
  const gutterEnabled = lineNumbersEnabled;
  const exts: Extension[] = [
    history(),
    lineNumbersCompartment.of(gutterEnabled ? lineNumbers() : []),
    highlightActiveLineGutter(),
    highlightActiveLine(),
    bracketMatching(),
    indentOnInput(),
    search(),
    closeBrackets(),
    editorCloseBracketsLanguageData,
    keymap.of(closeBracketsKeymap),
    codeFolding(),
    foldGutterCompartment.of(gutterEnabled ? createFoldGutterExtension(foldTitles) : []),
    wordWrapCompartment.of(wordWrap ? EditorView.lineWrapping : []),
    scrollLeftSyncExtension,
    gutterHoverSync(),
    readOnlyCompartment.of(EditorState.readOnly.of(readOnly)),
    languageCompartment.of(langExtensions),
    ...(getThemeExtension(theme) as Extension[]),
    getPhrasesExtension(phrases),
  ];
  return exts;
}
