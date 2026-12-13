/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The level wheel of the M475A: its drawing (an LED ring and a knurled wheel) and its feel (ten turns, faster when
 * spun faster).
 *
 * Why a separate file: the wheel drawing is art that other faces reuse (the XTM's M5200 COMPUTER and STREAM DECK,
 * through src/modules/wheel-art.ts). headphones-module.ts uses it and re-exports `wheelArt`.
 */

/**
 * The number of turns from silence to full. The wheel is like the monitor wheel of the Renaissance console: endless,
 * and faster when spun faster.
 */
export const TURNS = 10;
/**
 * Gives the acceleration for a speed (turns a second, smoothed). Up to one turn a second, ten turns go exactly end
 * to end (user: "ten turns = full range"; slow hands make slow changes). Faster flicks go up to eight times.
 */
export const accel = (speed: number) => Math.min(8, Math.max(1, speed * speed));
/** The number of lamps in the LED ring: 25 lamps over 270° (7 o'clock to 5 o'clock), lit up to the level. */
export const LEDS = 25;
/** Gives the angle of lamp `i`, in degrees. */
const ledAngle = (i: number) => -135 + (270 * i) / (LEDS - 1);
/** Gives the point "x,y" at radius `r` and angle `deg` (0 = up). */
const pt = (r: number, deg: number) => {
  const a = ((deg - 90) * Math.PI) / 180;
  return `${(r * Math.cos(a)).toFixed(2)},${(r * Math.sin(a)).toFixed(2)}`;
};
/** Gives the path of a knurled rim: `ribs` grooves around a wheel of radius `r`. */
const knurl = (r: number, depth: number, ribs: number) => {
  let d = '';
  for (let i = 0; i <= ribs * 8; i++) {
    const t = (i / (ribs * 8)) * Math.PI * 2;
    const rr = r - depth * (0.5 - 0.5 * Math.cos(ribs * t));
    d += `${i ? 'L' : 'M'}${(rr * Math.sin(t)).toFixed(2)} ${(-rr * Math.cos(t)).toFixed(2)}`;
  }
  return `${d}Z`;
};
/** The number of wheels drawn. Why: each wheel gets its own gradient ids. */
let wheels = 0;
/**
 * Gives the drawing of the wheel. `id` keeps the gradients of each module apart (there is one M475A for each output).
 *
 * Why: the M475As draw it. The M5200 COMPUTER (XTM LOGIC) also draws it: the same wheel turns its list of programs.
 */
export const wheelArt = (id = `wrHp${++wheels}`) => `<svg class="wr-hp-wheel-art" viewBox="-50 -50 100 100" aria-hidden="true">
  <defs><radialGradient id="${id}Face" cx="40%" cy="32%" r="80%"><stop offset="0" stop-color="#4a4f55"/><stop offset="1" stop-color="#141618"/></radialGradient>
    <radialGradient id="${id}Dimple" cx="60%" cy="65%" r="70%"><stop offset="0" stop-color="#3a3f45"/><stop offset="1" stop-color="#0b0c0d"/></radialGradient></defs>
  <g class="wr-hp-leds">${Array.from({ length: LEDS }, (_, i) => { const [x, y] = pt(45, ledAngle(i)).split(','); return `<circle cx="${x}" cy="${y}" r="2.1"/>`; }).join('')}</g>
  <circle r="39" fill="#0b0c0d"/>
  <g class="wr-hp-rotor">
    <path d="${knurl(38, 2.2, 48)}" fill="#2b2f33" stroke="#0b0c0d" stroke-width="0.4"/>
    <circle r="33" fill="url(#${id}Face)" stroke="#5a6067" stroke-width="0.6"/>
    ${Array.from({ length: 12 }, (_, i) => `<line x1="0" y1="-31" x2="0" y2="-28" transform="rotate(${i * 30})" stroke="#7d848b" stroke-width="0.8"/>`).join('')}
    <circle cx="0" cy="-19" r="7.5" fill="url(#${id}Dimple)" stroke="#5a6067" stroke-width="0.5"/>
  </g>
</svg>`;
