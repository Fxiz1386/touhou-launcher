// Lógica pura del mapa visual de controles. El backend (controls.rs) sigue
// siendo la fuente de verdad: aquí solo se interpreta su texto («Z o J»,
// «Z / X / C o J / K / L», «Flechas o W/A/S/D»…) para dibujar teclas.

/** Una alternativa: teclas que se muestran juntas (p. ej. W A S D). */
export type KeyGroup = string[];

export interface ParsedKeys {
  /** Alternativas separadas por «o». */
  groups: KeyGroup[];
  /** Texto entre paréntesis, si lo había (se muestra como aclaración). */
  hint?: string;
}

/** «Flechas» se dibuja como las cuatro flechas. */
const ARROWS: KeyGroup = ['↑', '←', '↓', '→'];

export function parseKeys(text: string): ParsedKeys {
  let body = text.trim();
  let hint: string | undefined;
  const paren = body.match(/^(.*?)\s*\((.+)\)\s*$/);
  if (paren) {
    body = paren[1].trim();
    hint = paren[2].trim();
  }
  const groups = body
    .split(/\s+o\s+/i)
    .map((alt) => alt.trim())
    .filter(Boolean)
    .map((alt) =>
      /^flechas$/i.test(alt)
        ? [...ARROWS]
        : alt
            .split('/')
            .map((k) => k.trim())
            .filter(Boolean)
    )
    .filter((g) => g.length > 0);
  return hint ? { groups, hint } : { groups };
}

/** Filas «Nota» no son teclas: van como texto. */
export function isNoteRow(name: string): boolean {
  return /^nota$/i.test(name.trim());
}

/** Etiqueta de tecla (como la escribe el backend) para un `KeyboardEvent.code`. */
export function labelForCode(code: string): string | null {
  const letter = code.match(/^Key([A-Z])$/);
  if (letter) return letter[1];
  const digit = code.match(/^Digit([0-9])$/);
  if (digit) return digit[1];
  if (/^F([1-9]|1[0-2])$/.test(code)) return code;
  switch (code) {
    case 'ArrowUp':
      return '↑';
    case 'ArrowDown':
      return '↓';
    case 'ArrowLeft':
      return '←';
    case 'ArrowRight':
      return '→';
    case 'ShiftLeft':
    case 'ShiftRight':
      return 'Shift';
    case 'Enter':
    case 'NumpadEnter':
      return 'Enter';
    case 'Escape':
      return 'Esc';
    case 'Space':
      return 'Espacio';
    default:
      return null;
  }
}

/** ¿Alguna tecla de la fila está pulsada? (para resaltar la acción). */
export function rowIsActive(parsed: ParsedKeys, pressed: ReadonlySet<string>): boolean {
  return parsed.groups.some((g) => g.some((k) => pressed.has(k)));
}
