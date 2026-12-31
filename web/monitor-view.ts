/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The MONITORING rack: what the user listens on.
 *
 * Why: the user asked for it (user, 2026-12-03: after Loudness, before Routing). src/app.ts builds it.
 *
 * - M475A × n: the M475A of the Cue/HP headphones, then one for each hardware output of the Tap (the Speakers, the
 *   loopback card, each sound card plugged in later): M475aBank.
 * - The control room: HEAR 1 to 4, loudspeakers A and B and the listening checks: RoomModule.
 * - Bluetooth: the devices around the Tap and the keys of the radio: BluetoothView.
 * - M431 McCURDY AMP-400 and M432 McCURDY AMP-100M: monitor amplifiers that play a flow on this computer
 *   (mccurdy-amplifiers.ts, loaded with import() after the bay is drawn, so their faces stay out of this chunk).
 *
 * The INPUT keys of the Speakers and of Cue/HP are the router's inputs. The host gives their `RouterLink`s
 * (WebRouter.monitorLinks()).
 */

import { M475aBank } from './m475a-bank';
import { BluetoothView } from './bluetooth-view';
import { RoomModule } from './room-module';
import type { RouterLink } from './headphones-module';
import { tapBase } from '../../src/core/tap-base';

/** The options of the rack: the Tap's address and the router's links for the Speakers and Cue/HP. */
export interface MonitorOptions {
  daemonUrl?: string;
  links?: { speakers?: RouterLink; cue?: RouterLink };
}

/** The MONITORING rack view. Why: src/app.ts mounts it. */
export class MonitorView {
  constructor(private element: HTMLElement, private options: MonitorOptions = {}) {}

  /** Draws the bay and puts the M475A bank and the Bluetooth modules in it. */
  build(): this {
    this.element.innerHTML = `<div class="wbs-bay mon-bay"><i class="mon-end" hidden></i></div>`;
    const bay = this.element.querySelector<HTMLElement>('.mon-bay')!;
    const end = bay.querySelector<HTMLElement>('.mon-end')!;
    const daemonUrl = (this.options.daemonUrl ?? tapBase()).replace(/\/$/, '');
    new M475aBank(bay, end, daemonUrl, this.options.links ?? {}).mount();
    // The control room stands after the M475As (XTM (Ward-Beck XTM console) issue 436): HEAR 1 to 4, loudspeakers A and B, the checks.
    const room = document.createElement('section');
    room.className = 'wbs-mod wr-hp-mod wr-room-mod';
    room.setAttribute('aria-label', 'Control room');
    bay.insertBefore(room, end.nextSibling); // the bank puts each M475A before `end`, so the room stays after them
    new RoomModule(room, daemonUrl, this.options.links?.speakers ?? null).mount();
    new BluetoothView(bay).build();
    void import('./mccurdy-amplifiers').then((amplifiers) => amplifiers.mountMcCurdyAmplifiers(bay));
    return this;
  }
}
