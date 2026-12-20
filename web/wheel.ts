/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The level wheel of the M475A: its drawing (an LED ring and a knurled wheel) and its feel (ten turns, faster when
 * spun faster).
 *
 * Why a separate file: the wheel drawing is art that other faces reuse (the XTM's (Ward-Beck XTM console's) M5200 COMPUTER and STREAM DECK,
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
/** Gives the angle of lamp `lampIndex`, in degrees. */
const ledAngle = (lampIndex: number) => -135 + (270 * lampIndex) / (LEDS - 1);
/** Gives the point "horizontal,vertical" at `radius` and the angle `degrees` (0 = up). */
const pointAt = (radius: number, degrees: number) => {
  const radians = ((degrees - 90) * Math.PI) / 180;
  return `${(radius * Math.cos(radians)).toFixed(2)},${(radius * Math.sin(radians)).toFixed(2)}`;
};
/** Gives the path of a knurled rim: `ribs` grooves around a wheel of `radius`. */
const knurl = (radius: number, depth: number, ribs: number) => {
  let pathData = '';
  for (let stepIndex = 0; stepIndex <= ribs * 8; stepIndex++) {
    const angle = (stepIndex / (ribs * 8)) * Math.PI * 2;
    const rimRadius = radius - depth * (0.5 - 0.5 * Math.cos(ribs * angle));
    pathData += `${stepIndex ? 'L' : 'M'}${(rimRadius * Math.sin(angle)).toFixed(2)} ${(-rimRadius * Math.cos(angle)).toFixed(2)}`;
  }
  return `${pathData}Z`;
};
/**
 * Gives the worn monitor knob of the British Ward Beck theme (user, 2026-12-13: "instead of the spinny spinny knob... I
 * want this knob wear out pattern", "more dirt and grime and realism"): a grey fluted knob on a dull steel collar, the
 * paint worn through to primer and bare aluminium where fingers went round it for years, rust and grime over the
 * panel. Drawn in the 600-unit space of its source and scaled into the wheel's 100. Its knob is a .wr-hp-rotor: it
 * turns with the wheel. Hidden in every other theme (monitor.css); css/themes/wbs-uk.css shows it.
 */
const wornArt = (id: string) => `<g class="wr-hp-worn" transform="scale(0.2) translate(-288 -290)">
  <defs>
    <linearGradient id="${id}Al" x1="20%" y1="0%" x2="80%" y2="100%"><stop offset="0" stop-color="#c7c4bc"/><stop offset=".4" stop-color="#e5e3dc"/><stop offset=".7" stop-color="#b4b1a9"/><stop offset="1" stop-color="#d6d4cc"/></linearGradient>
    <linearGradient id="${id}Pr" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#7c7a74"/><stop offset=".5" stop-color="#96948c"/><stop offset="1" stop-color="#696762"/></linearGradient>
    <radialGradient id="${id}Col" cx="42%" cy="40%" r="55%"><stop offset="0" stop-color="#cfc8b6"/><stop offset=".45" stop-color="#8f8676"/><stop offset=".72" stop-color="#5a5246"/><stop offset=".88" stop-color="#a49a86"/><stop offset="1" stop-color="#3d3730"/></radialGradient>
    <radialGradient id="${id}Top" cx="40%" cy="38%" r="60%"><stop offset="0" stop-color="#8f8b83"/><stop offset=".68" stop-color="#77736b"/><stop offset=".92" stop-color="#5f5b54"/><stop offset="1" stop-color="#4d4a44"/></radialGradient>
    <radialGradient id="${id}Cap" cx="42%" cy="40%" r="58%"><stop offset="0" stop-color="#8e887d"/><stop offset=".6" stop-color="#7a7469"/><stop offset="1" stop-color="#625d54"/></radialGradient>
    <filter id="${id}Grime" x="-30%" y="-30%" width="160%" height="160%">
      <feTurbulence type="fractalNoise" baseFrequency="0.035" numOctaves="4" seed="7"/>
      <feColorMatrix values="0 0 0 0 .2  0 0 0 0 .18  0 0 0 0 .15  0 0 0 -2.2 1.25"/>
      <feComposite in2="SourceGraphic" operator="in"/>
    </filter>
    <filter id="${id}Grain" x="0" y="0" width="100%" height="100%">
      <feTurbulence type="fractalNoise" baseFrequency="0.9" numOctaves="2" seed="3"/>
      <feColorMatrix values="0 0 0 0 .1  0 0 0 0 .08  0 0 0 0 .06  0 0 0 .55 -.1"/>
      <feComposite in2="SourceGraphic" operator="in"/>
    </filter>
    <filter id="${id}Soft"><feGaussianBlur stdDeviation="1.4"/></filter>
    <radialGradient id="${id}Fade"><stop offset=".55" stop-color="#fff"/><stop offset="1" stop-color="#000"/></radialGradient>
    <mask id="${id}Edge"><circle cx="300" cy="300" r="260" fill="url(#${id}Fade)"/></mask>
  </defs>
  <g opacity=".35" stroke="#9d9b94" fill="none" stroke-linecap="round">
    <path d="M 65 110 Q 82 145 70 175" stroke-width="1.6"/><path d="M 110 75 L 155 120" stroke-width="1"/>
    <path d="M 420 140 Q 465 160 490 210" stroke-width="1.1"/><path d="M 480 340 C 470 430 410 510 310 545" stroke-width="1.4"/>
    <path d="M 130 490 Q 175 515 215 535" stroke-width="1.2"/><path d="M 380 495 L 560 488" stroke-width="2.4" stroke="#d5d2c8"/>
  </g>
  <ellipse cx="290" cy="315" rx="200" ry="210" fill="#120f0c" opacity=".35" mask="url(#${id}Edge)"/>
  <g filter="url(#${id}Soft)">
    <path d="M 164 176 C 138 205, 128 258, 134 316 C 139 362, 152 385, 166 382 C 178 379, 174 345, 169 310 C 163 262, 169 214, 184 186 C 190 175, 173 166, 164 176 Z" fill="url(#${id}Pr)" opacity=".92"/>
    <path d="M 162 194 C 145 222, 139 266, 144 314 C 148 348, 156 368, 163 366 C 170 364, 166 336, 162 308 C 157 265, 162 222, 173 198 C 176 190, 166 187, 162 194 Z" fill="url(#${id}Al)" opacity=".88"/>
    <path d="M 386 154 C 398 158, 408 168, 412 178 C 404 180, 392 170, 383 160 Z" fill="url(#${id}Pr)" opacity=".8"/>
    <path d="M 418 188 C 428 198, 434 210, 435 220 C 427 220, 420 207, 414 195 Z" fill="url(#${id}Pr)" opacity=".85"/>
    <path d="M 434 234 C 456 266, 462 325, 438 386 C 414 446, 362 496, 314 522 C 288 536, 266 526, 264 504 C 262 480, 286 456, 318 434 C 362 404, 396 364, 412 312 C 422 278, 418 248, 424 235 C 427 228, 431 229, 434 234 Z" fill="url(#${id}Pr)"/>
    <path d="M 432 246 C 450 278, 454 330, 431 384 C 408 438, 360 486, 316 510 C 295 521, 278 514, 276 497 C 274 478, 296 456, 326 435 C 368 406, 401 366, 416 316 C 425 285, 422 256, 427 246 Z" fill="#b3b0a8" opacity=".9"/>
    <path d="M 431 262 C 444 292, 444 338, 422 384 C 400 430, 356 476, 316 498 C 299 507, 287 502, 286 489 C 285 474, 305 454, 333 434 C 372 406, 404 368, 418 320 C 426 294, 425 268, 431 262 Z" fill="url(#${id}Al)"/>
  </g>
  <g stroke="#8f8c84" stroke-width=".9" fill="none" opacity=".6">
    <path d="M 429 275 C 438 315, 425 365, 395 410"/><path d="M 424 295 C 430 335, 412 385, 372 432"/>
    <path d="M 405 360 C 382 405, 342 448, 298 482"/><path d="M 158 215 C 149 255, 150 305, 158 345"/>
  </g>
  <!-- grime: grey dirt, light, thickest in the corners and the edges of the wear (user, 2026-12-13: "not so rusty") -->
  <rect x="40" y="40" width="520" height="520" fill="#000" filter="url(#${id}Grime)" opacity=".35" mask="url(#${id}Edge)"/>
  <g fill="#5a4636" opacity=".18">
    <circle cx="300" cy="455" r="9"/><circle cx="352" cy="470" r="6"/><circle cx="410" cy="420" r="7"/><circle cx="180" cy="395" r="8"/>
    <circle cx="150" cy="215" r="5"/><circle cx="440" cy="300" r="5"/><circle cx="330" cy="505" r="4"/><circle cx="270" cy="445" r="5"/>
  </g>
  <circle cx="288" cy="285" r="134" fill="#141210"/>
  <circle cx="288" cy="285" r="130" fill="url(#${id}Col)" stroke="#4f4c46" stroke-width="1.5"/>
  <circle cx="288" cy="285" r="121" fill="none" stroke="#5c5952" stroke-width="1" opacity=".65"/>
  <circle cx="288" cy="285" r="112" fill="none" stroke="#e8e5dc" stroke-width=".8" opacity=".3"/>
  <circle cx="288" cy="285" r="103" fill="none" stroke="#47443e" stroke-width="1.2" opacity=".7"/>
  <circle cx="288" cy="285" r="130" fill="#000" filter="url(#${id}Grime)" opacity=".28"/>
  <circle cx="290" cy="290" r="95" fill="#100e0c" opacity=".6"/>
  <circle cx="276" cy="264" r="88" fill="#3b3935" stroke="#262421" stroke-width="2"/>
  <g transform="translate(268 252)"><g class="wr-hp-rotor">
    <path d="M 0 -86 C 8 -86, 12 -82, 16 -81 C 21 -80, 26 -82, 31 -79 C 37 -76, 39 -71, 43 -68 C 47 -65, 53 -65, 57 -60 C 62 -55, 62 -49, 65 -45 C 68 -41, 74 -39, 77 -33 C 80 -27, 78 -22, 79 -17 C 80 -12, 85 -8, 85 0 C 85 8, 80 12, 79 17 C 78 22, 80 27, 77 33 C 74 39, 68 41, 65 45 C 62 49, 62 55, 57 60 C 53 65, 47 65, 43 68 C 39 71, 37 76, 31 79 C 26 82, 21 80, 16 81 C 12 82, 8 86, 0 86 C -8 86, -12 82, -16 81 C -21 80, -26 82, -31 79 C -37 76, -39 71, -43 68 C -47 65, -53 65, -57 60 C -62 55, -62 49, -65 45 C -68 41, -74 39, -77 33 C -80 27, -78 22, -79 17 C -80 12, -85 8, -85 0 C -85 -8, -80 -12, -79 -17 C -78 -22, -80 -27, -77 -33 C -74 -39, -68 -41, -65 -45 C -62 -49, -62 -55, -57 -60 C -53 -65, -47 -65, -43 -68 C -39 -71, -37 -76, -31 -79 C -26 -82, -21 -80, -16 -81 C -12 -82, -8 -86, 0 -86 Z" fill="url(#${id}Top)" stroke="#45423c" stroke-width="1.6"/>
    <circle r="71" fill="none" stroke="#a09c93" stroke-width="1.5" opacity=".55"/>
    <circle r="64" fill="none" stroke="#3c3a35" stroke-width="4.5"/>
    <circle r="61" fill="url(#${id}Cap)"/>
    <circle r="61" fill="#000" filter="url(#${id}Grime)" opacity=".22"/>
    <g opacity=".22" stroke="#4b4842" stroke-width="1.2"><line x1="-54" y1="-2" x2="54" y2="2"/><line x1="-2" y1="-54" x2="2" y2="54"/></g>
    <g transform="rotate(-172)"><rect x="61" y="-2.5" width="23" height="5" rx="1.2" fill="#55524c" stroke="#3d3a35" stroke-width=".8"/></g>
  </g></g>
  <rect x="40" y="40" width="520" height="520" fill="#000" filter="url(#${id}Grain)" mask="url(#${id}Edge)"/>
</g>`;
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
  <g class="wr-hp-leds">${Array.from({ length: LEDS }, (_, lampIndex) => { const [horizontal, vertical] = pointAt(45, ledAngle(lampIndex)).split(','); return `<circle cx="${horizontal}" cy="${vertical}" r="2.1"/>`; }).join('')}</g>
  <circle r="39" fill="#0b0c0d"/>
  <g class="wr-hp-rotor">
    <path d="${knurl(38, 2.2, 48)}" fill="#2b2f33" stroke="#0b0c0d" stroke-width="0.4"/>
    <circle r="33" fill="url(#${id}Face)" stroke="#5a6067" stroke-width="0.6"/>
    ${Array.from({ length: 12 }, (_, tickIndex) => `<line x1="0" y1="-31" x2="0" y2="-28" transform="rotate(${tickIndex * 30})" stroke="#7d848b" stroke-width="0.8"/>`).join('')}
    <circle cx="0" cy="-19" r="7.5" fill="url(#${id}Dimple)" stroke="#5a6067" stroke-width="0.5"/>
  </g>
  ${wornArt(id)}
</svg>`;
