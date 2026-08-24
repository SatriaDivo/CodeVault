import React from 'react';
import { ProjectSummary } from '../types';

interface FileViewTabProps {
  projects: ProjectSummary[];
}

export const FileViewTab: React.FC<FileViewTabProps> = ({ projects }) => {
  const formatSize = (bytes: number) => {
    return (bytes / (1024 * 1024)).toFixed(1) + ' MB';
  };

  return (
    <div className="flex flex-col flex-1 min-h-0 w-full h-full bg-white text-win32-text">
      <div className="flex-1 overflow-y-auto">
        <table className="w-full text-left border-collapse" style={{ tableLayout: 'fixed' }}>
          <thead className="sticky top-0 z-10">
            <tr>
              <th className="win32-header w-[40%] font-normal">File Name</th>
              <th className="win32-header w-[15%] text-right font-normal">Size</th>
              <th className="win32-header w-[15%] text-center font-normal">Score</th>
              <th className="win32-header w-[15%] text-center font-normal">Rating</th>
              <th className="win32-header w-[15%] text-right font-normal">Modified</th>
            </tr>
          </thead>
          <tbody>
            {projects.length === 0 && (
              <tr>
                <td colSpan={5} className="p-8 text-center text-[#808080]">
                  <div className="flex flex-col items-center gap-2">
                    <span className="text-2xl">📂</span>
                    <span className="text-xs">No scan data. Select a drive or path above, then click <b>Scan</b>.</span>
                  </div>
                </td>
              </tr>
            )}
            {projects.map((p, i) => (
              <tr key={p.id} className={`${i % 2 === 0 ? 'bg-white' : 'bg-[#FAFAFA]'} hover:bg-win32-highlight hover:text-win32-highlightText cursor-default group`}>
                <td className="p-[1px] pl-1 truncate border-r border-[#E0E0E0] group-hover:border-transparent" title={p.path}>
                  <span className="inline-block w-4 text-center mr-1 text-[#DBCB78]">📁</span>
                  {p.name}
                </td>
                <td className="p-[1px] text-right pr-2 border-r border-[#E0E0E0] group-hover:border-transparent">
                  {formatSize(p.total_size_bytes)}
                </td>
                <td className="p-[1px] text-center border-r border-[#E0E0E0] group-hover:border-transparent">
                  {p.score !== null ? Math.round(p.score) : '-'}
                </td>
                <td className="p-[1px] text-center font-bold border-r border-[#E0E0E0] group-hover:border-transparent" style={{ color: p.star_rating && p.star_rating <= 2 ? '#D32F2F' : 'inherit' }}>
                  {p.star_rating !== null ? '★'.repeat(p.star_rating) : '-'}
                </td>
                <td className="p-[1px] text-right pr-1">
                  {p.last_modified_at ? new Date(p.last_modified_at * 1000).toLocaleDateString() : 'N/A'}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
};
