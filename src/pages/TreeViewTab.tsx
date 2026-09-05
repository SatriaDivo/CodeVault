import React, { useState, useMemo, useEffect } from 'react';
import { ProjectSummary, DashboardStats, ScanProgressPayload } from '../types';
import { openPath } from '@tauri-apps/plugin-opener';

interface TreeViewTabProps {
  projects: ProjectSummary[];
  stats: DashboardStats | null;
  isScanning?: boolean;
  scanProgress?: ScanProgressPayload | null;
}

export const TreeViewTab: React.FC<TreeViewTabProps> = ({ projects, stats, isScanning, scanProgress }) => {
  const [sortConfig, setSortConfig] = useState<{key: keyof ProjectSummary, direction: 'asc' | 'desc'} | null>(null);
  const [elapsedSeconds, setElapsedSeconds] = useState(0);

  useEffect(() => {
    let interval: ReturnType<typeof setInterval>;
    if (isScanning) {
      setElapsedSeconds(0);
      interval = setInterval(() => {
        setElapsedSeconds(prev => prev + 1);
      }, 1000);
    } else {
      setElapsedSeconds(0);
    }
    return () => clearInterval(interval);
  }, [isScanning]);

  const formatTime = (totalSeconds: number) => {
    const m = Math.floor(totalSeconds / 60).toString().padStart(2, '0');
    const s = (totalSeconds % 60).toString().padStart(2, '0');
    return `${m}:${s}`;
  };

  const speed = elapsedSeconds > 0 && scanProgress ? Math.floor((scanProgress.files_scanned || 0) / elapsedSeconds) : 0;

  const sortedProjects = useMemo(() => {
    let sortableItems = [...projects];
    if (sortConfig !== null) {
      sortableItems.sort((a, b) => {
        let aVal = a[sortConfig.key];
        let bVal = b[sortConfig.key];
        if (aVal === null || aVal === undefined) return sortConfig.direction === 'asc' ? 1 : -1;
        if (bVal === null || bVal === undefined) return sortConfig.direction === 'asc' ? -1 : 1;
        if (aVal < bVal) return sortConfig.direction === 'asc' ? -1 : 1;
        if (aVal > bVal) return sortConfig.direction === 'asc' ? 1 : -1;
        return 0;
      });
    }
    return sortableItems;
  }, [projects, sortConfig]);

  const requestSort = (key: keyof ProjectSummary) => {
    let direction: 'asc' | 'desc' = 'asc';
    if (sortConfig && sortConfig.key === key && sortConfig.direction === 'asc') {
      direction = 'desc';
    }
    setSortConfig({ key, direction });
  };

  const formatSize = (bytes: number) => {
    return (bytes / (1024 * 1024)).toFixed(1) + ' MB';
  };

  const totalUsed = stats?.total_storage_bytes || 1;

  const isEmpty = projects.length === 0 && !isScanning;
  const isScanningEmpty = projects.length === 0 && isScanning;

  return (
    <div className="flex flex-col flex-1 min-h-0 w-full h-full bg-[#F0F0F0] text-win32-text">
      {/* Top Section: Split Panes */}
      <div className="flex flex-row flex-1 min-h-0 border-b border-win32-borderDarker">
        {/* Left Pane: Folder Tree */}
        <div className="flex-[65%] border-r border-win32-borderDark flex flex-col min-w-0 bg-white">
          {/* Scan Progress Banner */}
          {isScanning && (
            <div className="bg-[#FFFFDD] border-b-2 border-[#E0CC44] px-3 py-[6px] flex flex-col gap-[3px] flex-shrink-0">
              <div className="flex items-center gap-2">
                <div className="w-3 h-3 border-2 border-[#0055AA] border-t-transparent rounded-full animate-spin flex-shrink-0" />
                <span className="font-bold text-[#333] text-[11px]">Scanning in progress...</span>
                <span className="text-[10px] text-[#666] ml-auto">
                  ⏱ Time: {formatTime(elapsedSeconds)} | ⚡ Speed: {speed.toLocaleString()} files/sec
                </span>
              </div>
              <div className="flex items-center gap-2">
                <div className="flex-1 h-[14px] bg-[#E8E8E8] win32-border-inset overflow-hidden">
                  <div
                    className="h-full bg-[#3164A5]"
                    style={{
                      width: '100%',
                      backgroundImage: 'repeating-linear-gradient(-45deg, transparent, transparent 4px, rgba(255,255,255,0.3) 4px, rgba(255,255,255,0.3) 8px)',
                      animation: 'marquee 1s linear infinite',
                    }}
                  />
                </div>
                <span className="text-[10px] font-bold text-[#0055AA] whitespace-nowrap flex-shrink-0">
                  {scanProgress?.projects_found || 0} projects found
                </span>
              </div>
              <div className="text-[10px] text-[#555] truncate" title={scanProgress?.current_path}>
                📂 {scanProgress?.current_path || 'Initializing...'}
              </div>
            </div>
          )}

          <div className="flex-1 overflow-y-auto">
            <table className="w-full text-left border-collapse" style={{ tableLayout: 'fixed' }}>
              <thead className="sticky top-0 z-10">
                <tr>
                  <th className="win32-header w-[45%] font-normal cursor-pointer hover:bg-[#d0d0d0]" onClick={() => requestSort('name')}>Folder {sortConfig?.key === 'name' ? (sortConfig.direction === 'asc' ? '▲' : '▼') : ''}</th>
                  <th className="win32-header w-[15%] text-right font-normal cursor-pointer hover:bg-[#d0d0d0]" onClick={() => requestSort('total_size_bytes')}>% {sortConfig?.key === 'total_size_bytes' ? (sortConfig.direction === 'asc' ? '▲' : '▼') : ''}</th>
                  <th className="win32-header w-[15%] text-right font-normal cursor-pointer hover:bg-[#d0d0d0]" onClick={() => requestSort('total_size_bytes')}>Size {sortConfig?.key === 'total_size_bytes' ? (sortConfig.direction === 'asc' ? '▲' : '▼') : ''}</th>
                  <th className="win32-header w-[15%] text-right font-normal cursor-pointer hover:bg-[#d0d0d0]" onClick={() => requestSort('last_modified_at')}>Modified {sortConfig?.key === 'last_modified_at' ? (sortConfig.direction === 'asc' ? '▲' : '▼') : ''}</th>
                  <th className="win32-header w-[10%] text-right font-normal cursor-pointer hover:bg-[#d0d0d0]" onClick={() => requestSort('star_rating')}>Score {sortConfig?.key === 'star_rating' ? (sortConfig.direction === 'asc' ? '▲' : '▼') : ''}</th>
                </tr>
              </thead>
              <tbody>
                {isEmpty && (
                  <tr>
                    <td colSpan={5} className="p-8 text-center text-[#808080]">
                      <div className="flex flex-col items-center gap-2">
                        <span className="text-2xl">📂</span>
                        <span className="text-xs">No scan data. Select a drive or path above, then click <b>Scan</b>.</span>
                      </div>
                    </td>
                  </tr>
                )}
                {sortedProjects.map((p, i) => {
                  const pct = totalUsed > 0 ? ((p.total_size_bytes / totalUsed) * 100).toFixed(1) : '0.0';
                  return (
                  <tr key={p.id} onDoubleClick={() => openPath(p.path).catch(console.error)} title="Double-click to open in Explorer" className={`${i % 2 === 0 ? 'bg-white' : 'bg-[#FAFAFA]'} hover:bg-win32-highlight hover:text-win32-highlightText cursor-default group`}>
                    <td className="p-[1px] pl-1 truncate border-r border-[#E0E0E0] group-hover:border-transparent flex items-center gap-1" title={p.path}>
                      <span className="w-2 h-2 border border-[#808080] bg-white flex items-center justify-center text-[6px] font-bold text-black mr-1">+</span>
                      <span className="text-[#DBCB78] text-xs">📁</span>
                      {p.name}
                    </td>
                    <td className="p-[1px] text-right pr-2 border-r border-[#E0E0E0] group-hover:border-transparent">
                      <div className="flex items-center justify-end gap-1">
                        <span>{pct}%</span>
                        <div className="w-8 h-[6px] bg-[#E0E0E0] win32-border-inset">
                          <div className="h-full bg-blue-500" style={{ width: `${Math.min(parseFloat(pct), 100)}%` }} />
                        </div>
                      </div>
                    </td>
                    <td className="p-[1px] truncate text-right pr-2 border-r border-[#E0E0E0] group-hover:border-transparent">
                      {formatSize(p.total_size_bytes)}
                    </td>
                    <td className="p-[1px] truncate text-right pr-1 border-r border-[#E0E0E0] group-hover:border-transparent">
                      {p.last_modified_at ? new Date(p.last_modified_at * 1000).toLocaleDateString() : 'N/A'}
                    </td>
                    <td className="p-[1px] truncate text-right pr-2">
                      {p.star_rating} ★
                    </td>
                  </tr>
                )})}
              </tbody>
            </table>
          </div>
        </div>

        {/* Right Pane: Extension Breakdown */}
        <div className="flex-[35%] flex flex-col bg-white">
          <div className="flex-1 overflow-y-auto">
            <table className="w-full text-left border-collapse" style={{ tableLayout: 'fixed' }}>
              <thead className="sticky top-0 z-10">
                <tr>
                  <th className="win32-header w-[30%] font-normal">Extension</th>
                  <th className="win32-header w-[25%] text-right font-normal">Percent</th>
                  <th className="win32-header w-[25%] text-right font-normal">Size</th>
                  <th className="win32-header w-[20%] text-right font-normal">Items</th>
                </tr>
              </thead>
              <tbody>
                {(!stats || stats.language_distribution.length === 0) && (
                  <tr>
                    <td colSpan={4} className="p-4 text-center text-[#808080] text-xs italic">No data</td>
                  </tr>
                )}
                {stats?.language_distribution.map((lang, i) => (
                  <tr key={lang.language} className={`${i % 2 === 0 ? 'bg-white' : 'bg-[#FAFAFA]'} hover:bg-win32-highlight hover:text-win32-highlightText cursor-default group`}>
                    <td className="p-[1px] pl-1 border-r border-[#E0E0E0] group-hover:border-transparent">
                      {lang.language.toUpperCase()}
                    </td>
                    <td className="p-[1px] text-right pr-2 border-r border-[#E0E0E0] group-hover:border-transparent">
                      {((lang.total_bytes / totalUsed) * 100).toFixed(1)}%
                    </td>
                    <td className="p-[1px] text-right pr-2 border-r border-[#E0E0E0] group-hover:border-transparent">
                      {formatSize(lang.total_bytes)}
                    </td>
                    <td className="p-[1px] text-right pr-1">
                      {lang.count}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      </div>

      {/* Bottom Section: Treemap Placeholder (matches WizTree visually) */}
      <div className="h-[30%] bg-[#A0A0A0] win32-border-inset flex flex-col">
         <div className="flex-1 flex items-center justify-center">
           <span className="text-[#F0F0F0] font-bold text-lg drop-shadow-md tracking-wider opacity-50">TREEMAP VISUALIZATION</span>
         </div>
      </div>
    </div>
  );
};