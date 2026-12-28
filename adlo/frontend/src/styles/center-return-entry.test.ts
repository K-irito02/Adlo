// @vitest-environment node
import { describe, it, expect } from 'vitest';
import { readFileSync } from 'node:fs';
import { ruleBody } from './testing/cssRules';

const returnCss = readFileSync(
  new URL('../app/features/center/CenterReturnEntryButton.css', import.meta.url),
  'utf-8',
);
const terminalCss = readFileSync(
  new URL('../app/features/center/CenterTerminalView.css', import.meta.url),
  'utf-8',
);
const entryCss = readFileSync(new URL('./regions/center-entry.css', import.meta.url), 'utf-8');
const dshCss = readFileSync(new URL('./regions/dsh-settings.css', import.meta.url), 'utf-8');
const settingsCss = readFileSync(new URL('./components/settings.css', import.meta.url), 'utf-8');

const normalize = (value: string) => value.replace(/\s+/g, ' ').trim();

describe('center return-entry button and DSH restart styles', () => {
  it('anchors the icon+label capsule at the top-right of the content surface', () => {
    const body = normalize(ruleBody(returnCss, '.adl-center-return-entry') ?? '');
    expect(body).toContain('position: absolute');
    expect(body).toContain('top: var(--space-3-5)');
    expect(body).toContain('right: var(--space-3-5)');
    expect(body).toContain('z-index: 6');
    expect(body).toContain('height: 32px');
    expect(body).toContain('border-radius: var(--radius-full)');
    expect(body).toContain('border: 1px solid var(--border-default)');
    expect(body).toContain('background: transparent');
    expect(body).not.toContain('color-mix');
    expect(body).not.toContain('box-shadow');
  });

  it('keeps the terminal chooser as the positioned host for the return button', () => {
    const body = normalize(ruleBody(terminalCss, '.adl-center-terminal') ?? '');
    expect(body).toContain('position: relative');
  });

  it('lays out the DSH entry row with the restart icon button beside the open button', () => {
    const rowBody = normalize(ruleBody(entryCss, '.adl-launcher-entry-row') ?? '');
    expect(rowBody).toContain('display: flex');
    expect(rowBody).toContain('align-items: stretch');
    expect(rowBody).toContain('gap: var(--space-1)');

    const entryBody = normalize(
      ruleBody(entryCss, '.adl-launcher-entry-row .adl-launcher-entry') ?? '',
    );
    expect(entryBody).toContain('flex: 1 1 auto');
    expect(entryBody).toContain('min-width: 0');

    const restartBody = normalize(ruleBody(entryCss, '.adl-launcher-restart') ?? '');
    expect(restartBody).toContain('align-self: center');
    expect(restartBody).toContain('flex: 0 0 32px');
    expect(restartBody).toContain('width: 32px');
    expect(restartBody).toContain('height: 32px');
    expect(restartBody).toContain('background: transparent');

    const restartHoverBody = normalize(ruleBody(entryCss, '.adl-launcher-restart:hover') ?? '');
    expect(restartHoverBody).toContain('background: transparent');
    expect(restartHoverBody).toContain('color: var(--text-primary)');
  });

  it('renders the DSH runtime status as a compact status badge with spacing', () => {
    const body = normalize(
      ruleBody(
        dshCss,
        '.adl-dsh-settings .adl-settings-row__label-text .adl-dsh-settings__runtime-state',
      ) ?? '',
    );
    expect(body).toContain('flex: 0 0 auto');
    expect(body).toContain('margin-left: var(--space-1-5)');
    expect(body).not.toContain('color:');

    const neutralBadge = normalize(
      ruleBody(settingsCss, '.adl-settings-status--compact.adl-settings-status--neutral') ?? '',
    );
    expect(neutralBadge).toContain('background: var(--status-badge-neutral-bg)');
    expect(neutralBadge).toContain('--adl-row-label-color: var(--status-badge-neutral-fg)');

    const successBadge = normalize(
      ruleBody(settingsCss, '.adl-settings-status--compact.adl-settings-status--success') ?? '',
    );
    expect(successBadge).toContain('background: var(--status-badge-success-bg)');
  });
});
