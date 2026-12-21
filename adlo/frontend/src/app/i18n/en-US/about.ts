export const aboutEn = {
  // Group label
  settingsAbout: 'About',

  // Colophon
  aboutVersion: 'Version {version}',
  aboutAppNameZh: '阿洛',
  aboutTagline: 'Let ideas stop being just ideas — let them become real.',
  aboutLicenseLine: 'Released under the MIT License.',
  aboutRepository: 'GitHub',
  aboutGiteeRepository: 'Gitee',
  aboutIssues: 'Issue tracker',
  aboutIssuesChecking: 'Choosing…',
  aboutLicense: 'License',
  aboutCredits: 'Credits',
  aboutThirdPartyNotices: 'Third-party notices',
  aboutCopyright: '© 2026 K-irito02',

  // Runtime (the app itself, not the Node/Git toolchain)
  aboutRuntimeTauri: 'Tauri {version}',
  aboutRuntimeBrowser: 'Browser preview',
  aboutEngine: 'Engine',
  aboutSystem: 'System',
  aboutUnknown: 'Unknown',

  // Support entries
  aboutOpenLogsDir: 'Open logs folder',

  // License dialog
  aboutLicenseTitle: 'License',
  aboutLicenseSubtitle: 'Adlo is released under the MIT License.',

  // Credits dialog
  aboutCreditsTitle: 'Credits',
  aboutCreditsEyebrow: 'A LETTER / 2026',
  aboutCreditsSalutation: 'To the open-source community',
  aboutCreditsLetterBody:
    'Adlo · 阿洛 is built on the work of the open-source community. Without this foundation, this app would not exist.',
  aboutCreditsLetterThanks: 'Thank you to every author, maintainer and user.',
  aboutCreditsSignature: '— Adlo · 阿洛',
  aboutCreditsThirdPartyNames: 'Third-party names',
  aboutCreditsTrademarkNote:
    'Third-party names and marks mentioned here belong to their respective owners.',

  // Third-party notices dialog
  aboutThirdPartyNoticesTitle: 'Third-party notices',
  aboutThirdPartyNoticesSubtitle:
    'Licenses for bundled assets, ported code and all npm / Cargo dependencies',
  aboutNoticeLicenseText: 'License text',
  aboutNoticeNoCopyright: 'Upstream license file does not provide a copyright line',
  aboutNoticeBklit: 'Git visualization chart components; portions ported and adapted.',
  aboutNoticeReactSymbols: 'File-type icons.',
  aboutNoticeUntitledUi: 'File-type icon assets.',
  aboutNoticeDevicons:
    'Developer and technology icons; the DeepSeek mark in the launcher comes from here and was recolored.',
  aboutNoticeLucide:
    'Icon source for some animated icons; the icon paths in lucide-animated come from Lucide.',
  aboutNoticeFxTranslate:
    'On-device translation engine (a Rust implementation of the Firefox Translations inference engine). Vendored here with fixes for two Windows build defects.',
  aboutNoticeFirefoxModels:
    'On-device translation model (English → Simplified Chinese). The model files ship with this project unmodified; once downloaded, translation works offline and never uploads page content.',
  aboutNoticeRustPty:
    'Async PTY (pseudo-terminal) library. Vendored here with an added loader for an out-of-box conpty.dll (raw VT passthrough for terminals on Windows).',
  aboutNoticeLibghosttyVt:
    'Terminal emulation engine. The bundled ghostty-vt.dll is loaded by the Rust backend for VT parsing, terminal state, input encoding and Kitty graphics.',
  aboutNoticeConpty:
    'Windows console host (ConPTY / OpenConsole). The bundled conpty.dll and OpenConsole.exe stop conhost from re-rendering terminal children VT output.',
  aboutNoticesTotals:
    '{total} packages, {unknown} without a declared license, {missing} without license text',
  aboutNoticesSearchPlaceholder: 'Search name, version, license or description',
  aboutNoticesNoResults: 'No matching entries.',
  aboutNoticesLoading: 'Loading dependency inventory…',
  aboutNoticesLoadFailed: 'Failed to load the dependency inventory. Close and try again.',
  aboutNoticesShowingFirst: 'Showing the first {shown} of {total}; narrow the list with search.',
  aboutNoticesUnknownLicense: 'No declared license',
  aboutNoticesMissingText: 'Upstream does not bundle the license text.',
  aboutNoticesCanonicalText:
    'Upstream does not bundle the license text; the standard license text is shown below.',
  aboutNoticesCanonicalTextMixed:
    "Upstream does not bundle this license's text; the standard license text is shown below.",
  aboutThirdPartyNoticesScope:
    'Inventory from Cargo.lock and pnpm-lock.yaml (including transitive dependencies); licenses follow upstream declarations, bundled texts are reproduced verbatim, and when upstream bundles none the standard license text is shown and labeled. Fonts and external tools that are not bundled are outside this inventory.',
};
