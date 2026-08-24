import React, { useEffect, useState } from 'react';
import { StorageAnalytics } from '../types';
import { tauriInvoke } from '../lib/tauri';

export const AnalyticsTab: React.FC = () => {
  const [analytics, setAnalytics] = useState<StorageAnalytics | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    loadAnalytics();
  }, []);

  const loadAnalytics = async () => {
    try {
      setLoading(true);
      setError(null);
      const data = await tauriInvoke<StorageAnalytics>('get_storage_analytics');
      setAnalytics(data);
    } catch (err: any) {
      setError(err.toString());
    } finally {
      setLoading(false);
    }
  };

  const formatSize = (bytes: number) => {
    if (bytes === 0) return '0 B';
    const k = 1024;
    const sizes = ['B', 'KB', 'MB', 'GB', 'TB'];
    const i = Math.floor(Math.log(bytes) / Math.log(k));
    return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + ' ' + sizes[i];
  };

  if (loading) {
    return (
      <div className="p-4 text-win32-text">
        <p>Loading analytics data...</p>
      </div>
    );
  }

  if (error) {
    return (
      <div className="p-4 text-red-600">
        <p>Error loading analytics: {error}</p>
        <button className="win32-btn mt-2 px-4 py-1" onClick={loadAnalytics}>Retry</button>
      </div>
    );
  }

  if (!analytics) return null;

  const envPercentage = analytics.total_disk_used_bytes > 0 
    ? (analytics.total_env_used_bytes / analytics.total_disk_used_bytes) * 100 
    : 0;

  return (
    <div className="flex flex-col h-full overflow-y-auto bg-win32-bg text-win32-text p-4 gap-4">
      {/* Overview Section */}
      <div className="win32-groupbox p-3">
        <div className="win32-groupbox-label">Storage Overview</div>
        <div className="flex flex-col gap-3">
          <div className="flex justify-between items-center text-[13px]">
            <span>Total CodeVault Projects Size:</span>
            <span className="font-bold">{formatSize(analytics.total_disk_used_bytes)}</span>
          </div>
          <div className="flex justify-between items-center text-[13px]">
            <span>Total Regenerable Environment Size:</span>
            <span className="font-bold text-red-700">{formatSize(analytics.total_env_used_bytes)}</span>
          </div>

          <div className="mt-2">
            <div className="flex justify-between text-[11px] mb-1">
              <span>Source Code ({formatSize(analytics.total_disk_used_bytes - analytics.total_env_used_bytes)})</span>
              <span>Environments ({formatSize(analytics.total_env_used_bytes)})</span>
            </div>
            <div className="h-4 border border-win32-borderDark flex bg-white w-full">
              <div 
                className="bg-[#008080] h-full" 
                style={{ width: `${100 - envPercentage}%` }}
                title="Source Code"
              />
              <div 
                className="bg-[#800000] h-full" 
                style={{ width: `${envPercentage}%` }}
                title="Environments"
              />
            </div>
            <p className="text-[11px] text-gray-600 mt-1 text-center">
              {envPercentage.toFixed(1)}% of your project storage is taken up by regenerable dependencies.
            </p>
          </div>
        </div>
      </div>

      <div className="flex flex-row gap-4 flex-1 min-h-0">
        {/* Left Column: Top Environments */}
        <div className="flex-1 flex flex-col min-h-0">
          <div className="win32-groupbox p-3 flex flex-col h-full">
            <div className="win32-groupbox-label">Top Space-Hogs (Artifacts)</div>
            <div className="overflow-y-auto pr-2 mt-2 flex-1">
              {analytics.top_environments.length === 0 ? (
                <p className="text-[12px] italic">No environment data found.</p>
              ) : (
                <div className="flex flex-col gap-3">
                  {analytics.top_environments.map((env, idx) => {
                    const maxEnv = analytics.top_environments[0].total_bytes;
                    const percentOfMax = (env.total_bytes / maxEnv) * 100;
                    return (
                      <div key={idx} className="flex flex-col gap-1">
                        <div className="flex justify-between text-[12px]">
                          <span className="font-bold font-mono">{env.kind}</span>
                          <span>{formatSize(env.total_bytes)}</span>
                        </div>
                        <div className="h-3 border border-win32-borderDark bg-white w-full">
                          <div 
                            className="bg-[#000080] h-full" 
                            style={{ width: `${percentOfMax}%` }}
                          />
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          </div>
        </div>

        {/* Right Column: Storage by Ecosystem */}
        <div className="flex-1 flex flex-col min-h-0">
          <div className="win32-groupbox p-3 flex flex-col h-full">
            <div className="win32-groupbox-label">Storage by Ecosystem</div>
            <div className="overflow-y-auto pr-2 mt-2 flex-1">
              {analytics.project_types_storage.length === 0 ? (
                <p className="text-[12px] italic">No ecosystem data found.</p>
              ) : (
                <div className="flex flex-col gap-3">
                  {analytics.project_types_storage.map((pt, idx) => {
                    const maxPt = analytics.project_types_storage[0].total_bytes;
                    const percentOfMax = (pt.total_bytes / maxPt) * 100;
                    return (
                      <div key={idx} className="flex flex-col gap-1">
                        <div className="flex justify-between text-[12px]">
                          <span className="font-bold uppercase">{pt.project_type}</span>
                          <span>{formatSize(pt.total_bytes)}</span>
                        </div>
                        <div className="h-3 border border-win32-borderDark bg-white w-full">
                          <div 
                            className="bg-[#800080] h-full" 
                            style={{ width: `${percentOfMax}%` }}
                          />
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          </div>
        </div>
      </div>
      
      <div className="text-right">
        <button className="win32-btn px-4 py-1" onClick={loadAnalytics}>
          Refresh Analytics
        </button>
      </div>
    </div>
  );
};
