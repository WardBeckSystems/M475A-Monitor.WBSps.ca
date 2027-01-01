/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The console's listen settings on the Cue/HP monitor module: where PFL (pre-fader listen) takes each strip, and the mode
 * of SOLO. Both stand on the module's circuit board (the user, 2026-12-31: "it needs to be a part of a circuit in the
 * setting of the monitor module"), as the signal path of a strip with the four PFL places on it.
 *
 * Why a separate file: the settings are the console's (GET and POST /api/faders), not the M475A's own (/api/headphones).
 * A key lights only from the TAP's reply. A TAP without the listen busses gets dead keys that say so.
 *
 * SOLO IN PLACE on while a show is ON AIR takes two presses: the first arms the key and says PRESS AGAIN (XTM (Ward-Beck
 * XTM console) issue 400, src/core/two-presses.ts). MONITOR ONLY, and the PFL places, always take one press.
 */

import './console-listen.css';
import { boardChanged, type Extra } from '../../src/modules/board-parts';
import { mayAct } from '../../src/core/two-presses';
import { clearKeyName, listenKeysLit } from '../../src/modules/listen-keys';

/** The part of the GET /api/faders reply that this file reads. */
export interface ConsoleListen {
  online: boolean;
  /** Where PFL takes each strip ('' : the TAP has no PFL bus). */
  point: string;
  /** Solo in place is on (null: the TAP has no SOLO mode, or there is no TAP). */
  inPlace: boolean | null;
  /** A SOLO, PFL or AFL key is in on some channel (null: the TAP has no SOLO CLEAR, or there is no TAP). */
  anyKey: boolean | null;
  /** The name of SOLO CLEAR with what is on: `SOLO CLEAR: PFL 3, 7; SOLO 12` ('' : no TAP). */
  clearName: string;
}

const NO_TAP: ConsoleListen = { online: false, point: '', inPlace: null, anyKey: null, clearName: '' };
/** The last reply for each TAP address, with its time. Why: the face and the board share one request. */
const polls = new Map<string, { time: number; reply: Promise<ConsoleListen> }>();

/** Gives the name of SOLO CLEAR from a GET /api/faders reply: which SOLO, PFL and AFL keys are on. */
function clearName(faders: { channels?: unknown; solo_in_place?: unknown }): string {
  const channels = Array.isArray(faders.channels) ? faders.channels : [];
  return clearKeyName('SOLO CLEAR', listenKeysLit({ channels }), faders.solo_in_place === true);
}

/** Gives the console's listen settings. Calls within 1.5 seconds share one request. */
export function consoleListen(daemonUrl: string): Promise<ConsoleListen> {
  const cached = polls.get(daemonUrl);
  if (cached && Date.now() - cached.time < 1500) return cached.reply;
  const reply = fetch(`${daemonUrl}/api/faders`, { cache: 'no-store' })
    .then((response) => (response.ok ? response.json() : null))
    .then((faders): ConsoleListen => (faders ? { online: true, point: String(faders.pfl_point ?? ''), inPlace: typeof faders.solo_in_place === 'boolean' ? faders.solo_in_place : null, anyKey: typeof faders.listen_clear === 'boolean' ? faders.listen_clear : null, clearName: clearName(faders) } : NO_TAP))
    .catch(() => NO_TAP);
  polls.set(daemonUrl, { time: Date.now(), reply });
  return reply;
}

/** SOLO CLEAR: puts every SOLO, PFL and AFL key of the console out. Rejects, with the reason, when the TAP did not take it. */
export async function clearListenKeys(daemonUrl: string): Promise<void> {
  const response = await fetch(`${daemonUrl}/api/faders`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ listen_clear: true }), signal: AbortSignal.timeout(3000) })
    .catch(() => { throw new Error('TAP did not answer'); });
  polls.delete(daemonUrl);
  if (!response.ok) throw new Error(`the TAP answered ${response.status}`);
}

/** The four places of PFL: wire name and printed name. */
const POINTS: Record<string, string> = { input: 'INPUT', pre_eq: 'PRE EQ', post_eq: 'POST EQ', pre_fader: 'PRE FADER' };

/** Gives the drawing of the strip's signal path with the four PFL places and the two SOLO modes. */
function drawing(state: ConsoleListen): string {
  const why = !state.online ? 'NO TAP' : !state.point ? 'THIS AUDIO TAP HAS NO PFL / AFL BUSSES' : '';
  const block = (name: string, inside = '') => `<span class="cl-block${inside ? ' cl-insert' : ''}">${name}${inside ? `<small>${inside}</small>` : ''}</span>`;
  const tap = (point: string) => `<button type="button" class="cl-tap" data-cl-point="${point}" aria-pressed="${state.point === point}"${why ? ' disabled' : ''} title="PFL takes each strip here">PFL<br>${POINTS[point]}</button>`;
  const mode = (inPlace: boolean, name: string, title: string) => `<button type="button" class="cl-mode${inPlace ? ' cl-in-place' : ''}" data-cl-solo="${inPlace}" aria-pressed="${state.inPlace === inPlace}"${state.inPlace === null ? ' disabled' : ''} title="${title}">${name}</button>`;
  return `<div class="cl-path" role="group" aria-label="Where PFL takes each strip">
      ${block('INPUT')}${tap('input')}${block('PRE EQ', 'insert · dynamics')}${tap('pre_eq')}${block('EQ')}${block('WIDTH')}${tap('post_eq')}${block('POST EQ', 'insert · dynamics')}${tap('pre_fader')}${block('FADER')}<span class="cl-afl">AFL</span>${block('POST FADER', 'insert · dynamics')}${block('SEND · ROUTING')}
    </div>
    ${why ? `<p class="cl-why" role="status">${why}</p>` : '<p class="cl-note">One PFL place for the whole console. A block that a strip does not have yet passes the signal unchanged.</p>'}
    <div class="cl-solo" role="group" aria-label="What SOLO does">
      <b>SOLO</b>${mode(false, 'MONITOR ONLY', 'SOLO feeds the monitor (the AFL bus): the masters and subs do not change')}${mode(true, 'SOLO IN PLACE', 'SOLO mutes every other channel on the masters and subs, but not the SOLO SAFE ones')}
    </div>
    ${state.inPlace ? '<p class="cl-warning" role="status">SOLO IN PLACE IS ON: SOLO CHANGES THE PROGRAMME</p>' : ''}`;
}

/** Gives what the Cue/HP module adds to its circuit board. */
export function consoleListenExtra(daemonUrl: string): Extra {
  let state = NO_TAP, drawn = '', asked = 0;
  const look = async (): Promise<void> => {
    asked = Date.now();
    state = await consoleListen(daemonUrl);
    const next = drawing(state);
    if (next !== drawn) { drawn = next; boardChanged(); }
  };
  const send = (body: Record<string, unknown>): void => {
    void fetch(`${daemonUrl}/api/faders`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) })
      .catch(() => {}).then(() => { polls.delete(daemonUrl); return look(); });
  };
  void look();
  return {
    parts: () => ({ circuit: drawing(state) }),
    wire: (root) => root.addEventListener('click', (clickEvent) => {
      const button = (clickEvent.target as HTMLElement).closest<HTMLButtonElement>('[data-cl-point], [data-cl-solo]');
      if (!button || button.disabled) return;
      // solo in place cuts the other strips from the masters: the second press, only for turning it on
      const turnsOn = button.dataset.clSolo === 'true' && state.inPlace !== true;
      if (turnsOn && !mayAct({ row: 'solo_mode', target: 'faders/solo_in_place', root, selector: '[data-cl-solo="true"]', words: 'SOLO IN PLACE ON', event: clickEvent })) return;
      send(button.dataset.clPoint ? { pfl_point: button.dataset.clPoint } : { solo_in_place: button.dataset.clSolo === 'true' });
    }),
    paint: () => { if (Date.now() - asked > 2000) void look(); },
  };
}
