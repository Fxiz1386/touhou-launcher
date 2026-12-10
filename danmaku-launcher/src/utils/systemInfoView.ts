// Convierte `cli sysinfo` en secciones legibles para la pestaña «Sistema».
import type { SystemInfo, SystemWarning } from '../types/touhou.ts';

/** ok = verde, bad = rojo/ámbar (algo que explica un problema), plain = dato. */
export type RowTone = 'ok' | 'bad' | 'plain';

export interface InfoRow {
  label: string;
  value: string;
  tone: RowTone;
}

export interface InfoSection {
  title: string;
  rows: InfoRow[];
}

const text = (v: string | number | null | undefined, fallback = '—'): string =>
  v === null || v === undefined || v === '' ? fallback : String(v);

const yesNo = (ok: boolean, yes = 'Sí', no = 'No'): Pick<InfoRow, 'value' | 'tone'> => ({
  value: ok ? yes : no,
  tone: ok ? 'ok' : 'bad',
});

export function buildSections(info: SystemInfo): InfoSection[] {
  const sections: InfoSection[] = [];
  const s = info.system;
  if (s) {
    sections.push({
      title: 'Sistema',
      rows: [
        { label: 'Distribución', value: text(s.os), tone: 'plain' },
        { label: 'Kernel', value: text(s.kernel), tone: 'plain' },
        { label: 'Sesión', value: [s.session, s.desktop].filter(Boolean).join(' · ') || '—', tone: 'plain' },
      ],
    });
  }
  const h = info.hardware;
  if (h) {
    sections.push({
      title: 'Hardware',
      rows: [
        { label: 'CPU', value: `${text(h.cpu)}${h.threads ? ` (${h.threads} hilos)` : ''}`, tone: 'plain' },
        { label: 'RAM', value: h.ram_gb ? `${h.ram_gb} GB` : '—', tone: 'plain' },
        {
          label: 'GPU',
          value: h.gpus.length ? h.gpus.map((g) => `${g.vendor} (${g.kernel_driver || 'sin driver'})`).join(', ') : '—',
          tone: 'plain',
        },
      ],
    });
  }
  const g = info.graphics;
  if (g) {
    const gpu = g.vulkan_gpus[0];
    sections.push({
      title: 'Gráficos',
      rows: [
        gpu
          ? { label: 'Vulkan', value: `${gpu.name} · ${gpu.driver_info || gpu.driver}`, tone: 'ok' }
          : { label: 'Vulkan', value: 'No disponible', tone: 'bad' },
        {
          label: 'Vulkan 32 bits',
          ...yesNo(g.vulkan32.ok, g.vulkan32.drivers_for_gpu.join(', ') || 'Sí', 'Falta (DXVK no arranca)'),
        },
      ],
    });
  }
  const w = info.wine;
  const p = info.prefix;
  if (w || p) {
    const rows: InfoRow[] = [];
    if (w) {
      rows.push(w.found ? { label: 'Wine', value: text(w.version), tone: 'ok' } : { label: 'Wine', value: 'No instalado', tone: 'bad' });
      if (w.found) rows.push({ label: 'Wine 32 bits', ...yesNo(w.support_32bit) });
    }
    if (p) {
      if (!p.exists) rows.push({ label: 'Prefijo', value: 'Se crea al lanzar el primer juego', tone: 'plain' });
      else {
        rows.push({ label: 'Prefijo', value: `${p.path}${p.arch ? ` (${p.arch})` : ''}`, tone: 'plain' });
        rows.push({ label: 'DXVK', ...yesNo(p.dxvk, 'Instalado (Vulkan)', 'No: WineD3D (OpenGL)') });
      }
    }
    sections.push({ title: 'Wine y prefijo', rows });
  }
  const t = info.tools;
  const l = info.launcher;
  if (t || l || info.storage) {
    const rows: InfoRow[] = [];
    if (t) {
      rows.push(
        t.gamescope
          ? { label: 'Gamescope', value: t.gamescope_version ? `Sí (${t.gamescope_version})` : 'Sí', tone: 'ok' }
          : { label: 'Gamescope', value: 'No instalado', tone: 'bad' }
      );
      rows.push({ label: 'Audio', value: text(t.audio), tone: 'plain' });
    }
    if (info.storage) rows.push({ label: 'Espacio libre', value: info.storage.free_gb != null ? `${info.storage.free_gb} GB` : '—', tone: 'plain' });
    if (l) rows.push({ label: 'Launcher', value: `${l.version}${l.appimage ? ' · AppImage' : ''}`, tone: 'plain' });
    sections.push({ title: 'Launcher y herramientas', rows });
  }
  return sections;
}

const RANK: Record<SystemWarning['level'], number> = { error: 0, warn: 1, info: 2 };

/** Avisos de más a menos grave; los `info` solo cuentan si no hay otros. */
export function sortedWarnings(info: SystemInfo | null): SystemWarning[] {
  return [...(info?.warnings ?? [])].sort((a, b) => RANK[a.level] - RANK[b.level]);
}

/** Avisos que merecen el contador de la pestaña (error y warn). */
export function importantWarningCount(info: SystemInfo | null): number {
  return (info?.warnings ?? []).filter((w) => w.level !== 'info').length;
}
