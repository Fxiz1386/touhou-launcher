import { useCallback, useEffect, useState } from 'react';
import { appendLauncherEntries } from '../utils/logConsole.ts';
import type { LauncherLogEntry, RustIpcLog } from '../types/touhou.ts';

type IpcStatus = RustIpcLog['status'];

/**
 * Registros de la consola: las acciones de la GUI (lanzar, guardar…) y el
 * registro propio del launcher (historial + entradas en vivo por IPC).
 */
export function useLogs() {
  const [ipcLogs, setIpcLogs] = useState<RustIpcLog[]>([]);
  const [launcherLog, setLauncherLog] = useState<LauncherLogEntry[]>([]);
  const [launcherLogPath, setLauncherLogPath] = useState<string | null>(null);
  const [homeDir, setHomeDir] = useState<string | null>(null);

  useEffect(() => {
    const api = window.danmakuAPI;
    if (!api?.onLauncherLog) return;
    const unsubscribe = api.onLauncherLog((entry) =>
      setLauncherLog((prev) => appendLauncherEntries(prev, [entry]))
    );
    api.getLauncherLog?.()
      .then(({ entries, filePath, home }) => {
        setLauncherLog((prev) => appendLauncherEntries(entries, prev));
        setLauncherLogPath(filePath);
        setHomeDir(home ?? null);
      })
      .catch(() => {});
    return unsubscribe;
  }, []);

  const addIpcLog = useCallback(
    (
      command: string,
      payload: Record<string, unknown>,
      response: Record<string, unknown>,
      status: IpcStatus = 'success'
    ) => {
      const id = `log_${Date.now()}_${Math.random().toString(36).substring(2, 6)}`;
      setIpcLogs((prev) => [
        {
          id,
          timestamp: new Date().toLocaleTimeString(),
          createdAt: Date.now(),
          command,
          payload,
          response,
          status,
        },
        ...prev.slice(0, 99),
      ]);
      return id;
    },
    []
  );

  const updateIpcLog = useCallback(
    (id: string, updates: Partial<Pick<RustIpcLog, 'response' | 'status' | 'payload'>>) => {
      setIpcLogs((prev) => prev.map((l) => (l.id === id ? { ...l, ...updates } : l)));
    },
    []
  );

  const clearLogs = useCallback(() => {
    setIpcLogs([]);
    setLauncherLog([]);
  }, []);

  return { ipcLogs, addIpcLog, updateIpcLog, launcherLog, launcherLogPath, homeDir, clearLogs };
}
