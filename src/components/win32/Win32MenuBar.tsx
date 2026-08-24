import React, { useState, useRef, useEffect } from 'react';

interface MenuItem {
  label: string;
  shortcut?: string;
  separator?: boolean;
  disabled?: boolean;
  onClick?: () => void;
}

interface MenuGroup {
  label: string;
  underline: number; // index of underlined character
  items: MenuItem[];
}

const menus: MenuGroup[] = [
  {
    label: 'File',
    underline: 0,
    items: [
      { label: 'Scan Selected Drive', shortcut: 'F5', onClick: () => {} },
      { label: 'Stop Scan', shortcut: 'Esc', disabled: true },
      { separator: true, label: '' },
      { label: 'Export as CSV...', onClick: () => {} },
      { separator: true, label: '' },
      { label: 'Exit', shortcut: 'Alt+F4', onClick: () => {
        import('@tauri-apps/api/window').then(m => m.getCurrentWindow().close());
      }},
    ]
  },
  {
    label: 'Options',
    underline: 0,
    items: [
      { label: 'Show Hidden Files', onClick: () => {} },
      { label: 'Show System Files', onClick: () => {} },
      { separator: true, label: '' },
      { label: 'Preferences...', onClick: () => {} },
    ]
  },
  {
    label: 'Help',
    underline: 0,
    items: [
      { label: 'About CodeVault', onClick: () => {
        alert('CodeVault v0.1.0\nOpen Source\n\nA fast disk space analyzer for developers.');
      }},
    ]
  }
];

export const Win32MenuBar: React.FC = () => {
  const [openMenu, setOpenMenu] = useState<number | null>(null);
  const menuBarRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const handleClickOutside = (e: MouseEvent) => {
      if (menuBarRef.current && !menuBarRef.current.contains(e.target as Node)) {
        setOpenMenu(null);
      }
    };
    document.addEventListener('mousedown', handleClickOutside);
    return () => document.removeEventListener('mousedown', handleClickOutside);
  }, []);

  return (
    <div ref={menuBarRef} className="flex bg-[#F0F0F0] border-b border-[#A0A0A0] select-none relative z-50" style={{ height: '20px', minHeight: '20px' }}>
      {menus.map((menu, idx) => {
        const isOpen = openMenu === idx;
        const chars = menu.label.split('');
        return (
          <div key={menu.label} className="relative">
            <button
              className={`px-2 h-[20px] text-xs cursor-default outline-none ${isOpen ? 'bg-win32-highlight text-win32-highlightText' : 'hover:bg-[#E0E0E0]'}`}
              onClick={() => setOpenMenu(isOpen ? null : idx)}
              onMouseEnter={() => { if (openMenu !== null) setOpenMenu(idx); }}
            >
              {chars.map((ch, ci) =>
                ci === menu.underline
                  ? <u key={ci}>{ch}</u>
                  : <span key={ci}>{ch}</span>
              )}
            </button>
            {isOpen && (
              <div
                className="absolute left-0 top-[20px] min-w-[180px] bg-[#F0F0F0] border border-[#808080] shadow-md py-[2px] z-50"
                style={{
                  borderTop: '1px solid #fff',
                  borderLeft: '1px solid #fff',
                  borderRight: '1px solid #404040',
                  borderBottom: '1px solid #404040',
                }}
              >
                {menu.items.map((item, ii) => {
                  if (item.separator) {
                    return <div key={ii} className="mx-1 my-[2px] border-t border-[#808080]"></div>;
                  }
                  return (
                    <button
                      key={ii}
                      className={`w-full flex justify-between px-4 py-[2px] text-xs text-left cursor-default outline-none ${item.disabled ? 'text-[#808080]' : 'hover:bg-win32-highlight hover:text-win32-highlightText'}`}
                      disabled={item.disabled}
                      onClick={() => {
                        setOpenMenu(null);
                        item.onClick?.();
                      }}
                    >
                      <span>{item.label}</span>
                      {item.shortcut && <span className="ml-4 text-[#808080]">{item.shortcut}</span>}
                    </button>
                  );
                })}
              </div>
            )}
          </div>
        );
      })}
    </div>
  );
};
