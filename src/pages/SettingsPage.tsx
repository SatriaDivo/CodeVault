import React, { useState } from 'react';
import { ScanRoot } from '../types';
import { formatRelativeDate } from '../lib/tauri';

interface SettingsPageProps {
  scanRoots: ScanRoot[];
  settings: Record<string, string>;
  onAddScanRoot: (path: string) => Promise<void>;
  onUpdateSetting: (key: string, value: string) => Promise<void>;
}

export const SettingsPage: React.FC<SettingsPageProps> = ({
  scanRoots,
  settings,
  onAddScanRoot,
  onUpdateSetting,
}) => {
  const [newRootPath, setNewRootPath] = useState('');
  const [archiveDir, setArchiveDir] = useState(settings['archive_destination'] || '');
  const [threads, setThreads] = useState(settings['scan_threads'] || '4');

  const handleAddRoot = async (e: React.FormEvent) => {
    e.preventDefault();
    if (newRootPath.trim()) {
      await onAddScanRoot(newRootPath.trim());
      setNewRootPath('');
    }
  };

  const handleSaveSettings = async (e: React.FormEvent) => {
    e.preventDefault();
    await onUpdateSetting('archive_destination', archiveDir);
    await onUpdateSetting('scan_threads', threads);
    alert('Settings Saved'); // Simulated Win32 alert
  };

  return (
    <div className="flex flex-col h-full w-full bg-[#F0F0F0] text-win32-text p-2">
      {/* Settings Panel */}
      <div className="border border-win32-borderLight border-r-win32-borderDarker border-b-win32-borderDarker p-4 mb-4">
        <h3 className="font-bold mb-2">Scan Roots</h3>
        <div className="bg-white border border-win32-borderDarker p-1 h-32 overflow-y-auto mb-2">
          {scanRoots.length === 0 ? (
            <div className="text-gray-500 italic">No roots configured.</div>
          ) : (
            scanRoots.map(r => (
              <div key={r.id} className="cursor-default hover:bg-win32-highlight hover:text-win32-highlightText px-1">
                {r.path} - {formatRelativeDate(r.last_scan_finished_at)}
              </div>
            ))
          )}
        </div>
        <form onSubmit={handleAddRoot} className="flex gap-2">
          <input
            type="text"
            value={newRootPath}
            onChange={(e) => setNewRootPath(e.target.value)}
            placeholder="E.g. D:\Projects"
            className="win32-border-inset flex-1 px-1 py-[2px] outline-none"
          />
          <button type="submit" className="win32-button">Add</button>
        </form>
      </div>

      <div className="border border-win32-borderLight border-r-win32-borderDarker border-b-win32-borderDarker p-4">
        <h3 className="font-bold mb-2">Engine Configuration</h3>
        <form onSubmit={handleSaveSettings} className="flex flex-col gap-2">
          <div className="flex items-center gap-2">
            <label className="w-40">Archive Destination:</label>
            <input
              type="text"
              value={archiveDir}
              onChange={(e) => setArchiveDir(e.target.value)}
              placeholder="Default"
              className="win32-border-inset flex-1 px-1 py-[2px] outline-none"
            />
          </div>
          <div className="flex items-center gap-2">
            <label className="w-40">Scanner Threads:</label>
            <select
              value={threads}
              onChange={(e) => setThreads(e.target.value)}
              className="win32-border-inset bg-white px-1 py-[2px] outline-none"
            >
              <option value="2">2 Threads</option>
              <option value="4">4 Threads</option>
              <option value="8">8 Threads</option>
              <option value="16">16 Threads</option>
            </select>
          </div>
          <div className="flex justify-end mt-2">
            <button type="submit" className="win32-button w-24">Apply</button>
          </div>
        </form>
      </div>
    </div>
  );
};

