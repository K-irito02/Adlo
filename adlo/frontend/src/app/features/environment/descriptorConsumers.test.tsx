import React from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import type { CopyDict } from '@i18n';
import { TCopyProvider } from '@i18n/TCopyContext';
import { environmentZh } from '@i18n/zh-CN/environment';
import { environmentEn } from '@i18n/en-US/environment';
import {
  ENV_DEP_DESCRIPTORS,
  ENV_DEPENDENCY_KEYS,
  envDepDescriptorForKey,
  isEnvDepReadOnlyKey,
  type EnvBackendDepKey,
  type EnvDepDescriptor,
} from '../../../shared/envDeps';
import { countEnvReadyDeps, ENV_READY_TOTAL } from './EnvironmentSettings';
import { envDepLabel } from './depLabels';
import { EnvDepRow, sourceLabelFor, type EnvDepKey, type EnvDepRowActions } from './EnvDepRow';
import { RUNBOOKS, type RunbookKey } from './runbooks';
import type { EnvDependencyState, EnvStatus } from '../../../shared/ipc/env';

const mockT = new Proxy({} as Record<string, string>, {
  get: (_, key) => (typeof key === 'string' ? key : ''),
}) as unknown as CopyDict;

function TestProvider({ children }: { children: React.ReactNode }) {
  return (
    <TCopyProvider t={mockT} locale="zh-CN">
      {children}
    </TCopyProvider>
  );
}

function depState(patch: Partial<EnvDependencyState> = {}): EnvDependencyState {
  return {
    mode: 'auto',
    effective: 'host',
    origin: 'path',
    installedVersion: '1.2.3',
    baselineVersion: '1.0.0',
    meetsBaseline: true,
    path: 'C:/bin/tool.exe',
    ...patch,
  };
}

function readyStatus(): EnvStatus {
  const deps = Object.fromEntries(
    ENV_DEPENDENCY_KEYS.map((key) => {
      const descriptor = envDepDescriptorForKey(key);
      if (descriptor?.versionless === true) {
        return [key, depState({ installedVersion: null, baselineVersion: '' })];
      }
      return [key, depState()];
    }),
  );
  return {
    ...deps,
    netprobe: { registryOk: true, registryLatencyMs: 5, ciTokenConfigured: false },
    task: null,
    dataDir: 'C:/data-root',
    dshReady: true,
  } as unknown as EnvStatus;
}

function statusFor(descriptor: EnvDepDescriptor, mode: 'missing' | 'ready'): EnvStatus {
  const status = readyStatus();
  if (descriptor.wireShape === 'probe') {
    status.netprobe = {
      registryOk: mode === 'ready',
      registryLatencyMs: mode === 'ready' ? 5 : 0,
      ciTokenConfigured: false,
    };
    return status;
  }
  const key = descriptor.key as EnvBackendDepKey;
  status[key] =
    mode === 'missing'
      ? depState({
          effective: 'none',
          origin: descriptor.key === 'webview2' ? 'registry' : 'path',
          installedVersion: null,
          baselineVersion: descriptor.versionless ? '' : '1.0.0',
          meetsBaseline: false,
          path: null,
        })
      : depState({
          effective: descriptor.key === 'adlserver' ? 'system' : 'host',
          origin:
            descriptor.key === 'webview2'
              ? 'registry'
              : descriptor.key === 'adlserver'
                ? 'bundled'
                : 'path',
          installedVersion: descriptor.versionless ? null : '1.2.3',
          baselineVersion:
            descriptor.baselineField === 'node.stable'
              ? '24.0.0'
              : descriptor.versionless
                ? ''
                : '1.0.0',
          meetsBaseline: true,
          path: 'C:/bin/tool.exe',
        });
  return status;
}

function makeActions(): EnvDepRowActions {
  return {
    selectSource: vi.fn(async () => true),
    requestInstall: vi.fn(),
    uninstall: vi.fn(async () => true),
    reinstall: vi.fn(async () => true),
    setCustomPath: vi.fn(async () => true),
    copyForAgent: vi.fn(async () => true),
    goGroup: vi.fn(),
    openExternal: vi.fn(),
  };
}

afterEach(() => {
  cleanup();
});

describe('environment descriptor consumers', () => {
  it('maps descriptor copy keys, runbooks and labels for every dependency', () => {
    const zh = environmentZh as unknown as Record<string, string>;
    const en = environmentEn as unknown as Record<string, string>;
    const t = environmentZh as unknown as CopyDict;
    for (const descriptor of ENV_DEP_DESCRIPTORS) {
      const keys = [
        descriptor.labelKey,
        descriptor.descKey,
        descriptor.hintKey,
        descriptor.missingStatusKey,
      ];
      for (const key of keys) {
        expect(Object.hasOwn(zh, key), `zh missing ${key}`).toBe(true);
        expect(Object.hasOwn(en, key), `en missing ${key}`).toBe(true);
      }
      expect(RUNBOOKS[descriptor.runbook as RunbookKey], descriptor.runbook).toBeTruthy();
      expect(envDepLabel(t, descriptor.uiKey)).toBe(zh[descriptor.labelKey]);
    }
    expect(envDepLabel(t, 'model')).toBe(zh.environmentDepModel);
    expect(envDepLabel(t, 'bogus')).toBe('bogus');
  });

  it('derives ready total and counts from dependency descriptors', () => {
    expect(ENV_READY_TOTAL).toBe(ENV_DEPENDENCY_KEYS.length);
    expect(countEnvReadyDeps(readyStatus())).toBe(ENV_DEPENDENCY_KEYS.length);
    for (const key of ENV_DEPENDENCY_KEYS) {
      const status = readyStatus();
      status[key] = depState({ effective: 'none', meetsBaseline: false, path: null });
      expect(countEnvReadyDeps(status), key).toBe(ENV_DEPENDENCY_KEYS.length - 1);
    }
  });

  it('renders row title, copy, pill, installability and official links from descriptors', () => {
    for (const descriptor of ENV_DEP_DESCRIPTORS) {
      const actions = makeActions();
      const status = statusFor(descriptor, 'missing');
      render(
        <TestProvider>
          <EnvDepRow
            dep={descriptor.uiKey as EnvDepKey}
            status={status}
            busy={false}
            isTauri={true}
            actions={actions}
          />
        </TestProvider>,
      );
      const row = screen.getByTestId(`env-dep-${descriptor.uiKey}`);
      expect(row.textContent, `${descriptor.key} title`).toContain(descriptor.labelKey);
      expect(row.textContent, `${descriptor.key} desc`).toContain(descriptor.descKey);
      expect(row.querySelector('.adl-icon-button--info'), `${descriptor.key} hint`).not.toBeNull();
      if (descriptor.wireShape === 'dependency') {
        expect(row.textContent, `${descriptor.key} pill`).toContain(descriptor.missingStatusKey);
      }
      expect(
        within(row).queryByRole('button', { name: 'environmentInstall' }) !== null,
        `${descriptor.key} install`,
      ).toBe(descriptor.installable && !isEnvDepReadOnlyKey(descriptor.key));
      const operable =
        !isEnvDepReadOnlyKey(descriptor.key) &&
        (descriptor.sourceModes.includes('host') || descriptor.sourceModes.includes('custom'));
      expect(
        within(row).queryByLabelText('environmentSwitch') !== null,
        `${descriptor.key} source switch`,
      ).toBe(operable);
      const hasOfficial = descriptor.officialUrl !== null && descriptor.officialLinkKey !== null;
      if (descriptor.officialUrl !== null && descriptor.officialLinkKey !== null) {
        const link = within(row).getByRole('button', { name: descriptor.officialLinkKey });
        fireEvent.click(link);
        expect(actions.openExternal).toHaveBeenCalledWith(descriptor.officialUrl);
      } else {
        expect(hasOfficial).toBe(false);
        expect(within(row).queryByRole('button', { name: 'environmentOfficialSite' })).toBeNull();
        expect(
          within(row).queryByRole('button', { name: 'environmentWebview2DownloadPage' }),
        ).toBeNull();
      }
      cleanup();
    }
  });

  it('derives source dropdown options and versionless display from descriptors', () => {
    const operable = ENV_DEP_DESCRIPTORS.filter(
      (descriptor) =>
        !isEnvDepReadOnlyKey(descriptor.key) &&
        (descriptor.sourceModes.includes('host') || descriptor.sourceModes.includes('custom')),
    );
    for (const descriptor of operable) {
      const actions = makeActions();
      render(
        <TestProvider>
          <EnvDepRow
            dep={descriptor.uiKey as EnvDepKey}
            status={statusFor(descriptor, 'missing')}
            busy={false}
            isTauri={true}
            actions={actions}
          />
        </TestProvider>,
      );
      const row = screen.getByTestId(`env-dep-${descriptor.uiKey}`);
      fireEvent.click(within(row).getByLabelText('environmentSwitch'));
      const options = screen.getAllByRole('option').map((option) => option.textContent);
      expect(options, descriptor.key).toEqual(
        descriptor.sourceModes.map((mode) => sourceLabelFor(mockT, mode)),
      );
      cleanup();
    }
    for (const descriptor of ENV_DEP_DESCRIPTORS.filter(
      (candidate) => candidate.wireShape === 'dependency',
    )) {
      const actions = makeActions();
      render(
        <TestProvider>
          <EnvDepRow
            dep={descriptor.uiKey as EnvDepKey}
            status={statusFor(descriptor, 'ready')}
            busy={false}
            isTauri={true}
            actions={actions}
          />
        </TestProvider>,
      );
      const row = screen.getByTestId(`env-dep-${descriptor.uiKey}`);
      if (descriptor.versionless) {
        expect(row.textContent, descriptor.key).toContain('environmentStatusDetected');
        expect(row.textContent, descriptor.key).not.toContain('environmentStatusMissing');
      } else {
        expect(row.textContent, descriptor.key).toContain('1.2.3');
      }
      cleanup();
    }
  });
});
