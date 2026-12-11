import { useEffect, useRef } from 'react';
import type { EffectiveTheme } from '../utils/themeLogic.ts';

export type DanmakuMode = 'sakura' | 'danmaku' | 'minimal' | 'off';

export const DANMAKU_MODE_ORDER: DanmakuMode[] = ['sakura', 'danmaku', 'minimal', 'off'];

export const DANMAKU_MODE_LABELS: Record<DanmakuMode, string> = {
  sakura: 'Sakura',
  danmaku: 'Danmaku',
  minimal: 'Mínimo',
  off: 'Desactivado',
};

interface DanmakuCanvasProps {
  mode: DanmakuMode;
  theme?: EffectiveTheme;
  /** Detiene la animación (p. ej. mientras hay un juego en marcha, para no robarle GPU). */
  paused?: boolean;
  /**
   * Congela la animación sin perder su estado (ventana sin foco o un modal
   * encima): no pide fotogramas y, al volver, sigue donde estaba.
   */
  frozen?: boolean;
}

/*
 * Fondo animado inspirado en el gameplay de los danmaku:
 *  1. Escenario con scroll vertical (niebla y estrellas en parallax), como el
 *     fondo que avanza durante una fase.
 *  2. Círculo mágico de spell card girando lentamente (pre-renderizado una vez).
 *  3. Capa del modo: pétalos de sakura con profundidad, o patrones de balas
 *     reales (anillos, espirales y abanicos) con el aspecto de las balas de Touhou.
 * Todo el movimiento va por tiempo (dt), no por frame, así que la velocidad no
 * depende de la tasa de refresco. Con «reducir movimiento» se pinta un único
 * fotograma estático.
 */

type Rgb = [number, number, number];

interface Palette {
  ink: Rgb; // círculo mágico y líneas
  mist: Rgb;
  star: Rgb;
  bullets: Rgb[];
  petals: Rgb[];
  composite: GlobalCompositeOperation;
  strength: number; // multiplicador de opacidad global de la capa
}

const PALETTES: Record<EffectiveTheme, Palette> = {
  dark: {
    ink: [244, 63, 94],
    mist: [136, 19, 55],
    star: [255, 228, 230],
    bullets: [
      [244, 63, 94],
      [56, 189, 248],
      [168, 85, 247],
      [250, 204, 21],
      [52, 211, 153],
    ],
    petals: [
      [244, 114, 182],
      [251, 113, 133],
      [253, 164, 175],
    ],
    composite: 'lighter',
    strength: 1,
  },
  light: {
    ink: [225, 29, 72],
    mist: [251, 207, 232],
    star: [190, 18, 60],
    bullets: [
      [225, 29, 72],
      [2, 132, 199],
      [147, 51, 234],
      [217, 119, 6],
      [5, 150, 105],
    ],
    petals: [
      [236, 72, 153],
      [244, 63, 94],
      [251, 113, 133],
    ],
    composite: 'source-over',
    strength: 0.75,
  },
};

const rgba = ([r, g, b]: Rgb, a: number) => `rgba(${r}, ${g}, ${b}, ${a})`;
const rand = (min: number, max: number) => min + Math.random() * (max - min);
const pick = <T,>(arr: T[]): T => arr[Math.floor(Math.random() * arr.length)];

/** Sprite de bala estilo Touhou: halo de color y núcleo blanco. */
function makeBulletSprite(color: Rgb, radius: number, dark: boolean): HTMLCanvasElement {
  const pad = radius * 1.8;
  const size = Math.ceil(pad * 2);
  const c = document.createElement('canvas');
  c.width = c.height = size;
  const g = c.getContext('2d')!;
  const grad = g.createRadialGradient(pad, pad, 0, pad, pad, pad);
  grad.addColorStop(0, 'rgba(255,255,255,1)');
  grad.addColorStop(0.32, 'rgba(255,255,255,0.95)');
  grad.addColorStop(0.42, rgba(color, 1));
  grad.addColorStop(0.62, rgba(color, dark ? 0.45 : 0.6));
  grad.addColorStop(1, rgba(color, 0));
  g.fillStyle = grad;
  g.fillRect(0, 0, size, size);
  if (!dark) {
    // En tema claro el núcleo blanco no destaca: contorno fino de color.
    g.strokeStyle = rgba(color, 0.9);
    g.lineWidth = Math.max(1, radius * 0.18);
    g.beginPath();
    g.arc(pad, pad, radius * 0.55, 0, Math.PI * 2);
    g.stroke();
  }
  return c;
}

/** Círculo mágico de spell card (anillos, hexagrama y marcas), dibujado una vez. */
function makeSpellCircle(radius: number, ink: Rgb): HTMLCanvasElement {
  const size = Math.ceil(radius * 2 + 8);
  const c = document.createElement('canvas');
  c.width = c.height = size;
  const g = c.getContext('2d')!;
  const cx = size / 2;
  g.translate(cx, cx);
  g.strokeStyle = rgba(ink, 1);
  g.fillStyle = rgba(ink, 1);

  const ring = (r: number, w: number) => {
    g.lineWidth = w;
    g.beginPath();
    g.arc(0, 0, r, 0, Math.PI * 2);
    g.stroke();
  };
  ring(radius, 2);
  ring(radius * 0.94, 1);
  ring(radius * 0.62, 1.5);
  ring(radius * 0.3, 1);

  // Marcas entre los dos anillos exteriores (como el texto rúnico del círculo).
  for (let i = 0; i < 72; i++) {
    const a = (i / 72) * Math.PI * 2;
    const long = i % 6 === 0;
    const r0 = radius * 0.945;
    const r1 = radius * (long ? 0.995 : 0.975);
    g.lineWidth = long ? 2 : 1;
    g.beginPath();
    g.moveTo(Math.cos(a) * r0, Math.sin(a) * r0);
    g.lineTo(Math.cos(a) * r1, Math.sin(a) * r1);
    g.stroke();
  }

  // Hexagrama inscrito.
  const tri = (offset: number) => {
    g.beginPath();
    for (let i = 0; i < 3; i++) {
      const a = offset + (i / 3) * Math.PI * 2;
      const x = Math.cos(a) * radius * 0.92;
      const y = Math.sin(a) * radius * 0.92;
      if (i === 0) g.moveTo(x, y);
      else g.lineTo(x, y);
    }
    g.closePath();
    g.lineWidth = 1.5;
    g.stroke();
  };
  tri(-Math.PI / 2);
  tri(Math.PI / 2);

  // Pequeños sellos en las puntas.
  for (let i = 0; i < 6; i++) {
    const a = -Math.PI / 2 + (i / 6) * Math.PI * 2;
    g.beginPath();
    g.arc(Math.cos(a) * radius * 0.92, Math.sin(a) * radius * 0.92, radius * 0.035, 0, Math.PI * 2);
    g.fill();
  }

  // Estrella interior de 8 puntas.
  g.beginPath();
  for (let i = 0; i < 16; i++) {
    const a = (i / 16) * Math.PI * 2;
    const r = i % 2 === 0 ? radius * 0.3 : radius * 0.16;
    if (i === 0) g.moveTo(Math.cos(a) * r, Math.sin(a) * r);
    else g.lineTo(Math.cos(a) * r, Math.sin(a) * r);
  }
  g.closePath();
  g.lineWidth = 1;
  g.stroke();
  return c;
}

interface Star {
  x: number;
  y: number;
  depth: number; // 0.2 (lejos) – 1 (cerca)
  twinkle: number;
}

interface MistBand {
  y: number;
  height: number;
  speed: number;
  alpha: number;
  drift: number;
}

interface Petal {
  x: number;
  y: number;
  depth: number;
  size: number;
  vx: number;
  vy: number;
  spin: number;
  angle: number;
  flutter: number;
  flutterSpeed: number;
  color: Rgb;
}

interface Bullet {
  x: number;
  y: number;
  vx: number;
  vy: number;
  sprite: HTMLCanvasElement;
  life: number;
}

interface Emitter {
  x: number;
  y: number;
  kind: 'ring' | 'spiral' | 'fan';
  color: number;
  timer: number; // s hasta el siguiente disparo
  shotsLeft: number;
  angle: number;
  spin: number;
  speed: number;
}

const MAX_BULLETS = 420;

export default function DanmakuCanvas({ mode, theme = 'dark', paused = false, frozen = false }: DanmakuCanvasProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const frozenRef = useRef(frozen);
  const setFrozenRef = useRef<((f: boolean) => void) | null>(null);

  useEffect(() => {
    if (mode === 'off') return;
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const palette = PALETTES[theme];
    const dark = theme === 'dark';
    const reduceMotion = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? false;
    // Fondo difuminado detrás de la interfaz: a 1:1 no se nota y pinta
    // muchos menos píxeles en pantallas HiDPI.
    const dpr = 1;

    let width = 0;
    let height = 0;
    let circle: HTMLCanvasElement | null = null;
    let circleRadius = 0;

    const stars: Star[] = [];
    const mist: MistBand[] = [];
    const petals: Petal[] = [];
    const bullets: Bullet[] = [];
    const emitters: Emitter[] = [];
    const sprites = palette.bullets.map((c) => [makeBulletSprite(c, 5, dark), makeBulletSprite(c, 8, dark)]);

    const resize = () => {
      width = window.innerWidth;
      height = window.innerHeight;
      canvas.width = Math.floor(width * dpr);
      canvas.height = Math.floor(height * dpr);
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      const r = Math.round(Math.min(width, height) * 0.42);
      if (r !== circleRadius) {
        circleRadius = r;
        circle = makeSpellCircle(r, palette.ink);
      }
    };
    resize();

    // Escenario: estrellas en tres profundidades y bandas de niebla.
    const starCount = mode === 'minimal' ? 40 : 80;
    for (let i = 0; i < starCount; i++) {
      stars.push({ x: Math.random() * width, y: Math.random() * height, depth: rand(0.2, 1), twinkle: rand(0, 6.28) });
    }
    for (let i = 0; i < 5; i++) {
      mist.push({
        y: Math.random() * height,
        height: rand(120, 260),
        speed: rand(10, 26),
        alpha: rand(0.04, 0.09),
        drift: rand(0, 6.28),
      });
    }

    if (mode === 'sakura' || mode === 'minimal') {
      const count = mode === 'minimal' ? 12 : 42;
      for (let i = 0; i < count; i++) petals.push(newPetal(true));
    }

    function newPetal(anywhere: boolean): Petal {
      const depth = rand(0.35, 1);
      return {
        x: Math.random() * width,
        y: anywhere ? Math.random() * height : -20,
        depth,
        size: (mode === 'minimal' ? 4 : 5) + depth * 6,
        vx: rand(-12, 20) * depth,
        vy: rand(18, 38) * depth,
        spin: rand(-0.8, 0.8),
        angle: rand(0, 6.28),
        flutter: rand(0, 6.28),
        flutterSpeed: rand(1.5, 3.2),
        color: pick(palette.petals),
      };
    }

    function newEmitter(): Emitter {
      const kinds: Emitter['kind'][] = ['ring', 'spiral', 'fan'];
      const kind = pick(kinds);
      return {
        x: rand(0.15, 0.85) * width,
        y: rand(0.12, 0.6) * height,
        kind,
        color: Math.floor(Math.random() * palette.bullets.length),
        timer: rand(0.2, 1.2),
        shotsLeft: kind === 'spiral' ? 60 : kind === 'ring' ? 4 : 6,
        angle: rand(0, 6.28),
        spin: rand(0.18, 0.32) * (Math.random() > 0.5 ? 1 : -1),
        speed: rand(38, 62),
      };
    }

    const spawn = (e: Emitter, angle: number, big: boolean) => {
      if (bullets.length >= MAX_BULLETS) return;
      bullets.push({
        x: e.x,
        y: e.y,
        vx: Math.cos(angle) * e.speed,
        vy: Math.sin(angle) * e.speed,
        sprite: sprites[e.color][big ? 1 : 0],
        life: 0,
      });
    };

    const fire = (e: Emitter) => {
      if (e.kind === 'ring') {
        const n = 20;
        for (let i = 0; i < n; i++) spawn(e, e.angle + (i / n) * Math.PI * 2, true);
        e.angle += Math.PI / n; // anillos alternados
        e.timer = 0.9;
      } else if (e.kind === 'spiral') {
        for (let arm = 0; arm < 3; arm++) spawn(e, e.angle + (arm / 3) * Math.PI * 2, false);
        e.angle += e.spin;
        e.timer = 0.09;
      } else {
        // Abanico apuntando hacia abajo (hacia «el jugador»).
        const n = 7;
        const base = Math.PI / 2 + Math.sin(e.angle) * 0.5;
        for (let i = 0; i < n; i++) spawn(e, base + (i - (n - 1) / 2) * 0.16, false);
        e.angle += 0.9;
        e.timer = 0.5;
      }
      e.shotsLeft--;
    };

    if (mode === 'danmaku') {
      emitters.push(newEmitter(), newEmitter());
    }

    let elapsed = 0;

    const drawScenery = (dt: number) => {
      // Niebla que avanza hacia abajo, como el suelo del escenario.
      for (const band of mist) {
        band.y += band.speed * dt;
        band.drift += dt * 0.3;
        if (band.y - band.height > height) {
          band.y = -band.height;
          band.speed = rand(10, 26);
        }
        const grad = ctx.createLinearGradient(0, band.y - band.height, 0, band.y + band.height);
        grad.addColorStop(0, rgba(palette.mist, 0));
        grad.addColorStop(0.5, rgba(palette.mist, band.alpha * palette.strength));
        grad.addColorStop(1, rgba(palette.mist, 0));
        ctx.fillStyle = grad;
        const sway = Math.sin(band.drift) * 40;
        ctx.fillRect(-60 + sway, band.y - band.height, width + 120, band.height * 2);
      }

      // Estrellas en parallax: las cercanas bajan más rápido.
      for (const s of stars) {
        s.y += (8 + 30 * s.depth) * dt;
        s.twinkle += dt * (1 + s.depth * 2);
        if (s.y > height + 4) {
          s.y = -4;
          s.x = Math.random() * width;
        }
        const a = (0.25 + 0.35 * s.depth) * (0.6 + 0.4 * Math.sin(s.twinkle)) * palette.strength;
        ctx.fillStyle = rgba(palette.star, a);
        const r = 0.6 + s.depth * 1.1;
        ctx.fillRect(s.x - r / 2, s.y - r / 2, r, r);
      }
    };

    const drawCircle = () => {
      if (!circle) return;
      // Detrás de la biblioteca, ligeramente a la izquierda del centro.
      const cx = width * 0.36;
      const cy = height * 0.55;
      const pulse = 1 + Math.sin(elapsed * 0.6) * 0.015;
      const half = circle.width / 2;

      ctx.save();
      ctx.translate(cx, cy);
      ctx.globalAlpha = (dark ? 0.17 : 0.13) * palette.strength;
      ctx.rotate(elapsed * 0.05);
      ctx.scale(pulse, pulse);
      ctx.drawImage(circle, -half, -half);
      // Segundo círculo interior en sentido contrario, como en las spell cards.
      ctx.rotate(-elapsed * 0.13);
      ctx.scale(0.5, 0.5);
      ctx.globalAlpha = (dark ? 0.12 : 0.1) * palette.strength;
      ctx.drawImage(circle, -half, -half);
      ctx.restore();
    };

    const drawPetals = (dt: number) => {
      for (let i = 0; i < petals.length; i++) {
        const p = petals[i];
        p.flutter += p.flutterSpeed * dt;
        p.angle += p.spin * dt;
        p.x += (p.vx + Math.sin(p.flutter * 0.7) * 14 * p.depth) * dt;
        p.y += p.vy * dt;
        if (p.y > height + 24 || p.x < -40 || p.x > width + 40) {
          petals[i] = newPetal(false);
          continue;
        }
        ctx.save();
        ctx.translate(p.x, p.y);
        ctx.rotate(p.angle);
        // Giro en 3D: el pétalo se estrecha al ponerse de canto.
        ctx.scale(Math.max(0.15, Math.abs(Math.cos(p.flutter))), 1);
        ctx.fillStyle = rgba(p.color, (0.18 + 0.32 * p.depth) * palette.strength);
        const s = p.size;
        ctx.beginPath();
        ctx.moveTo(0, -s);
        ctx.bezierCurveTo(s * 0.9, -s * 0.6, s * 0.6, s * 0.7, 0, s);
        ctx.bezierCurveTo(-s * 0.6, s * 0.7, -s * 0.9, -s * 0.6, 0, -s);
        ctx.fill();
        ctx.restore();
      }
    };

    const drawBullets = (dt: number) => {
      for (let i = emitters.length - 1; i >= 0; i--) {
        const e = emitters[i];
        e.timer -= dt;
        while (e.timer <= 0 && e.shotsLeft > 0) fire(e);
        if (e.shotsLeft <= 0) emitters[i] = newEmitter();
      }

      ctx.globalCompositeOperation = palette.composite;
      const margin = 30;
      for (let i = bullets.length - 1; i >= 0; i--) {
        const b = bullets[i];
        b.x += b.vx * dt;
        b.y += b.vy * dt;
        b.life += dt;
        if (b.x < -margin || b.x > width + margin || b.y < -margin || b.y > height + margin) {
          bullets[i] = bullets[bullets.length - 1];
          bullets.pop();
          continue;
        }
        // Aparecen con un breve fundido, como al ser disparadas.
        ctx.globalAlpha = Math.min(1, b.life * 4) * 0.38 * palette.strength;
        const half = b.sprite.width / 2;
        ctx.drawImage(b.sprite, b.x - half, b.y - half);
      }
      ctx.globalAlpha = 1;
      ctx.globalCompositeOperation = 'source-over';
    };

    const frame = (dt: number) => {
      elapsed += dt;
      ctx.clearRect(0, 0, width, height);
      drawScenery(dt);
      drawCircle();
      if (mode === 'danmaku') drawBullets(dt);
      else drawPetals(dt);
    };

    let rafId = 0;
    // 30 fps bastan para un fondo lento y reducen a la mitad el trabajo de GPU.
    const FRAME_MS = 1000 / 30;
    let last = performance.now();
    const loop = (now: number) => {
      rafId = requestAnimationFrame(loop);
      if (now - last < FRAME_MS - 2) return;
      // dt acotado: al volver de una pestaña oculta no hay saltos.
      const dt = Math.min((now - last) / 1000, 0.05);
      last = now;
      frame(dt);
    };

    const staticFrame = () => {
      // Un fotograma estático y representativo (con balas ya en pantalla).
      if (mode === 'danmaku') for (let i = 0; i < 90; i++) frame(1 / 30);
      else frame(0);
    };

    if (reduceMotion || paused) {
      staticFrame();
    } else {
      const setFrozen = (f: boolean) => {
        cancelAnimationFrame(rafId);
        rafId = 0;
        if (!f) {
          last = performance.now();
          rafId = requestAnimationFrame(loop);
        }
      };
      setFrozenRef.current = setFrozen;
      if (frozenRef.current) staticFrame();
      setFrozen(frozenRef.current);
    }

    const handleResize = () => {
      resize();
      // Redimensionar borra el lienzo: sin animación, se repinta el estado actual.
      if (reduceMotion || paused || frozenRef.current) frame(0);
    };
    window.addEventListener('resize', handleResize);

    return () => {
      window.removeEventListener('resize', handleResize);
      cancelAnimationFrame(rafId);
      setFrozenRef.current = null;
    };
  }, [mode, theme, paused]);

  useEffect(() => {
    frozenRef.current = frozen;
    setFrozenRef.current?.(frozen);
  }, [frozen]);

  if (mode === 'off') return null;

  return (
    <canvas
      ref={canvasRef}
      className="pointer-events-none fixed inset-0 z-0 h-full w-full"
      aria-hidden="true"
    />
  );
}
