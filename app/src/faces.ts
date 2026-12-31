// Las caras: un cuerpo sencillo y dos ojos. La ventana del vídeo dibuja las mismas, así que los
// trazados y la forma de elegirlas también están en crates/player/interface/syncview.lua.

/** Trazados en una cuadrícula de 64 × 64, solo con M, L, C y Z. */
export interface Shape {
  body: string;
  /** Punto medio entre los dos ojos. */
  eyes: [x: number, y: number];
}

export const SHAPES: Shape[] = [
  {
    body: 'M32 8C45.8 8 57 19.2 57 33C57 46.8 45.8 58 32 58C18.2 58 7 46.8 7 33C7 19.2 18.2 8 32 8Z',
    eyes: [32, 32],
  },
  {
    body: 'M32 9C50 9 56 15 56 33C56 51 50 57 32 57C14 57 8 51 8 33C8 15 14 9 32 9Z',
    eyes: [32, 32],
  },
  {
    body: 'M9 30C9 17 18.7 7 32 7C45.3 7 55 17 55 30L55 54C55 58 50.5 59.5 47.5 56.5C45 54 42 54 39.7 56.5C35.5 60.5 28.5 60.5 24.3 56.5C22 54 19 54 16.5 56.5C13.5 59.5 9 58 9 54Z',
    eyes: [32, 29],
  },
  {
    body: 'M9 36L9 13C9 9 13 8 15.5 10.5L22 16.5C28 14.8 36 14.8 42 16.5L48.5 10.5C51 8 55 9 55 13L55 36C55 50 46 58 32 58C18 58 9 50 9 36Z',
    eyes: [32, 36],
  },
  {
    body: 'M13 41C13 35 15.5 31 16.5 28L15 13C14.5 5 25 3 27 11L29.5 23C31 22.8 33 22.8 34.5 23L37 11C39 3 49.5 5 49 13L47.5 28C48.5 31 51 35 51 41C51 52 43.5 59 32 59C20.5 59 13 52 13 41Z',
    eyes: [32, 40],
  },
  {
    body: 'M9.5 36C9.5 31 10.5 27 12.5 24C5 20 7 8 16 8C20 8 22.5 10 23.8 12.8C29 11 35 11 40.2 12.8C41.5 10 44 8 48 8C57 8 59 20 51.5 24C53.5 27 54.5 31 54.5 36C54.5 49 45 58 32 58C19 58 9.5 49 9.5 36Z',
    eyes: [32, 34],
  },
  {
    body: 'M32 5C36 12 55 20 55 37C55 50 45 58 32 58C19 58 9 50 9 37C9 20 28 12 32 5Z',
    eyes: [32, 37],
  },
  {
    body: 'M8 16.5C8 13.28 9.72 10.31 12.5 8.7C15.29 7.1 18.72 7.1 21.51 8.71L50.01 25.21C52.79 26.82 54.5 29.79 54.5 33C54.5 36.21 52.79 39.18 50.01 40.79L21.51 57.29C18.72 58.9 15.29 58.9 12.5 57.3C9.72 55.69 8 52.72 8 49.5Z',
    eyes: [26, 32],
  },
];

/** Lo que dicen los ojos: tranquilo, listo, cargando, sin conexión o con un problema. */
export type Mood = 'calm' | 'happy' | 'waiting' | 'asleep' | 'upset';

const encoder = new TextEncoder();

/** El mismo nombre da siempre la misma cara, en todos los equipos. */
export function faceOf(name: string): { shape: Shape; hollow: boolean } {
  let seed = 7;
  for (const byte of encoder.encode(name.trim())) seed = (seed * 31 + byte) % 65_521;
  const shape = SHAPES[seed % SHAPES.length] as Shape;
  return { shape, hollow: Math.floor(seed / SHAPES.length) % 2 === 1 };
}
