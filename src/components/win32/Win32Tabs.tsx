import React from 'react';

export type TabId = 'tree' | 'files' | 'cleanup' | 'analytics' | 'archive' | 'settings';

interface Win32TabsProps {
  activeTab: TabId;
  onChange: (tab: TabId) => void;
}

export const Win32Tabs: React.FC<Win32TabsProps> = ({ activeTab, onChange }) => {
  const tabs: { id: TabId; label: string }[] = [
    { id: 'tree', label: 'Tree View' },
    { id: 'files', label: 'File View' },
    { id: 'cleanup', label: 'Cleanup' },
    { id: 'analytics', label: 'Analytics' },
    { id: 'archive', label: 'Archives' },
    { id: 'settings', label: 'Settings' },
  ];

  return (
    <div className="flex flex-row items-end px-1 pt-1 bg-win32-bg relative z-10 select-none">
      {tabs.map((tab) => {
        const isActive = activeTab === tab.id;
        return (
          <button
            key={tab.id}
            onClick={() => onChange(tab.id)}
            className={`
              px-2 py-[2px] mx-[1px] text-xs font-normal relative
              border-t border-l border-r border-t-white border-l-white border-r-[#808080]
              ${isActive ? 'bg-[#F0F0F0] pb-[4px] -mb-[1px] z-20 mt-0 h-[22px]' : 'bg-[#E0E0E0] pb-[2px] z-0 mt-[2px] h-[20px] shadow-[-1px_0_0_#A0A0A0_inset]'}
              text-black hover:text-black focus:outline-none
            `}
          >
            {tab.label}
          </button>
        );
      })}
    </div>
  );
};
