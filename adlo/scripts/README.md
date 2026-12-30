# adlo/scripts

验证脚本，供本地门禁与 M0/M1 工单取证使用：

- `golden.mjs`：用无头 `--scene/--theme/--size/--scale/--snap` 生成场景截图并与 `rune-app/tests/golden` 的 golden 比较；`--update` 显式更新 golden，视觉变化需在功能对等账本说明。
- `visual-parity.mjs`：生成旧 Oracle / 新版 / 差异图与 `report.json`。旧 Oracle 不可自动运行时显式输出 `degraded` 报告；可用 `--manual-old DIR`、`--oracle-url BASE` 或 `--oracle-cmd CMD` 提供旧截图。像素差异仅报告不阻断，`--strict` 可让降级失败。
- `scene-smoke.mjs`：无头场景树与 accessibility 断言。
- `check.mjs`：依次运行格式检查、clippy、workspace 测试、脚本测试、wasm32 check、场景 smoke 与 golden 回归。`--skip-wasm` / `--skip-tests` 用于临时排障。
- `lib/png.mjs`：零依赖的 8 位 PNG 编解码/像素差分，供视觉脚本与脚本测试共用。

常用命令：

```powershell
cd adlo
node scripts/golden.mjs
node scripts/visual-parity.mjs --scene base --theme light,dark --manual-old .screenshots/oracle-old
node scripts/check.mjs
```
