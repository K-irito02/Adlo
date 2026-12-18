import { beforeEach, describe, expect, it, vi } from 'vitest';

function entry(faviconDataUri = 'data:image/png;base64,AA') {
  return {
    title: 'T',
    faviconUrl: '',
    faviconDataUri,
    fetchedAt: 1,
    titleSource: '',
    lastOkAt: 0,
    nextRetryAt: 0,
    failCount: 0,
  };
}

describe('siteMetaCache bounded memory', () => {
  beforeEach(() => {
    vi.resetModules();
    vi.stubGlobal('localStorage', { getItem: () => null, setItem: () => {}, removeItem: () => {} });
  });

  it('条目数有上限，超出后淘汰最旧条目', async () => {
    const mod = await import('./siteMetaCache');
    mod.setSiteMetaBackendForTest(mod.createMockSiteMetaBackend());
    await mod.initSiteMetaCache();
    const limit = mod.SITE_META_MAX_ENTRIES;
    for (let i = 0; i < limit + 5; i += 1) {
      mod.__mirrorUpsertForTest(`https://site-${i}.test/`, entry());
    }
    expect(mod.getSiteMetaCacheStats().size).toBeLessThanOrEqual(limit);
    expect(mod.getCachedSiteMeta('https://site-0.test/')).toBeUndefined();
    expect(mod.getCachedSiteMeta(`https://site-${limit + 4}.test/`)).toBeDefined();
  });

  it('favicon data-URI 总字符数有上限，超出后淘汰最旧条目', async () => {
    const mod = await import('./siteMetaCache');
    mod.setSiteMetaBackendForTest(mod.createMockSiteMetaBackend());
    await mod.initSiteMetaCache();
    const big = `data:image/png;base64,${'A'.repeat(60_000)}`;
    for (let i = 0; i < 300; i += 1) {
      mod.__mirrorUpsertForTest(`https://big-${i}.test/`, entry(big));
    }
    const stats = mod.getSiteMetaCacheStats();
    expect(stats.faviconChars).toBeLessThanOrEqual(mod.SITE_META_MAX_FAVICON_CHARS);
    expect(mod.getCachedFavicon('https://big-0.test/')).toBe('');
    expect(mod.getCachedFavicon('https://big-299.test/')).toBe(big);
  });

  it('同 origin 查询仍保持原来的 canonical 选择规则', async () => {
    const mod = await import('./siteMetaCache');
    mod.setSiteMetaBackendForTest(mod.createMockSiteMetaBackend());
    await mod.initSiteMetaCache();
    mod.__mirrorUpsertForTest('https://a.test/page', {
      ...entry('data:image/png;base64,PAGE'),
      lastOkAt: 10,
    });
    mod.__mirrorUpsertForTest('https://a.test/', {
      ...entry('data:image/png;base64,ROOT'),
      lastOkAt: 5,
    });
    mod.__mirrorUpsertForTest('https://b.test/page', entry('data:image/png;base64,OTHER'));
    const found = mod.findCanonicalOriginEntry('https://a.test/x');
    expect(found?.cacheKey).toBe('https://a.test/');
    expect(found?.entry.faviconDataUri).toBe('data:image/png;base64,ROOT');
    expect(mod.isSiteMetaResolvedForTree('https://a.test/any')).toBe(true);
    expect(mod.isSiteMetaResolvedForTree('https://c.test/any')).toBe(false);
  });
});
