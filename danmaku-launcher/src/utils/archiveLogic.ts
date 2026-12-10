// Lógica pura del instalador de archivos (.zip / .7z / .rar).

/**
 * Pistas por juego, en orden de prioridad: spin-offs primero (para que
 * «th123» no se tome por «th12») y la saga principal de la más nueva a la
 * más antigua. Solo orienta el registro: el juego real lo decide el backend.
 */
const FILENAME_HINTS: [code: string, needles: string[]][] = [
  ['TH185', ['th185', '18.5', 'black market']],
  ['TH175', ['th175', '17.5', 'sunken fossil']],
  ['TH165', ['th165', '16.5', 'violet detector']],
  ['TH155', ['th155', '15.5', 'antinomy']],
  ['TH145', ['th145', '14.5', 'urban legend']],
  ['TH143', ['th143', '14.3', 'impossible spell']],
  ['TH135', ['th135', '13.5', 'hopeless masquerade']],
  ['TH128', ['th128', '12.8', 'fairy wars']],
  ['TH125', ['th125', '12.5', 'double spoiler']],
  ['TH123', ['th123', '12.3', 'hisoutensoku']],
  ['TH105', ['th105', '10.5', 'scarlet weather']],
  ['TH095', ['th095', '9.5', 'shoot the bullet']],
  ['TH075', ['th075', '7.5', 'immaterial and missing']],
  ['TH20', ['th20', 'fossilized wonders']],
  ['TH19', ['th19', 'unfinished dream']],
  ['TH18', ['th18', 'unconnected marketeers']],
  ['TH17', ['th17', 'wily beast']],
  ['TH16', ['th16', 'hidden star']],
  ['TH15', ['th15', 'legacy of lunatic']],
  ['TH14', ['th14', 'double dealing']],
  ['TH13', ['th13', 'ten desires']],
  ['TH12', ['th12', 'fantastic object', 'ufo']],
  ['TH11', ['th11', 'subterranean animism', 'chireiden']],
  ['TH10', ['th10', 'mountain of faith', 'fuujinroku']],
  ['TH09', ['th09', 'flower view', 'kaeizuka']],
  ['TH08', ['th08', 'imperishable night', 'eiyashou']],
  ['TH07', ['th07', 'cherry blossom', 'youyoumu']],
  ['TH06', ['th06', 'scarlet devil', 'koumakyou']],
  ['TH05', ['th05', 'mystic square']],
  ['TH04', ['th04', 'lotus land']],
  ['TH03', ['th03', 'phantasmagoria of dim']],
  ['TH02', ['th02', 'story of eastern']],
  ['TH01', ['th01', 'highly responsive']],
];

export function guessGameFromFilename(fileName: string): string {
  const lower = fileName.toLowerCase();
  const hit = FILENAME_HINTS.find(([, needles]) => needles.some((n) => lower.includes(n)));
  return hit ? hit[0] : 'Touhou';
}

/** El backend pide contraseña: se muestra el campo para escribirla. */
export function isPasswordError(message: string | null | undefined): boolean {
  if (!message) return false;
  const lower = message.toLowerCase();
  return lower.includes('contraseña') || lower.includes('password');
}

/** Nombre del archivo a partir de su ruta. */
export function fileNameOf(path: string): string {
  return path.split('/').pop() || path;
}

/** Flujo según el archivo: un juego suelto o un paquete de varios. */
export function archiveKind(fileName: string): 'archive' | 'bundle' | null {
  const lower = fileName.toLowerCase();
  if (lower.endsWith('.tar.zst') || lower.endsWith('.zst')) return 'bundle';
  if (/\.(zip|7z|rar)$/.test(lower)) return 'archive';
  return null;
}

/** Tamaño legible (GB/MB) para los paquetes. */
export function formatBytes(bytes: number): string {
  if (bytes >= 1024 ** 3) return `${(bytes / 1024 ** 3).toFixed(1)} GB`;
  return `${Math.max(1, Math.round(bytes / 1024 ** 2))} MB`;
}
