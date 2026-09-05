import React, { useState, useEffect, useRef } from 'react';
import { DashboardStats, ScanRoot } from '../../types';
import { tauriInvoke } from '../../lib/tauri';

interface Win32TopPanelProps {
  scanRoots: ScanRoot[];
  stats: DashboardStats | null;
  onScan: (path: string) => void;
  isScanning: boolean;
}

interface DriveItem {
  path: string;
  label: string;
  isPartition: boolean;
}

export const Win32TopPanel: React.FC<Win32TopPanelProps> = ({ scanRoots, stats, onScan, isScanning }) => {
  const [driveList, setDriveList] = useState<DriveItem[]>([]);
  const [selectedPath, setSelectedPath] = useState('');
  const [dropdownOpen, setDropdownOpen] = useState(false);
  const dropdownRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    async function loadDrives() {
      try {
        const drives = await tauriInvoke<string[]>('get_system_drives');
        
        const items: DriveItem[] = [];
        const seen = new Set<string>();

        // 1. Add detected system drive partitions first
        drives.forEach(d => {
          const key = d.toLowerCase();
          if (!seen.has(key)) {
            seen.add(key);
            const letter = d.replace(/[:\\/]/g, '').toUpperCase();
            items.push({
              path: d,
              label: `Local Disk (${letter}:)`,
              isPartition: true,
            });
          }
        });

        // 2. Add any additional scan roots
        scanRoots.forEach(r => {
          const key = r.path.toLowerCase();
          if (!seen.has(key)) {
            seen.add(key);
            items.push({
              path: r.path,
              label: r.label || r.path,
              isPartition: false,
            });
          }
        });

        setDriveList(items);

        // Auto-select initial path if empty:
        // Prefer D:\ (workspace partition) or first available partition
        if (!selectedPath && items.length > 0) {
          const dDrive = items.find(i => i.path.toUpperCase().startsWith('D:'));
          if (dDrive) {
            setSelectedPath(dDrive.path);
          } else {
            setSelectedPath(items[0].path);
          }
        }
      } catch (err) {
        console.error('Failed to load system drives:', err);
      }
    }
    loadDrives();
  }, [scanRoots]);

  // Close dropdown on click outside
  useEffect(() => {
    function handleClickOutside(event: MouseEvent) {
      if (dropdownRef.current && !dropdownRef.current.contains(event.target as Node)) {
        setDropdownOpen(false);
      }
    }
    document.addEventListener('mousedown', handleClickOutside);
    return () => document.removeEventListener('mousedown', handleClickOutside);
  }, []);

  const formatSize = (bytes: number) => {
    if (bytes === 0) return '0 B';
    const k = 1024;
    const sizes = ['B', 'KB', 'MB', 'GB', 'TB'];
    const i = Math.min(Math.floor(Math.log(Math.abs(bytes)) / Math.log(k)), sizes.length - 1);
    return parseFloat((bytes / Math.pow(k, i)).toFixed(1)) + ' ' + sizes[i];
  };

  return (
    <div className="flex flex-col bg-win32-bg p-[4px] border-b border-win32-borderDarker text-win32">
      <div className="flex flex-row justify-between items-center py-1">
        {/* Left: Scan Controls */}
        <div className="flex items-center gap-2 w-[45%]">
          <label className="whitespace-nowrap ml-1 font-normal">Select Path:</label>
          <div ref={dropdownRef} className="flex-1 flex relative win32-border-inset bg-white h-[22px]">
            <input 
              type="text"
              className="w-full px-1 text-win32-text outline-none bg-transparent"
              value={selectedPath}
              onChange={(e) => setSelectedPath(e.target.value)}
              placeholder="Select partition or type folder path..."
            />
            <button 
              type="button"
              className="w-4 bg-[#DFDFDF] border-l border-win32-borderDarker flex items-center justify-center hover:bg-[#D0D0D0] active:bg-[#A0A0A0]"
              onClick={() => setDropdownOpen(!dropdownOpen)}
              title="Choose Partition"
            >
              <span className="text-[8px]">▼</span>
            </button>
            {dropdownOpen && (
              <div 
                className="absolute top-[22px] left-0 w-full bg-white border border-win32-borderDarker shadow-md z-50 max-h-60 overflow-y-auto"
              >
                <div className="px-2 py-[2px] bg-[#EFEFEF] border-b border-[#D0D0D0] text-[10px] font-bold text-[#555]">
                  System Partitions
                </div>
                {driveList.map((item, i) => (
                  <div 
                    key={i} 
                    className="px-2 py-[3px] cursor-default hover:bg-win32-highlight hover:text-win32-highlightText flex items-center justify-between text-[11px]"
                    onClick={() => {
                      setSelectedPath(item.path);
                      setDropdownOpen(false);
                    }}
                  >
                    <span className="flex items-center gap-1">
                      <span>{item.isPartition ? '💽' : '📁'}</span>
                      <span className="font-semibold">{item.label}</span>
                    </span>
                    <span className="text-[10px] opacity-75 font-mono">{item.path}</span>
                  </div>
                ))}
              </div>
            )}
          </div>
          <button 
            className="win32-button ml-1 w-16 flex-shrink-0"
            onClick={() => onScan(selectedPath)}
            disabled={isScanning || !selectedPath.trim()}
          >
            {isScanning ? 'Wait' : 'Scan'}
          </button>
        </div>

        {/* Center: Scan Results */}
        <div className="flex justify-center flex-1 border-l border-win32-borderDarker pl-3 ml-2 min-w-0">
          {stats && stats.total_storage_bytes > 0 ? (
            <table className="text-win32 w-full" style={{ borderSpacing: 0 }}>
              <tbody>
                <tr>
                  <td className="text-win32-borderDarker pr-1 whitespace-nowrap text-right">Selection:</td>
                  <td className="font-bold text-left truncate max-w-[120px]" title={selectedPath}>{selectedPath || '—'}</td>
                  <td className="text-win32-borderDarker pr-1 pl-4 whitespace-nowrap text-right">Projects:</td>
                  <td className="font-bold text-left">{stats.total_projects}</td>
                </tr>
                <tr>
                  <td className="text-win32-borderDarker pr-1 whitespace-nowrap text-right">Total Size:</td>
                  <td className="font-bold text-left">{formatSize(stats.total_storage_bytes)}</td>
                  <td className="text-win32-borderDarker pr-1 pl-4 whitespace-nowrap text-right">Potential Savings:</td>
                  <td className="font-bold text-left">{formatSize(stats.potential_savings_bytes)}</td>
                </tr>
              </tbody>
            </table>
          ) : (
            <div className="text-[#808080] flex items-center justify-center w-full text-xs italic">
              {isScanning ? 'Scanning...' : 'No scan results yet.'}
            </div>
          )}
        </div>

        {/* Cache Results */}
        {stats && stats.global_caches && stats.global_caches.length > 0 && (
          <div className="flex flex-col justify-center border-l border-win32-borderDarker pl-3 ml-2 min-w-0">
             <table className="text-win32 w-full" style={{ borderSpacing: 0 }}>
              <tbody>
                {stats.global_caches.map((c, idx) => (
                  <tr key={idx} title={c.path}>
                    <td className="text-win32-borderDarker pr-2 whitespace-nowrap">{c.name}:</td>
                    <td className="font-bold text-right">{formatSize(c.size_bytes)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}

        {/* Right: Branding */}
        <div className="flex items-center pl-2 pr-1 border-l border-win32-borderDarker ml-2 flex-shrink-0">
          <div className="flex items-center gap-[6px] border border-[#E0CC88] bg-[#FFF8DD] px-2 py-1">
            <div className="w-7 h-7 flex items-center justify-center win32-border-inset bg-white flex-shrink-0">
              <img src="/logo.png" alt="CodeVault Logo" className="w-5 h-5 object-contain pointer-events-none" />
            </div>
            <div className="flex flex-col text-[10px] leading-tight whitespace-nowrap">
              <span className="font-bold text-black text-[11px]">CodeVault v0.1.0</span>
              <span className="text-[#666]">Open Source</span>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
