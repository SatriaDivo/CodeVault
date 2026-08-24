import React from 'react';
import { ArchiveRecord } from '../types';
import { formatBytes, formatRelativeDate } from '../lib/tauri';

interface ArchivePageProps {
  archives: ArchiveRecord[];
  onOpenRestoreModal: (archive: ArchiveRecord) => void;
}

export const ArchivePage: React.FC<ArchivePageProps> = ({
  archives,
  onOpenRestoreModal,
}) => {
  const totalArchivedSpace = archives.reduce((acc, a) => acc + a.archive_size_bytes, 0);
  const totalOriginalSpace = archives.reduce((acc, a) => acc + a.total_source_size_bytes, 0);
  const totalSaved = Math.max(0, totalOriginalSpace - totalArchivedSpace);

  return (
    <div className="flex flex-col h-full w-full bg-white text-win32-text">
      {/* Header Info */}
      <div className="bg-[#F0F0F0] border-b border-win32-borderDark p-2 text-win32 mb-1 flex justify-between">
        <div className="font-bold">Project Archives</div>
        <div>Total Saved: {formatBytes(totalSaved)}</div>
      </div>

      {/* Data Rows */}
      <div className="flex-1 overflow-y-auto">
        <table className="w-full text-left border-collapse" style={{ tableLayout: 'fixed' }}>
          <thead className="sticky top-0 z-10">
            <tr>
              <th className="win32-header w-[30%] font-normal">Project</th>
              <th className="win32-header w-[30%] font-normal">Original Path</th>
              <th className="win32-header w-[15%] text-right font-normal">Archived Size</th>
              <th className="win32-header w-[15%] text-right font-normal">Date</th>
              <th className="win32-header w-[10%] text-center font-normal">Command</th>
            </tr>
          </thead>
          <tbody>
            {archives.map((arc, i) => (
              <tr key={arc.id} className={`${i % 2 === 0 ? 'bg-white' : 'bg-[#FAFAFA]'} hover:bg-win32-highlight hover:text-win32-highlightText cursor-default`}>
                <td className="p-[1px] pl-1 max-w-0 truncate" title={arc.original_path.split(/[/\\]/).pop() || arc.original_path}>
                  {arc.original_path.split(/[/\\]/).pop() || arc.original_path}
                </td>
                <td className="p-[1px] w-[30%] truncate" title={arc.original_path}>
                  {arc.original_path}
                </td>
                <td className="p-[1px] w-[15%] text-right pr-2">
                  {formatBytes(arc.archive_size_bytes)}
                </td>
                <td className="p-[1px] w-[15%] text-right pr-2">
                  {formatRelativeDate(arc.archived_at)}
                </td>
                <td className="p-[1px] w-[10%] text-center">
                  <button
                    onClick={() => onOpenRestoreModal(arc)}
                    className="win32-button"
                  >
                    Restore
                  </button>
                </td>
              </tr>
            ))}
            {archives.length === 0 && (
              <tr>
                <td colSpan={5} className="p-4 text-center text-win32-borderDarker italic">No archives found.</td>
              </tr>
            )}
          </tbody>
        </table>
      </div>
    </div>
  );
};
