import test from "node:test";
import assert from "node:assert/strict";
import { parseNsisArgs, renderNsisScript } from "./package-rune-nsis.mjs";

test("parseNsisArgs reads package/out/build", () => {
  assert.deepEqual(parseNsisArgs(["--package", "pkg", "--out", "a.nsi", "--build"]), {
    packageDir: "pkg",
    outFile: "a.nsi",
    build: true,
  });
});

test("renderNsisScript includes binaries, resources, shortcut and uninstall keys", () => {
  const script = renderNsisScript({
    version: "0.3.0",
    packageDir: "C:/pkg",
    outFile: "Adlo-0.3.0-setup.exe",
  });
  assert.match(script, /Name "Adlo 0\.3\.0"/);
  assert.match(script, /OutFile "Adlo-0\.3\.0-setup\.exe"/);
  assert.match(script, /File "C:[\\/]pkg[\\/]adlo-rune\.exe"/);
  assert.match(script, /File "C:[\\/]pkg[\\/]adl-server\.exe"/);
  assert.match(script, /File "C:[\\/]pkg[\\/]adlo-media-session\.exe"/);
  assert.match(script, /File "C:[\\/]pkg[\\/]adlo-pdf-render\.exe"/);
  assert.match(script, /File "C:[\\/]pkg[\\/]ghostty-vt\.dll"/);
  assert.match(script, /File \/r "C:[\\/]pkg[\\/]resources[\\/]\*\.\*"/);
  assert.match(
    script,
    /CreateShortcut "\$DESKTOP\\Adlo\.lnk" "\$INSTDIR\\adlo-rune\.exe"/,
  );
  assert.match(
    script,
    /CreateShortcut "\$SMPROGRAMS\\Adlo\.lnk" "\$INSTDIR\\adlo-rune\.exe"/,
  );
  assert.match(script, /WriteUninstaller/);
  assert.match(script, /Section "Uninstall"/);
  assert.match(script, /DisplayVersion" "0\.3\.0"/);
  assert.match(script, /DeleteRegKey HKCU "Software\\Classes\\com\.adlo\.app"/);
  assert.match(script, /WriteRegStr HKCU "Software\\Classes\\com\.adlo\.app" "URL Protocol"/);
  assert.match(script, /taskkill\.exe" \/F \/IM adl-server\.exe \/T/);
  assert.match(script, /!insertmacro AdlWaitFileUnlocked "\$INSTDIR\\adlo-rune\.exe"/);
  assert.match(script, /!insertmacro AdlWaitFileUnlocked "\$INSTDIR\\adl-server\.exe"/);
  assert.match(script, /AdlRecordUpdateFailure preinstall/);
  assert.match(script, /AdlRecordUpdateFailure preuninstall/);
  assert.match(script, /update-install-failure\.log/);
});
