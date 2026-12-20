import { BrowserToolbarArea } from './BrowserToolbarArea';
import { BrowserContentArea } from './BrowserContentArea';
import type { BrowserPanelDialogsProps } from './BrowserPanelDialogs';

type DialogProps = Omit<BrowserPanelDialogsProps, 't'>;

type BrowserShellProps = DialogProps;

export function BrowserShell(props: BrowserShellProps) {
  return (
    <div className="adl-tool-panel adl-tool-panel--browser">
      <BrowserToolbarArea />
      <BrowserContentArea {...props} />
    </div>
  );
}
