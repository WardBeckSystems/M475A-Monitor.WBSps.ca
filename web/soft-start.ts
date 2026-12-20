/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The Soft start check box in Settings → MONITOR OVERLOAD PROTECTION: the Tap's `soft_start`.
 *
 * Why a separate file: the check box lives in Settings, not on an M475A. src/app.ts calls `bindSoftStart` through
 * index.ts (re-exported by headphones-module.ts).
 */

import { registerApiHover } from '../../src/app/api-hover';
import { shownEvery } from '../../src/modules/visible-loop';
import { tapBase } from '../../src/core/tap-base';

/**
 * Connects the Soft start check box to the Tap's `soft_start`: each M475A fades up from −40 decibels. The box follows the
 * Tap. A click sets it.
 *
 * Why: the user asked for a check box (user, 2026-12-04: "I love the soft recovery … be sure that is a check box").
 */
export function bindSoftStart(box: HTMLInputElement | null): void {
  if (!box) return;
  const API = `${tapBase()}/api/headphones`;
  let touched = 0;
  const read = () => {
    if (document.hidden || Date.now() - touched < 2000) return;
    fetch(API, { cache: 'no-store' }).then((response) => (response.ok ? response.json() : null)).then((status) => {
      box.disabled = !status;
      if (status && typeof status.soft_start === 'boolean') box.checked = status.soft_start;
    }).catch(() => { box.disabled = true; });
  };
  box.addEventListener('change', () => {
    touched = Date.now();
    void fetch(API, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ soft_start: box.checked }) }).catch(() => {});
  });
  read();
  shownEvery(box, 5000, read); // Lazy: only while the box is on screen (Settings).
  registerApiHover((element) => (element !== box && element !== box.closest('label') ? null : {
    module: 'MONITOR OVERLOAD PROTECTION', does: 'Soft start: every M475A fades up from -40 dB',
    control: 'Soft start', value: box.checked ? 'on' : 'off', range: 'soft_start: true | false',
    method: 'POST', path: '/api/headphones', body: { soft_start: !box.checked }, read: '/api/headphones → soft_start',
  }));
}
