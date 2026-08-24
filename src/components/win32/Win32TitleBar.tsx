import React from 'react';
import { isTauri } from '../../lib/tauri';

export const Win32TitleBar: React.FC = () => {
  if (!isTauri()) return null;

  const handleMinimize = async (e: React.MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
    try {
      const { getCurrentWindow } = await import('@tauri-apps/api/window');
      await getCurrentWindow().minimize();
    } catch (err) {
      console.error('[TitleBar] Minimize error:', err);
    }
  };

  const handleMaximize = async (e: React.MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
    try {
      const { getCurrentWindow } = await import('@tauri-apps/api/window');
      await getCurrentWindow().toggleMaximize();
    } catch (err) {
      console.error('[TitleBar] Maximize error:', err);
    }
  };

  const handleClose = async (e: React.MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
    try {
      const { getCurrentWindow } = await import('@tauri-apps/api/window');
      await getCurrentWindow().close();
    } catch (err) {
      console.error('[TitleBar] Close error:', err);
    }
  };

  return (
    <div 
      className="flex items-center px-1 select-none"
      style={{
        background: 'linear-gradient(to right, #000080, #1084d0)',
        color: 'white',
        height: '22px',
        minHeight: '22px',
      }}
    >
      <div 
        data-tauri-drag-region 
        className="flex items-center gap-[4px] font-bold text-xs tracking-wide h-full"
      >
        <img src="/logo.png" alt="Logo" className="w-4 h-4 object-contain pointer-events-none" />
        <span className="pointer-events-none">CodeVault</span>
      </div>

      <div data-tauri-drag-region className="flex-1 h-full"></div>

      <div className="flex items-center gap-[2px]">
        <button
          type="button"
          onMouseDown={(e) => { e.preventDefault(); e.stopPropagation(); }}
          onClick={handleMinimize}
          className="w-[21px] h-[17px] flex items-center justify-center cursor-default"
          style={{
            borderTop: '1px solid #fff',
            borderLeft: '1px solid #fff',
            borderRight: '1px solid #404040',
            borderBottom: '1px solid #404040',
            background: '#C0C0C0',
            WebkitAppRegion: 'no-drag',
          } as React.CSSProperties}
          title="Minimize"
        >
          <span className="block w-[7px] h-[2px] bg-black mt-[6px]"></span>
        </button>
        <button
          type="button"
          onMouseDown={(e) => { e.preventDefault(); e.stopPropagation(); }}
          onClick={handleMaximize}
          className="w-[21px] h-[17px] flex items-center justify-center cursor-default"
          style={{
            borderTop: '1px solid #fff',
            borderLeft: '1px solid #fff',
            borderRight: '1px solid #404040',
            borderBottom: '1px solid #404040',
            background: '#C0C0C0',
            WebkitAppRegion: 'no-drag',
          } as React.CSSProperties}
          title="Maximize"
        >
          <div className="w-[9px] h-[8px] border-[1px] border-black border-t-[2px]"></div>
        </button>
        <button
          type="button"
          onMouseDown={(e) => { e.preventDefault(); e.stopPropagation(); }}
          onClick={handleClose}
          className="w-[21px] h-[17px] flex items-center justify-center text-black text-[11px] font-bold leading-none cursor-default"
          style={{
            borderTop: '1px solid #fff',
            borderLeft: '1px solid #fff',
            borderRight: '1px solid #404040',
            borderBottom: '1px solid #404040',
            background: '#C0C0C0',
            WebkitAppRegion: 'no-drag',
          } as React.CSSProperties}
          title="Close"
        >
          ✕
        </button>
      </div>
    </div>
  );
};
