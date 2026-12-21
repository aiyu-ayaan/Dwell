// The page gets these two functions and nothing else of Electron.
import { contextBridge, ipcRenderer } from 'electron';

contextBridge.exposeInMainWorld('example', {
  call: (method: string, args: unknown[]) => ipcRenderer.invoke('dwell', method, args),
  token: () => ipcRenderer.invoke('token'),
});
