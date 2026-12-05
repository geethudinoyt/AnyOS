import { WinControls } from "./WinControls";

export function TitleBar() {
  return (
    <div className="titlebar" data-tauri-drag-region>
      <div className="brand" data-tauri-drag-region>
        <div className="brand-mark">A</div>
        <span>AnyOS</span>
      </div>
      <div className="center" data-tauri-drag-region>
        Run any Linux, beautifully
      </div>
      <WinControls />
    </div>
  );
}
