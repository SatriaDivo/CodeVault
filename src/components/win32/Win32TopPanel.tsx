import React, { useState, useEffect } from 'react';
import { DashboardStats, ScanRoot } from '../../types';
import { tauriInvoke } from '../../lib/tauri';

interface Win32TopPanelProps {
  scanRoots: ScanRoot[];
  stats: DashboardStats | null;
  onScan: (path: string) => void;
  isScanning: boolean;
}

export const Win32TopPanel: React.FC<Win32TopPanelProps> = ({ scanRoots, stats, onScan, isScanning }) => {
  const [pathOptions, setPathOptions] = useState<string[]>([]);
  const [selectedPath, setSelectedPath] = useState('');

  useEffect(() => {
    async function loadDrives() {
      try {
        const drives = await tauriInvoke<string[]>('get_system_drives');
        
        // Combine system drives and scan roots (if any), removing duplicates (case-insensitive for Windows)
        const pathMap = new Map<string, string>();
        
        drives.forEach(d => pathMap.set(d.toLowerCase(), d));
        scanRoots.forEach(r => pathMap.set(r.path.toLowerCase(), r.path));
        
        const uniquePaths = Array.from(pathMap.values());
        // Sort shorter paths first (e.g. C:\ before C:\Users)
        uniquePaths.sort((a, b) => a.length - b.length);
        
        setPathOptions(uniquePaths);
        // We deliberately do NOT auto-select uniquePaths[0] here so the placeholder text shows up
      } catch (err) {
        console.error('Failed to load system drives:', err);
      }
    }
    loadDrives();
  }, [scanRoots]);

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
          <label className="whitespace-nowrap ml-1">Select Path:</label>
          <div className="flex-1 flex relative win32-border-inset bg-white h-[22px]">
            <input 
              type="text"
              className="w-full px-1 text-win32-text outline-none bg-transparent"
              value={selectedPath}
              onChange={(e) => setSelectedPath(e.target.value)}
              placeholder="Type or select a path to scan..."
            />
            <button 
              className="w-4 bg-[#DFDFDF] border-l border-win32-borderDarker flex items-center justify-center hover:bg-[#D0D0D0] active:bg-[#A0A0A0]"
              onClick={() => {
                const el = document.getElementById('drive-dropdown');
                if (el) el.style.display = el.style.display === 'block' ? 'none' : 'block';
              }}
            >
              <span className="text-[8px]">▼</span>
            </button>
            <div 
              id="drive-dropdown" 
              className="absolute top-[22px] left-0 w-full bg-white border border-win32-borderDarker shadow-md z-50 hidden"
            >
              {pathOptions.map((p, i) => (
                <div 
                  key={i} 
                  className="px-1 py-[2px] cursor-default hover:bg-win32-highlight hover:text-win32-highlightText"
                  onClick={() => {
                    setSelectedPath(p);
                    document.getElementById('drive-dropdown')!.style.display = 'none';
                  }}
                >
                  {p}
                </div>
              ))}
            </div>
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
        <div className="flex flex-col justify-center flex-1 border-l border-win32-borderDarker pl-3 ml-2 min-w-0">
          {stats && stats.total_storage_bytes > 0 ? (
            <table className="text-win32 w-full" style={{ borderSpacing: 0 }}>
              <tbody>
                <tr>
                  <td className="text-win32-borderDarker pr-2 whitespace-nowrap">Selection:</td>
                  <td className="font-bold text-right truncate max-w-[200px]" title={selectedPath}>{selectedPath || '—'}</td>
                </tr>
                <tr>
                  <td className="text-win32-borderDarker pr-2 whitespace-nowrap">Projects Found:</td>
                  <td className="font-bold text-right">{stats.total_projects}</td>
                </tr>
                <tr>
                  <td className="text-win32-borderDarker pr-2 whitespace-nowrap">Total Size:</td>
                  <td className="font-bold text-right">{formatSize(stats.total_storage_bytes)}</td>
                </tr>
                <tr>
                  <td className="text-win32-borderDarker pr-2 whitespace-nowrap">Potential Savings:</td>
                  <td className="font-bold text-right">{formatSize(stats.potential_savings_bytes)}</td>
                </tr>
              </tbody>
            </table>
          ) : (
            <div className="text-[#808080] text-center text-xs italic">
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
