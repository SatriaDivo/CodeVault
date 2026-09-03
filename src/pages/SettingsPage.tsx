import React, { useState, useEffect } from 'react';
import { ScanRoot, CleanupPolicy } from '../types';
import { tauriInvoke } from '../lib/tauri';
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
  const [archiveDir, setArchiveDir] = useState('');
  const [threads, setThreads] = useState('4');
  const [autoScanInterval, setAutoScanInterval] = useState('never');
  
  const [policies, setPolicies] = useState<CleanupPolicy[]>([]);
  const [policyName, setPolicyName] = useState('');
  const [policyDays, setPolicyDays] = useState('90');
  const [policyKind, setPolicyKind] = useState('ALL');
  const [policyAuto, setPolicyAuto] = useState(false);

  useEffect(() => {
    setArchiveDir(settings['archive_directory'] || '');
    setThreads(settings['scanner_threads'] || '4');
    setAutoScanInterval(settings['auto_scan_interval'] || 'never');
    loadPolicies();
  }, [settings]);

  const loadPolicies = async () => {
    try {
      const p = await tauriInvoke<CleanupPolicy[]>('get_cleanup_policies');
      setPolicies(p || []);
    } catch (e) {
      console.error('Failed to load policies', e);
    }
  };

  const handleAddPolicy = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!policyName.trim()) return;
    try {
      await tauriInvoke('add_cleanup_policy', {
        name: policyName,
        conditionDaysInactive: parseInt(policyDays) || 90,
        targetEnvKind: policyKind,
        autoDelete: policyAuto
      });
      setPolicyName('');
      loadPolicies();
    } catch (err) {
      alert(err);
    }
  };

  const handleDeletePolicy = async (id: string) => {
    if (confirm('Delete this policy?')) {
      await tauriInvoke('delete_cleanup_policy', { id });
      loadPolicies();
    }
  };

  const handleAddRoot = async (e: React.FormEvent) => {
    e.preventDefault();
    if (newRootPath.trim()) {
      await onAddScanRoot(newRootPath.trim());
      setNewRootPath('');
    }
  };

  const handleSaveSettings = async (e: React.FormEvent) => {
    e.preventDefault();
    const keys: [string, string][] = [
      ['archive_directory', archiveDir],
      ['scanner_threads', threads],
      ['auto_scan_interval', autoScanInterval],
    ];
    const errors: string[] = [];
    for (const [key, value] of keys) {
      try {
        await onUpdateSetting(key, value);
      } catch (err) {
        errors.push(`${key}: ${err}`);
      }
    }
    if (errors.length > 0) {
      alert('Failed to save settings:\n' + errors.join('\n'));
    } else {
      alert('Settings Saved');
    }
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
          <div className="flex items-center gap-2 mt-2 pt-2 border-t border-win32-borderDarker border-dashed">
            <label className="w-40">Auto-Scan Interval:</label>
            <select
              value={autoScanInterval}
              onChange={(e) => setAutoScanInterval(e.target.value)}
              className="win32-border-inset bg-white px-1 py-[2px] outline-none flex-1"
            >
              <option value="never">Never (Manual only)</option>
              <option value="daily">Daily</option>
              <option value="weekly">Weekly</option>
            </select>
          </div>
          <div className="flex justify-end mt-2">
            <button type="submit" className="win32-button w-24">Apply</button>
          </div>
        </form>
      </div>

      {/* Cleanup Policies */}
      <div className="border border-win32-borderLight border-r-win32-borderDarker border-b-win32-borderDarker p-4 mt-4">
        <h3 className="font-bold mb-2">Cleanup Policies</h3>
        <p className="text-[11px] mb-2">Define rules to automatically flag or delete stale environments during scans.</p>
        
        <div className="win32-border-inset bg-white h-32 overflow-y-auto p-1 mb-2">
          {policies.length === 0 ? (
            <p className="text-gray-500 italic p-2">No policies defined.</p>
          ) : (
            policies.map((p) => (
              <div key={p.id} className="flex justify-between items-center p-1 border-b border-gray-200 text-[11px]">
                <div>
                  <strong>{p.name}</strong>: if inactive &gt; {p.condition_days_inactive} days, 
                  target: {p.target_env_kind}, auto_delete: {p.auto_delete ? 'Yes' : 'No'}
                </div>
                <button 
                  className="px-2 bg-[#E0E0E0] border border-win32-borderDark text-red-600 hover:bg-gray-300"
                  onClick={() => handleDeletePolicy(p.id)}
                >
                  X
                </button>
              </div>
            ))
          )}
        </div>

        <form onSubmit={handleAddPolicy} className="flex flex-col gap-2 border-t border-dashed border-win32-borderDarker pt-2">
          <div className="flex gap-2">
            <input 
              type="text" 
              placeholder="Policy Name" 
              value={policyName}
              onChange={(e) => setPolicyName(e.target.value)}
              className="win32-border-inset px-1 py-[2px] w-1/4 outline-none"
            />
            <span className="self-center">if inactive &gt;</span>
            <input 
              type="number" 
              value={policyDays}
              onChange={(e) => setPolicyDays(e.target.value)}
              className="win32-border-inset px-1 py-[2px] w-16 outline-none"
            />
            <span className="self-center">days</span>
          </div>
          <div className="flex gap-2 items-center">
            <span className="self-center">target env:</span>
            <input 
              type="text" 
              value={policyKind}
              onChange={(e) => setPolicyKind(e.target.value)}
              className="win32-border-inset px-1 py-[2px] w-32 outline-none"
            />
            <label className="flex items-center ml-4 cursor-pointer gap-1">
              <input 
                type="checkbox" 
                checked={policyAuto}
                onChange={(e) => setPolicyAuto(e.target.checked)}
              />
              <span className="text-[11px]">Auto Delete? (DANGEROUS)</span>
            </label>
            <button type="submit" className="win32-button ml-auto px-4">Add Policy</button>
          </div>
        </form>
      </div>
    </div>
  );
};

