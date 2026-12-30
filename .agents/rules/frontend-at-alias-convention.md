---
description: 前端 `@` 路径别名导入约定，禁止相对路径深层嵌套
globs: adlo/frontend/src/**/*.ts,adlo/frontend/src/**/*.tsx
alwaysApply: false
---

> **历史规则（已移除实现）**：本规则针对的 Tauri/React/WebView2/旧前端实现已随全面 Rune 迁移（ADR 0071/0074）删除，不再作为当前实现约束；仅保留给历史分支/审查取证。现行规则见 [project-overview.md](./project-overview.md)、[codebase-map.md](./codebase-map.md) 与 `adlo/rune-app/`。

# 前端 `@` 路径别名约定

所有 TypeScript/TSX 文件必须通过预定义的 `@` 路径别名导入模块，禁止使用相对路径深层嵌套导入。

## 正确示例

```typescript
import { useAppStore } from '@stores/slicedStore';
import { TooltipSimple } from '@components/Tooltip';
import { useTCopy } from '@i18n/useTCopy';
import type { BrowserTabState } from '@stores/slices/browserSlice';
import { isTauriShell } from '@shared/env';
```

## 错误示例

```typescript
import { useAppStore } from '../../stores/slicedStore';
import { isTauriShell } from '../../../shared/env';
```

## 适用场景

所有跨目录导入必须使用 `@` 别名。别名列表在 `vite.config.ts` 和 `tsconfig.json` 中同步维护，新增别名需双端同时更新。
