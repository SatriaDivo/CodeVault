import React, { useState } from 'react';
import { Recommendation } from '../types';
import { formatBytes } from '../lib/tauri';

interface CleanupPageProps {
  recommendations: Recommendation[];
  onRequestCleanup: (rec: Recommendation) => void;
  onBatchCleanup?: (recs: Recommendation[]) => void;
}

export const CleanupPage: React.FC<CleanupPageProps> = ({
  recommendations,
  onRequestCleanup,
}) => {
  const [selectedIds, setSelectedIds] = useState<string[]>([]);

  const totalPotentialSaving = recommendations.reduce(
    (acc, r) => acc + r.potential_saving_bytes,
    0
  );

  return (
    <div className="flex flex-col h-full w-full bg-white text-win32-text">
      {/* Header Info */}
      <div className="bg-[#F0F0F0] border-b border-win32-borderDark p-2 text-win32 mb-1">
        <div className="font-bold">Cleanup Recommendations</div>
        <div>Total Reclaimable: {formatBytes(totalPotentialSaving)}</div>
      </div>

      {/* Data Rows */}
      <div className="flex-1 overflow-y-auto">
        <table className="w-full text-left border-collapse" style={{ tableLayout: 'fixed' }}>
          <thead className="sticky top-0 z-10">
            <tr>
              <th className="win32-header w-[30%] font-normal">Project</th>
              <th className="win32-header w-[25%] font-normal">Target</th>
              <th className="win32-header w-[15%] font-normal">Action</th>
              <th className="win32-header w-[15%] text-right font-normal">Saving</th>
              <th className="win32-header w-[15%] text-center font-normal">Command</th>
            </tr>
          </thead>
          <tbody>
            {recommendations.map((rec, i) => (
              <tr key={rec.id} className={`${i % 2 === 0 ? 'bg-white' : 'bg-[#FAFAFA]'} hover:bg-win32-highlight hover:text-win32-highlightText cursor-default`}>
                <td className="p-[1px] pl-1 max-w-0 truncate" title={rec.project_name}>
                  {rec.project_name}
                </td>
                <td className="p-[1px] w-[25%] truncate" title={rec.target_path}>
                  {rec.target_folder_name || rec.target_path.split('\\').pop()}
                </td>
                <td className="p-[1px] w-[15%]">
                  {rec.action_type === 'delete_env' ? 'Delete Folder' : 'Archive'}
                </td>
                <td className="p-[1px] w-[15%] text-right pr-2">
                  {formatBytes(rec.potential_saving_bytes)}
                </td>
                <td className="p-[1px] w-[15%] text-center">
                  <button
                    onClick={() => onRequestCleanup(rec)}
                    className="win32-button"
                  >
                    Clean
                  </button>
                </td>
              </tr>
            ))}
            {recommendations.length === 0 && (
              <tr>
                <td colSpan={5} className="p-4 text-center text-win32-borderDarker italic">No cleanup recommendations found.</td>
              </tr>
            )}
          </tbody>
        </table>
      </div>
    </div>
  );
};

