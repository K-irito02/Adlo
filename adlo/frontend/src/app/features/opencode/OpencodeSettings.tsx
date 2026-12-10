import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useTCopy } from '@i18n/useTCopy';
import { formatT } from '@i18n/formatT';
import { useAppStore } from '@stores/slicedStore';
import { useAppActions } from '@hooks/useAppActions';
import { anchorFor } from '@components/settings/settingsSearchIndex';
import { SettingsHeader } from '@components/settings/SettingsHeader';
import { SettingsHintButton } from '@components/settings/SettingsHintButton';
import { SettingsRefreshButton } from '@components/settings/SettingsRefreshButton';
import { ConfirmDialog } from '@components/ConfirmDialog';
import {
  HarnessVersionCard,
  type HarnessVersionCardHandle,
} from '@features/harness/HarnessVersionCard';
import { useHarnessBlockRefresh } from '@features/harness/hooks/useHarnessBlockRefresh';
import { resetHarnessVersionOps } from '@features/harness/harnessVersionOps';
import type { OpencodeBridge, OpencodeSourceStatus } from '@shared/ipc/opencode';
import {
  createOpencodeVersionBridge,
  peekOpencodeSource,
  patchOpencodeIsolatedSessionDb,
  prefetchOpencodeSnapshot,
  resetOpencodeSnapshotCache,
} from './opencodeVersionBridge';
import { OpencodeOfficialLinksCard } from './sub-components/OpencodeOfficialLinksCard';
import { OpencodeSourceSummaryCard } from './sub-components/OpencodeSourceSummaryCard';
import { OpencodeVersionSourceNote } from './sub-components/OpencodeVersionSourceNote';
import { executeOpencodeResetPlan } from '@shared/settings-reset/opencodeReset';
import { isTauriShell, subscribeChannel } from '../../../tauri-bridge/tauri-shared';

/**
 * 会话数据库开关行（OpenCode 专属来源插槽）：只控制「是否使用独立会话数据库」
 * + 说明小字。
 *
 * 这一项是「来源级偏好」，不是版本操作：不走卡片的忙碌门（`run`），否则整卡
 * 一起置灰、读数扫光，还要等一次完整快照重载才回落——表现为「开关很慢、其它
 * 设置项跟着变」。这里用本地乐观值立即翻转，失败回滚并提示。
 */
function SessionDbRows({
  bridge,
  source,
  disabled,
  notify,
  onSaved,
}: {
  bridge: OpencodeBridge | undefined;
  source: OpencodeSourceStatus | null;
  disabled: boolean;
  notify: (message: string, tone: 'success' | 'error') => void;
  /** 写盘成功后回调：宿主同步会话级缓存（不重载整卡），参数为写入后的值。 */
  onSaved: (enabled: boolean) => void;
}) {
  const { t } = useTCopy();
  const remote = source?.isolatedSessionDb;
  const [enabled, setEnabled] = useState(remote ?? false);
  const [pending, setPending] = useState(false);

  // 快照刷新 / 组级恢复 / 切组回来后以服务端值为准；快照缺失（读取失败）时保留本地值，
  // 避免一次失败的重载把用户刚切换的开关弹回旧状态。
  useEffect(() => {
    if (remote !== undefined) {
      setEnabled(remote);
    }
  }, [remote]);

  const toggle = () => {
    if (!bridge || pending) {
      return;
    }
    const next = !enabled;
    setEnabled(next);
    setPending(true);
    void (async () => {
      try {
        const result = await bridge.setIsolatedSessionDb(next);
        if (!result.ok) {
          setEnabled(!next);
          notify(result.error.message || t.harnessVersionOpFailed, 'error');
        } else {
          // 成功不弹 toast：开关本身就是反馈。同步宿主缓存与侧边栏聚合判定，
          // 但不重载整卡（重载会拖慢、并可能被旧快照覆盖）。
          onSaved(next);
        }
      } catch {
        setEnabled(!next);
        notify(t.harnessVersionOpFailed, 'error');
      } finally {
        setPending(false);
      }
    })();
  };

  return (
    <div
      className="adl-settings-row adl-harness-version__row--center"
      data-settings-row={t.opencodeSessionDb}
    >
      <div className="adl-settings-row__label">
        <div className="adl-settings-row__label-text">
          <SettingsHintButton content={t.opencodeSessionDbHint} />
          <span>{t.opencodeSessionDb}</span>
        </div>
        <small>{t.opencodeSessionDbNote}</small>
      </div>
      <div className="adl-settings-row__control">
        <button
          type="button"
          role="switch"
          aria-checked={enabled}
          aria-label={t.opencodeSessionDb}
          disabled={disabled || !bridge || pending}
          className={`adl-settings-toggle${enabled ? ' is-on' : ''}`}
          onClick={toggle}
        >
          <span className="adl-settings-toggle__track">
            <span className="adl-settings-toggle__thumb" />
          </span>
        </button>
      </div>
    </div>
  );
}

/**
 * 解析 OpenCode 的来源偏好（来源行说明小字使用）。
 *
 * `resolvedByMode[mode]` 是忽略运行态的偏好解析；`systemPinned` 只用于「系统托管」
 * 说明文案（偏好为系统安装或解析落在系统安装都算用户把版本交给系统维护）。
 * 行级显隐（当前版本行 / 会话库开关）不读这里，统一用卡片派生的 `systemManaged`。
 */
function resolveOpencodeSource(source: OpencodeSourceStatus | null) {
  const mode = source?.versionSource.mode ?? 'auto';
  const resolved = source?.versionSource.resolvedByMode?.[mode] ?? null;
  return { mode, resolved, systemPinned: mode === 'system' || resolved === 'system' };
}

/**
 * 「OpenCode CLI」设置组：通用版本卡片 + OpenCode 专属插槽。
 *
 * 与 DSH 组共享同一套后端版本内核（`adl_harness_version`），但没有运行态
 * （无端口/标签/auth）；安装产物是自包含 exe，终端 PATH 注入由服务端在
 * 新会话创建时完成。
 */
export function OpencodeSettings() {
  const { t } = useTCopy();
  const showToast = useAppStore((s) => s.showToast);
  const actions = useAppActions();
  const rawBridge = typeof window !== 'undefined' ? window.digitalLife?.opencode : undefined;
  const opencodeGroupResetPending = useAppStore((s) => s.opencodeGroupResetPending);
  const consumeOpencodeGroupReset = useAppStore((s) => s.consumeOpencodeGroupReset);
  const setOpencodeBlocksAtDefault = useAppStore((s) => s.setOpencodeBlocksAtDefault);
  const [summarySource, setSummarySource] = useState<OpencodeSourceStatus | null>(() =>
    peekOpencodeSource(),
  );

  const bridge = useMemo(
    () =>
      createOpencodeVersionBridge({
        bridge: rawBridge,
        toolName: t.settingsOpencode,
        t,
        testSource: actions.testSource,
        saveSourceConfig: actions.saveSourceConfig,
        notify: (message, tone) => {
          showToast(message, tone);
        },
        onSource: (source) => {
          // 摘要卡数据源：失败时清空，进入骨架→超时失败态（不保留上一次的「当前」）。
          setSummarySource(source);
          if (!source) {
            return;
          }
          // 聚合信号（供侧边栏行禁用判定；来源未知时保持启用 fail-open）。
          setOpencodeBlocksAtDefault(
            source.versionSource.mode === 'auto' && source.isolatedSessionDb === false,
          );
        },
      }),
    [
      rawBridge,
      t,
      actions.testSource,
      actions.saveSourceConfig,
      showToast,
      setOpencodeBlocksAtDefault,
    ],
  );

  // 组级恢复后强制卡片重挂：重挂经 peek 拿到重置后的新鲜快照并静默再验证。
  const [cardEpoch, setCardEpoch] = useState(0);
  const [groupResetOpen, setGroupResetOpen] = useState(false);
  const [groupResetBusy, setGroupResetBusy] = useState(false);
  const cardRef = useRef<HarnessVersionCardHandle>(null);
  // 块级刷新：卡片忙碌时禁用按钮，点击驱动整卡重载（宿主侧状态与 DSH 共用）。
  const {
    refreshingAll,
    cardBusy,
    setCardBusy,
    refreshAll: handleRefreshAll,
  } = useHarnessBlockRefresh(cardRef);

  // 卸载兜底：pending 置位后若组件在消费前卸载，清信号避免下次挂载"迟到弹窗"。
  useEffect(
    () => () => {
      useAppStore.getState().consumeOpencodeGroupReset();
    },
    [],
  );

  // Tauri 壳：官方 /update 覆盖 live exe 后由后端推送事件，触发静默刷新。
  useEffect(() => {
    if (!isTauriShell()) {
      return;
    }
    return subscribeChannel<void>('digital-life://opencode-version-changed', () => {
      // 不清快照：渐进加载会先用本地状态覆盖当前版本，同时沿用缓存中的目录/来源，
      // 避免卡片在远端读数回来前短暂丢失管理行。
      void cardRef.current?.refreshAll();
    });
  }, []);

  const openGroupResetDialog = useCallback(() => {
    if (groupResetOpen || groupResetBusy) {
      return;
    }
    consumeOpencodeGroupReset();
    setGroupResetOpen(true);
  }, [consumeOpencodeGroupReset, groupResetOpen, groupResetBusy]);

  useEffect(() => {
    if (!opencodeGroupResetPending) {
      return;
    }
    openGroupResetDialog();
  }, [opencodeGroupResetPending, openGroupResetDialog]);

  const handleGroupConfirm = useCallback(() => {
    if (groupResetBusy) {
      return;
    }
    if (!rawBridge) {
      setGroupResetOpen(false);
      showToast(t.harnessVersionOpFailed, 'error');
      return;
    }
    setGroupResetBusy(true);
    setGroupResetOpen(false);
    void (async () => {
      try {
        const result = await executeOpencodeResetPlan({
          saveVersionSource: async (mode) => (await rawBridge.saveVersionSource(mode)).ok,
          setIsolatedSessionDb: async (enabled) =>
            (await rawBridge.setIsolatedSessionDb(enabled)).ok,
        });
        if (!result.ok) {
          showToast(t.harnessVersionOpFailed, 'error');
          return;
        }
        showToast(t.settingsResetComplete, 'success');
        // 先清旧快照再预热：否则预热 no-op，重挂首帧闪现旧值。
        resetOpencodeSnapshotCache();
        await prefetchOpencodeSnapshot();
        resetHarnessVersionOps('opencode');
        setCardEpoch((epoch) => epoch + 1);
      } catch {
        showToast(t.harnessVersionOpFailed, 'error');
      } finally {
        setGroupResetBusy(false);
      }
    })();
  }, [groupResetBusy, rawBridge, showToast, t]);

  const handleGroupCancel = useCallback(() => {
    setGroupResetOpen(false);
  }, []);

  const groupResetTitle = formatT(t, 'settingsResetGroupConfirmTitle', {
    group: t.settingsOpencode,
  });
  const groupResetMessage = formatT(t, 'settingsResetGroupConfirmMessage', {
    group: t.settingsOpencode,
  });

  return (
    <div className="adl-settings-section adl-opencode-settings">
      <div
        className="adl-settings-storage__header adl-settings-storage__header--section"
        data-settings-anchor={anchorFor('opencode', 'version')}
      >
        <SettingsHintButton content={t.opencodeVersionHint} />
        <SettingsHeader
          title={t.opencodeVersionTitle}
          action={
            <SettingsRefreshButton
              block
              label={t.opencodeVersionTitle}
              spinning={refreshingAll}
              disabled={cardBusy}
              onRefresh={handleRefreshAll}
            />
          }
        />
      </div>
      <HarnessVersionCard
        key={cardEpoch}
        ref={cardRef}
        bridge={bridge}
        onBusyChange={setCardBusy}
        slots={{
          // 块头复用 OpenCode 组原有块头（锚点 + 问号 + 版本管理标题）。
          hideHeader: true,
          sourceOptions: [
            { value: 'auto', label: t.opencodeSourceAuto },
            { value: 'system', label: t.opencodeSourceSystem },
            { value: 'host', label: t.opencodeSourceHost },
          ],
          sourceHint: t.opencodeSourceHint,
          descSource: t.opencodeSourceDesc,
          sourceNote: ({ sourceExtra }) => {
            const { mode, resolved, systemPinned } = resolveOpencodeSource(sourceExtra);
            return (
              <OpencodeVersionSourceNote
                systemPinned={systemPinned}
                resolvedSource={resolved}
                mode={mode}
              />
            );
          },
          currentHint: t.opencodeCurrentVersionHint,
          descCurrent: t.opencodeCurrentVersionDesc,
          checkHint: t.opencodeUpdateHint,
          descCheck: t.opencodeUpdateDesc,
          stableHint: t.opencodeStableHint,
          descStable: t.opencodeStableDesc,
          prereleaseHint: t.opencodePrereleaseHint,
          descPrerelease: t.opencodePrereleaseDesc,
          sourceFooter: ({ systemManaged, sourceExtra, disabled }) => {
            // 系统安装生效时版本由用户自行维护，宿主侧不注入任何东西，
            // 「独立会话数据库」也随之失去意义，一并隐藏。
            // 判据直接用卡片派生的 systemManaged，避免与卡片的隐行规则各写一套。
            if (systemManaged) {
              return null;
            }
            return (
              <SessionDbRows
                bridge={rawBridge}
                source={sourceExtra}
                disabled={disabled}
                notify={showToast}
                onSaved={(enabled) => {
                  // 同步会话级缓存（模块 + ops 快照），不发起网络重载：避免
                  // 「写盘成功但目录腿失败」弹加载失败、以及旧快照把开关按回旧值。
                  const patched = patchOpencodeIsolatedSessionDb(enabled);
                  if (patched) {
                    setSummarySource(patched);
                    setOpencodeBlocksAtDefault(
                      patched.versionSource.mode === 'auto' && enabled === false,
                    );
                  }
                }}
              />
            );
          },
          // 官方版本信息行：卡片渲染为卡内末行。
          footer: <OpencodeOfficialLinksCard />,
        }}
      />
      <OpencodeSourceSummaryCard source={summarySource} />

      <ConfirmDialog
        open={groupResetOpen}
        title={groupResetTitle}
        message={groupResetMessage}
        confirmLabel={t.confirm}
        cancelLabel={t.cancel}
        onConfirm={handleGroupConfirm}
        onCancel={handleGroupCancel}
      />
    </div>
  );
}
