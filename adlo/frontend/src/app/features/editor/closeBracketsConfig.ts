import { EditorState, type Extension } from '@codemirror/state';

/**
 * CodeMirror `closeBrackets` 的共用配置：
 * 保留圆括号/方括号/花括号自动配对，禁用单引号与双引号自动配对。
 *
 * 默认配置把 `'` 与 `"` 当作同开同闭 token，在行首会一次输入变两个，
 * 在行尾标点后又触发补全导致连续两次输入累计三个；关闭后一次按键只输入一个引号。
 */
export const editorCloseBracketsLanguageData: Extension = EditorState.languageData.of(() => [
  { closeBrackets: { brackets: ['(', '[', '{'] } },
]);
