// @vitest-environment node
import { readFileSync } from 'node:fs';
import ts from 'typescript';
import { describe, expect, it } from 'vitest';

function parse(relativePath: string) {
  const fileName = new URL(relativePath, import.meta.url).pathname;
  const source = readFileSync(new URL(relativePath, import.meta.url), 'utf8');
  const sf = ts.createSourceFile(
    fileName,
    source,
    ts.ScriptTarget.Latest,
    true,
    fileName.endsWith('.tsx') ? ts.ScriptKind.TSX : ts.ScriptKind.TS,
  );
  return { sf };
}

function collect<T extends ts.Node>(
  sf: ts.SourceFile,
  predicate: (node: ts.Node) => node is T,
): T[] {
  const matches: T[] = [];
  const visit = (node: ts.Node) => {
    if (predicate(node)) {
      matches.push(node);
    }
    ts.forEachChild(node, visit);
  };
  visit(sf);
  return matches;
}

function findJsxElement(sf: ts.SourceFile, tagName: string): ts.JsxOpeningLikeElement | undefined {
  return collect(
    sf,
    (node): node is ts.JsxOpeningLikeElement =>
      (ts.isJsxSelfClosingElement(node) || ts.isJsxOpeningElement(node)) &&
      node.tagName.getText(sf) === tagName,
  )[0];
}

function jsxAttrText(sf: ts.SourceFile, element: ts.JsxOpeningLikeElement, name: string): string {
  const attr = element.attributes.properties.find(
    (prop): prop is ts.JsxAttribute => ts.isJsxAttribute(prop) && prop.name.getText(sf) === name,
  );
  if (!attr?.initializer) {
    return '';
  }
  return ts.isJsxExpression(attr.initializer)
    ? (attr.initializer.expression?.getText(sf) ?? '')
    : '';
}

function hasJsxSpread(sf: ts.SourceFile, name: string): boolean {
  return (
    collect(
      sf,
      (node): node is ts.JsxSpreadAttribute =>
        ts.isJsxSpreadAttribute(node) && node.expression.getText(sf) === name,
    ).length > 0
  );
}

function hasCall(sf: ts.SourceFile, name: string): boolean {
  return (
    collect(
      sf,
      (node): node is ts.CallExpression =>
        ts.isCallExpression(node) && node.expression.getText(sf) === name,
    ).length > 0
  );
}

describe('文件/变更面板预览编辑一致性接线（AST 级）', () => {
  it('文件/变更面板共用同一套只读编辑尝试拦截与预览/编辑切换组件', () => {
    const filesPanel = parse('./panels/FilesPanel.tsx');
    const changesPanel = parse('./panels/ChangesPanel.tsx');
    const changesTopToolbar = parse('./panels/ChangesTopToolbar.tsx');

    expect(hasCall(filesPanel.sf, 'useReadOnlyEditGuard')).toBe(true);
    expect(hasCall(changesPanel.sf, 'useReadOnlyEditGuard')).toBe(true);
    expect(hasJsxSpread(filesPanel.sf, 'editGuard')).toBe(true);
    expect(hasJsxSpread(changesPanel.sf, 'editGuard')).toBe(true);
    expect(findJsxElement(filesPanel.sf, 'PreviewEditToggle')).toBeTruthy();
    expect(findJsxElement(changesTopToolbar.sf, 'PreviewEditToggle')).toBeTruthy();
  });

  it('文件面板编辑模式可编辑、预览模式只读', () => {
    const { sf } = parse('./EditorSurfaceShell.tsx');
    const codeEditor = findJsxElement(sf, 'CodeEditor');
    expect(codeEditor).toBeTruthy();
    expect(jsxAttrText(sf, codeEditor!, 'readOnly')).toBe(
      'previewEnabled || editorOptions.standardOptions.readOnly',
    );
    expect(jsxAttrText(sf, codeEditor!, 'onChange')).toBe('props.onEditorChange');
  });

  it('变更面板编辑模式 DiffViewer 可编辑并回写，删除态与预览模式只读且共用最新正文', () => {
    const { sf } = parse('./panels/DiffEditorSection.tsx');
    const diffViewer = findJsxElement(sf, 'DiffViewer');
    expect(diffViewer).toBeTruthy();
    expect(jsxAttrText(sf, diffViewer!, 'readOnly')).toBe('deletedChange');
    expect(jsxAttrText(sf, diffViewer!, 'onChange')).toBe('handleDiffChange');
    expect(hasCall(sf, 'useDebouncedFileEdit')).toBe(true);

    const codeEditor = findJsxElement(sf, 'CodeEditor');
    expect(jsxAttrText(sf, codeEditor!, 'value')).toBe('previewContent');
    expect(jsxAttrText(sf, codeEditor!, 'readOnly')).toBe('true');
    const markdownPreview = findJsxElement(sf, 'LazyMarkdownPreviewWrapper');
    expect(jsxAttrText(sf, markdownPreview!, 'content')).toBe('previewContent');
  });

  it('变更面板删除态/预览态激活只读守卫并传入删除专用文案', () => {
    const { sf } = parse('./panels/ChangesPanel.tsx');
    const declaration = collect(
      sf,
      (node): node is ts.VariableDeclaration =>
        ts.isVariableDeclaration(node) && node.name.getText(sf) === 'readOnlySurfaceActive',
    )[0];
    expect(declaration).toBeTruthy();
    const condition = declaration!.initializer?.getText(sf) ?? '';
    expect(condition).toContain('changeDeleted');
    expect(condition).toContain('previewEnabled');

    const guardCall = collect(
      sf,
      (node): node is ts.CallExpression =>
        ts.isCallExpression(node) && node.expression.getText(sf) === 'useReadOnlyEditGuard',
    )[0];
    expect(guardCall?.arguments[0]?.getText(sf)).toBe('readOnlySurfaceActive');
    expect(guardCall?.arguments[1]?.getText(sf) ?? '').toContain('fileDeletedReadOnlyToast');
  });
});
