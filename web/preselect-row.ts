/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The row of HEAR 1 to 4 and the loudspeaker keys A and B of the control room, as one part that mounts itself in any
 * host element (XTM (Ward-Beck XTM console) issue 436).
 *
 * Why: four sources must be one press away, and the change of loudspeakers too. The row is made for the meter bridge
 * (XTM issue 454), which is built later: it needs only a host element. It reads GET /api/headphones while it shows
 * and sends POST /api/headphones on a press. The room module (room-module.ts) has the same keys with their windows.
 *
 * - A HEAR key lights while the control room hears that pre-select. The lit key again: back to the input.
 * - A and B: the lit one plays. A key of a pair that is not picked is off.
 * - A key lights only from the Tap's answer. A refusal shows in the row's status line (role="alert") in the Tap's words.
 * - No control room in the Tap's answer (an older Tap, or no Tap): the keys are off.
 */
import { hpStatus, type MonitorReply } from './headphones-module';
import { monitorPost } from './control-room';
import { shownEvery } from '../../src/modules/visible-loop';
import { tapBase } from '../../src/core/tap-base';

/** The part of GET /api/headphones that the row reads. */
type RowState = Pick<MonitorReply, 'preselects' | 'control_room'>;

/**
 * Draws the row in `host` and keeps it up to date while it shows. Gives the function that takes it out again.
 *
 * `daemonUrl`: the address of the Tap (default: the Tap of the page).
 */
export function mountPreselectRow(host: HTMLElement, daemonUrl: string = tapBase().replace(/\/$/, '')): () => void {
  host.classList.add('wr-hear-row');
  host.setAttribute('role', 'group');
  host.setAttribute('aria-label', 'Control room: hear and loudspeakers');
  host.innerHTML = [1, 2, 3, 4].map((number) => `<button type="button" class="wbs-key wr-hear-key" data-hear="${number}" aria-pressed="false" disabled>HEAR ${number}</button>`).join('')
    + ['a', 'b'].map((place) => `<button type="button" class="wbs-key wr-hear-key wr-hear-loudspeaker" data-loudspeaker="${place}" aria-pressed="false" disabled>LS ${place.toUpperCase()}</button>`).join('')
    + '<span class="wr-hear-says" role="alert"></span>';
  let state: RowState | null = null;
  let waiting = '';
  let alarm = '';
  const says = host.querySelector<HTMLElement>('.wr-hear-says')!;
  const paint = (): void => {
    const room = state?.control_room;
    for (const key of host.querySelectorAll<HTMLButtonElement>('[data-hear]')) {
      const number = +key.dataset.hear!;
      const preselect = state?.preselects?.[number - 1];
      const on = !!room?.set && room.preselect === number;
      key.disabled = !room?.set || !preselect?.flow;
      key.classList.toggle('active', on);
      key.setAttribute('aria-pressed', String(on));
      key.classList.toggle('wr-hear-gone', on && !preselect?.there);
      key.title = !room ? 'No control room on this TAP' : !room.set ? 'Pick loudspeaker A on the control room module first'
        : !preselect?.flow ? `HEAR ${number} has no source` : `Hear ${preselect.label || preselect.flow}${preselect.there ? '' : ' (GONE: silence)'}${on ? '; push again for the input' : ''}`;
      if (waiting === key.dataset.hear) key.setAttribute('aria-busy', 'true'); else key.removeAttribute('aria-busy');
    }
    for (const key of host.querySelectorAll<HTMLButtonElement>('[data-loudspeaker]')) {
      const place = key.dataset.loudspeaker as 'a' | 'b';
      const on = !!room?.set && room.playing_now === place;
      key.disabled = !room?.set || !room[place];
      key.classList.toggle('active', on);
      key.setAttribute('aria-pressed', String(on));
      key.title = !room?.[place] ? `Loudspeakers ${place.toUpperCase()} are not picked` : room.there[place] ? `Play on loudspeakers ${place.toUpperCase()}` : `Loudspeakers ${place.toUpperCase()} are unplugged`;
      if (waiting === place) key.setAttribute('aria-busy', 'true'); else key.removeAttribute('aria-busy');
    }
    if (says.textContent !== alarm) says.textContent = alarm;
  };
  const press = (body: Record<string, unknown>, key: string, what: string): void => {
    waiting = key;
    paint();
    monitorPost<RowState>(daemonUrl, { control_room: body })
      .then((reply) => { state = reply; alarm = ''; })
      .catch((error: Error) => { alarm = `${what}: ${error.message}`; })
      .finally(() => { waiting = ''; paint(); });
  };
  const onClick = (clickEvent: Event): void => {
    const key = (clickEvent.target as HTMLElement).closest<HTMLButtonElement>('button');
    const room = state?.control_room;
    if (!key || !room || !host.contains(key)) return;
    if (key.dataset.hear) {
      const number = +key.dataset.hear;
      press({ preselect: room.preselect === number ? 0 : number }, key.dataset.hear, room.preselect === number ? 'STILL HEAR' : `NOT HEAR ${number}`);
    } else if (key.dataset.loudspeaker && room.playing !== key.dataset.loudspeaker) {
      press({ playing: key.dataset.loudspeaker }, key.dataset.loudspeaker, `NOT ON ${key.dataset.loudspeaker.toUpperCase()}`);
    }
  };
  host.addEventListener('click', onClick);
  const poll = async (): Promise<void> => {
    state = await hpStatus(daemonUrl);
    paint();
  };
  paint();
  const stop = shownEvery(host, 1000, () => void poll());
  return () => { stop(); host.removeEventListener('click', onClick); host.innerHTML = ''; host.classList.remove('wr-hear-row'); };
}
