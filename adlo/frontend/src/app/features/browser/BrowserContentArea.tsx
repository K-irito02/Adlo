import { BrowserNavigator } from './BrowserNavigator';
import { BrowserIframeStack } from './BrowserIframeStack';
import { BrowserPanelDialogs } from './BrowserPanelDialogs';
import type { BrowserPanelDialogsProps } from './BrowserPanelDialogs';
import { useBrowserPanelState } from './BrowserPanelStateContext';

type DialogProps = Omit<BrowserPanelDialogsProps, 't'>;

type BrowserContentAreaProps = DialogProps;

export function BrowserContentArea(props: BrowserContentAreaProps) {
  const stateValue = useBrowserPanelState();
  const { t } = stateValue;

  return (
    <>
      <div
        className={`adl-tool-surface adl-tool-surface--files${stateValue.navigatorCollapsed ? ' is-navigator-collapsed' : ''}`}
        style={
          {
            '--adl-files-nav-width': `${stateValue.browserNavigatorWidth}px`,
          } as React.CSSProperties
        }
      >
        <BrowserNavigator />
        <div className="adl-tool-primary adl-tool-primary--browser" ref={stateValue.primaryRef}>
          <BrowserIframeStack />
        </div>
      </div>
      <BrowserPanelDialogs
        t={t}
        createTabDialog={props.createTabDialog}
        editTabDialog={props.editTabDialog}
        isCreatingTab={props.isCreatingTab}
        handleCreateTabConfirm={props.handleCreateTabConfirm}
        handleCreateTabCancel={props.handleCreateTabCancel}
        handleEditTabConfirm={props.handleEditTabConfirm}
        handleEditTabCancel={props.handleEditTabCancel}
        bookmarkDialogOpen={props.bookmarkDialogOpen}
        bookmarkTreeData={props.bookmarkTreeData}
        handleBookmarkAddToFolder={props.handleBookmarkAddToFolder}
        handleBookmarkCreateDir={props.handleBookmarkCreateDir}
        handleCloseBookmarkDialog={props.handleCloseBookmarkDialog}
        setBookmarkName={props.setBookmarkName}
        bookmarkName={props.bookmarkName}
        renameFolderState={props.renameFolderState}
        setRenameFolderState={props.setRenameFolderState}
        createDirDialog={props.createDirDialog}
        setCreateDirDialog={props.setCreateDirDialog}
        toastMessages={props.toastMessages}
        removeToast={props.removeToast}
      />
    </>
  );
}
