import React from 'react';

interface Win32DialogProps {
  isOpen: boolean;
  title: string;
  message: string;
  onConfirm: () => void;
  onCancel: () => void;
}

export const Win32Dialog: React.FC<Win32DialogProps> = ({ isOpen, title, message, onConfirm, onCancel }) => {
  if (!isOpen) return null;
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black bg-opacity-50 select-none">
      <div className="win32-window min-w-[300px] max-w-[400px] bg-win32-bg flex flex-col shadow-[2px_2px_0_#000]">
        <div className="win32-titlebar flex justify-between items-center px-1 py-[2px] bg-gradient-to-r from-[#000080] to-[#1084d0] text-white font-bold text-xs">
          <span>{title}</span>
          <button className="win32-titlebar-btn bg-[#C0C0C0] text-black px-2 shadow-[inset_1px_1px_#fff,inset_-1px_-1px_#808080]" onClick={onCancel}>X</button>
        </div>
        <div className="p-4 flex flex-col gap-4 text-sm bg-win32-bg border border-white border-b-[#808080] border-r-[#808080]">
          <p>{message}</p>
          <div className="flex justify-center gap-4 mt-2">
            <button className="win32-btn px-6 py-1 bg-[#E0E0E0] border-2 border-t-white border-l-white border-b-black border-r-black active:border-t-black active:border-l-black active:border-b-white active:border-r-white active:bg-[#D0D0D0]" onClick={onConfirm}>OK</button>
            <button className="win32-btn px-4 py-1 bg-[#E0E0E0] border-2 border-t-white border-l-white border-b-black border-r-black active:border-t-black active:border-l-black active:border-b-white active:border-r-white active:bg-[#D0D0D0]" onClick={onCancel}>Cancel</button>
          </div>
        </div>
      </div>
    </div>
  );
};
