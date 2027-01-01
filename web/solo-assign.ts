/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * SOLO ASSIGN of a monitor module (XTM (Ward-Beck XTM console) issue 452): does the module obey the solo inputs of the
 * console, PFL (pre-fader listen) and AFL (after-fader listen), and who decides.
 *
 * - OFF: the module never changes for a solo.
 * - DIRECT: the module follows the solo inputs by itself: PFL, else AFL.
 * - LOGIC: an ARMED program of LOGIC says what the module plays. With no such program the module acts as DIRECT, and
 *   the face reads `DIRECT: NO PROGRAM`.
 *
 * The three keys stand on the circuit board of each M475A. The front shows a lamp for each solo input (its trigger) and
 * the bus that is heard. A key lights only from the answer of the Tap. An older Tap gets dead keys that say so.
 *
 * Why a separate file: the board is built only when it opens. The words of the face are in solo-words.ts.
 */

import { boardChanged, type Extra } from '../../src/modules/board-parts';
import { escapeMarkup } from '../../src/core/escape-markup';

import { moduleOf, soloLine, SOLO_ASSIGNS, type SoloAssigned } from './solo-words';

/** Gives the drawing of SOLO ASSIGN for the circuit board. */
function drawing(status: SoloAssigned | null, online: boolean): string {
  const why = !online ? 'NO TAP' : !status?.solo_assign ? 'THIS AUDIO TAP HAS NO SOLO ASSIGN: UPDATE IT' : '';
  const keys = SOLO_ASSIGNS.map(([name, label, title]) => `<button type="button" class="cl-mode" data-solo-assign="${name}" aria-pressed="${status?.solo_assign === name}"${why ? ' disabled' : ''} title="${escapeMarkup(title)}">${label}</button>`).join('');
  const solo = status?.solo;
  const now = solo ? `PFL ${solo.pfl ? 'ACTIVE' : 'OFF'} · AFL ${solo.afl ? 'ACTIVE' : 'OFF'} · HEARD: ${(solo.heard ?? 'own source').toUpperCase()}${solo.control ? ` · LOGIC ASKS: ${solo.control.toUpperCase()}` : ''}` : '';
  const line = soloLine(status, true);
  return `<div class="cl-solo" role="group" aria-label="SOLO ASSIGN"><b>SOLO ASSIGN</b>${keys}</div>
    ${why ? `<p class="cl-why" role="status">${why}</p>` : `<p class="cl-note" role="status">${escapeMarkup(now)}</p>`}
    ${line ? `<p class="cl-why" role="status">${escapeMarkup(line)}</p>` : ''}`;
}

/** Gives what the M475A of `sink` ('' : Cue/HP) adds to its circuit board: the three keys of SOLO ASSIGN. */
export function soloAssignExtra(daemonUrl: string, sink: string): Extra {
  let status: SoloAssigned | null = null, online = false, drawn = '', asked = 0;
  const show = (reply: Parameters<typeof moduleOf>[0]): void => {
    online = !!reply;
    status = moduleOf(reply, sink);
    const next = drawing(status, online);
    if (next !== drawn) { drawn = next; boardChanged(); }
  };
  const look = (): Promise<void> => {
    asked = Date.now();
    return fetch(`${daemonUrl}/api/headphones`, { cache: 'no-store' }).then((response) => (response.ok ? response.json() : null)).catch(() => null).then(show);
  };
  const send = (assign: string): void => {
    void fetch(`${daemonUrl}/api/headphones`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(sink ? { sink, solo_assign: assign } : { solo_assign: assign }) })
      .catch(() => null).then(look);
  };
  void look();
  return {
    parts: () => ({ circuit: drawing(status, online) }),
    wire: (root) => root.addEventListener('click', (clickEvent) => {
      const button = (clickEvent.target as HTMLElement).closest<HTMLButtonElement>('[data-solo-assign]');
      if (button && !button.disabled) send(button.dataset.soloAssign!);
    }),
    paint: () => { if (Date.now() - asked > 2000) void look(); },
  };
}

/** Joins the additions of several files to one circuit board, in their order. */
export function joinExtras(extras: Extra[]): Extra {
  return {
    parts: () => ({ circuit: extras.map((extra) => extra.parts().circuit ?? '').join('') }),
    wire: (root) => extras.forEach((extra) => extra.wire?.(root)),
    paint: (root) => extras.forEach((extra) => extra.paint?.(root)),
  };
}
