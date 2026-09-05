import { useState, useEffect, useCallback, useRef } from 'react';
import { Win32TitleBar } from './components/win32/Win32TitleBar';
import { Win32MenuBar } from './components/win32/Win32MenuBar';
import { Win32TopPanel } from './components/win32/Win32TopPanel';
import { Win32Tabs, TabId } from './components/win32/Win32Tabs';
import { Win32Dialog } from './components/win32/Win32Dialog';
import { TreeViewTab } from './pages/TreeViewTab';
import { FileViewTab } from './pages/FileViewTab';
import { CleanupPage } from './pages/CleanupPage';
import { ArchivePage } from './pages/ArchivePage';
import { AnalyticsTab } from './pages/AnalyticsTab';
import { SettingsPage } from './pages/SettingsPage';
import {
  ProjectSummary,
  ProjectDetail,
  DashboardStats,
  Recommendation,
  ArchiveRecord,
  ScanRoot,
  ScanProgressPayload,
  ConfirmationToken,
  RestoreOutcome,
} from './types';
import { tauriInvoke, tauriListen, isTauri } from './lib/tauri';
import { getCurrentWindow } from '@tauri-apps/api/window';

export function App() {
  const [activeTab, setActiveTab] = useState<TabId>('tree');

  // Dialog State
  const [dialogOpen, setDialogOpen] = useState(false);
  const [dialogMessage, setDialogMessage] = useState('');
  const [dialogOnConfirm, setDialogOnConfirm] = useState<(() => void) | null>(null);

  // Show window when React is ready to avoid white flash
  useEffect(() => {
    if (isTauri()) {
      getCurrentWindow().show();
    }
  }, []);

  // Application Data States
  const [projects, setProjects] = useState<ProjectSummary[]>([]);
  const [stats, setStats] = useState<DashboardStats | null>(null);
  const [recommendations, setRecommendations] = useState<Recommendation[]>([]);
  const [archives, setArchives] = useState<ArchiveRecord[]>([]);
  const [scanRoots, setScanRoots] = useState<ScanRoot[]>([]);
  const [settings, setSettings] = useState<Record<string, string>>({});

  // Scanning State
  const [isScanning, setIsScanning] = useState(false);
  const [scanProgress, setScanProgress] = useState<ScanProgressPayload | null>(null);
  const [hasEverScanned, setHasEverScanned] = useState(false);
  const [currentScanPath, setCurrentScanPathState] = useState<string | null>(null);
  const currentScanPathRef = useRef<string | null>(null);

  const setCurrentScanPath = (path: string | null) => {
    setCurrentScanPathState(path);
    currentScanPathRef.current = path;
  };

  // Fetch all active workspace data
  const refreshAllData = useCallback(async (pathFilter?: string | null) => {
    if (!isTauri()) return;
    try {
      const filterPrefix = pathFilter !== undefined ? pathFilter : currentScanPathRef.current;

      const [fetchedProjects, fetchedStats, fetchedRecs, fetchedArchives, fetchedRoots, fetchedSettings] =
        await Promise.all([
          tauriInvoke<ProjectSummary[]>('get_projects', { filter: { path_prefix: filterPrefix } }),
          tauriInvoke<DashboardStats>('get_dashboard_stats', { pathPrefix: filterPrefix }),
          tauriInvoke<Recommendation[]>('get_recommendations', { includeDismissed: false }),
          tauriInvoke<ArchiveRecord[]>('get_archives'),
          tauriInvoke<ScanRoot[]>('get_scan_roots'),
          tauriInvoke<Record<string, string>>('get_settings'),
        ]);

      setProjects(fetchedProjects || []);
      setStats(fetchedStats || null);
      let finalRecs = fetchedRecs || [];
      if (filterPrefix) {
        finalRecs = finalRecs.filter(r => r.target_path.toLowerCase().startsWith(filterPrefix.toLowerCase()));
      }
      setRecommendations(finalRecs);
      setArchives(fetchedArchives || []);
      setScanRoots(fetchedRoots || []);
      setSettings(fetchedSettings || {});
    } catch (err) {
      console.error('Failed to load workspace data:', err);
    }
  }, []);

  // Event Subscriptions - Run once on mount
  useEffect(() => {
    refreshAllData();

    let unlistenProgress: (() => void) | undefined;
    let unlistenComplete: (() => void) | undefined;
    let unlistenError: (() => void) | undefined;
    let unlistenCleanup: (() => void) | undefined;
    let unlistenArchive: (() => void) | undefined;

    const setupListeners = async () => {
      unlistenProgress = await tauriListen<ScanProgressPayload>('scan:progress', (payload) => {
        setIsScanning(true);
        setScanProgress(payload);
      });

      unlistenComplete = await tauriListen('scan:complete', () => {
        setIsScanning(false);
        setScanProgress(null);
        setHasEverScanned(true);
        refreshAllData();
      });

      unlistenError = await tauriListen<{ message: string; path: string }>('scan:error', (payload) => {
        setIsScanning(false);
        setScanProgress(null);
        alert(`Scan failed on ${payload.path}: ${payload.message}`);
      });

      unlistenCleanup = await tauriListen('cleanup:complete', () => {
        refreshAllData();
      });

      unlistenArchive = await tauriListen('archive:complete', () => {
        refreshAllData();
      });
    };

    setupListeners();

    return () => {
      if (unlistenProgress) unlistenProgress();
      if (unlistenComplete) unlistenComplete();
      if (unlistenError) unlistenError();
      if (unlistenCleanup) unlistenCleanup();
      if (unlistenArchive) unlistenArchive();
    };
  }, [refreshAllData]);

  // Start Workspace Scan
  const handleStartScan = async (rootPath: string) => {
    if (!rootPath || !rootPath.trim()) return;
    const cleanPath = rootPath.trim();
    setIsScanning(true);
    setHasEverScanned(true);
    setProjects([]);
    setStats(null);
    setRecommendations([]);
    setScanProgress({ files_scanned: 0, projects_found: 0, current_path: cleanPath });
    setCurrentScanPath(cleanPath);
    try {
      await tauriInvoke('start_scan', { rootPath: cleanPath, forceFull: false });
    } catch (err: any) {
      console.error('Failed to start scan:', err);
      setIsScanning(false);
      setScanProgress(null);
      alert(`Scan failed to start: ${err?.message || err}`);
    }
  };

  // Settings Handlers
  const handleAddScanRoot = async (path: string) => {
    await tauriInvoke('add_scan_root', { path, label: null });
    await refreshAllData();
  };

  const handleUpdateSetting = async (key: string, value: string) => {
    await tauriInvoke('set_setting', { key, value });
    await refreshAllData();
  };

  return (
    <div className="flex flex-col h-screen w-screen bg-win32-bg text-win32-text font-sans text-win32 overflow-hidden select-none border border-win32-borderLight">
      <Win32Dialog
        isOpen={dialogOpen}
        title="Confirm Action"
        message={dialogMessage}
        onConfirm={() => {
          if (dialogOnConfirm) dialogOnConfirm();
          setDialogOpen(false);
        }}
        onCancel={() => setDialogOpen(false)}
      />
      {/* OS Title Bar */}
      <Win32TitleBar />

      {/* Menu Bar */}
      <Win32MenuBar />

      {/* Top Panel (WizTree Toolbar Clone) */}
      <Win32TopPanel
        scanRoots={scanRoots}
        stats={hasEverScanned ? stats : null}
        onScan={handleStartScan}
        isScanning={isScanning}
      />

      {/* Main Content Area (Tabbed) */}
      <div className="flex flex-col flex-1 mt-[2px] mx-[2px] mb-[2px] min-h-0">
        <Win32Tabs activeTab={activeTab} onChange={setActiveTab} />

        {/* Tab Content Container */}
        <div className="flex-1 bg-white win32-border-inset p-0 overflow-hidden relative z-0 flex flex-col min-h-0">
          {activeTab === 'tree' && <TreeViewTab projects={hasEverScanned ? projects : []} stats={hasEverScanned ? stats : null} isScanning={isScanning} scanProgress={scanProgress} />}
          {activeTab === 'files' && <FileViewTab projects={hasEverScanned ? projects : []} />}
          {activeTab === 'cleanup' && (
             <div className="p-2 h-full overflow-y-auto">
                <CleanupPage recommendations={hasEverScanned ? recommendations : []} onRequestCleanup={(rec) => {
                  setDialogMessage(`Are you sure you want to clean up ${rec.project_name}?`);
                  setDialogOnConfirm(() => async () => {
                    try {
                      const tokenData = await tauriInvoke('create_confirmation_token', {
                        actionType: rec.action_type,
                        targetPath: rec.target_path
                      }) as any;

                      let result;
                      if (rec.action_type === 'archive_project') {
                        result = await tauriInvoke('create_archive', {
                          token: tokenData.token,
                          projectId: rec.project_id
                        }) as any;
                      } else {
                        result = await tauriInvoke('execute_cleanup', {
                          token: tokenData.token
                        }) as any;
                      }

                      if (!result.success) {
                        console.error('Cleanup failed:', result.error);
                        alert('Cleanup failed: ' + result.error);
                      }
                    } catch (err) {
                      console.error('Failed to trigger cleanup:', err);
                      alert('Error: ' + err);
                    }
                  });
                  setDialogOpen(true);
                }} />
             </div>
          )}
          {activeTab === 'archive' && (
             <div className="p-2 h-full overflow-y-auto">
                <ArchivePage
                  archives={archives}
                  onOpenRestoreModal={(arc) => {
                    setDialogMessage(`Are you sure you want to restore to ${arc.original_path}?`);
                    setDialogOnConfirm(() => async () => {
                      try {
                        const tokenData = await tauriInvoke('create_confirmation_token', {
                          actionType: 'restore_project',
                          targetPath: arc.original_path
                        }) as any;

                        const result = await tauriInvoke('restore_project', {
                          token: tokenData.token,
                          archiveId: arc.id,
                          destinationPath: arc.original_path
                        }) as any;

                        if (result.outcome !== 'success') {
                          alert('Restore failed: ' + (result.error_message || 'Unknown error'));
                        } else {
                          alert('Restore completed successfully!');
                        }
                      } catch (err) {
                        alert('Error during restore: ' + err);
                      }
                    });
                    setDialogOpen(true);
                  }}
                />
             </div>
          )}
          {activeTab === 'analytics' && (
             <div className="p-2 h-full overflow-y-auto">
                <AnalyticsTab />
             </div>
          )}
          {activeTab === 'settings' && (
             <div className="p-2 h-full overflow-y-auto">
                <SettingsPage
                  scanRoots={scanRoots}
                  settings={settings}
                  onAddScanRoot={handleAddScanRoot}
                  onUpdateSetting={handleUpdateSetting}
                />
             </div>
          )}
        </div>
      </div>

      {/* Win32 Status Bar */}
      <div className="flex border-t border-win32-borderLight border-t-win32-borderDarker bg-[#F0F0F0] text-win32-text px-2 py-[2px]">
        <div className="flex-1 border-r border-win32-borderDarker pr-2 mr-2">
          {isScanning && scanProgress ? `Scanning: ${scanProgress.current_path}` : 'Ready...'}
        </div>
        <div className="w-32 border-r border-win32-borderDarker px-2">
          Items: {projects.length}
        </div>
      </div>
    </div>
  );
}

export default App;
