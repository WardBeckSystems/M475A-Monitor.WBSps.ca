/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The M475As in the bay: the one of the Cue/HP headphones, then one for each hardware output of the Tap (GET
 * /api/headphones `outputs`: the speakers, the loopback card, and each sound card plugged in later). Each has its own
 * input, level, MUTE, MONO and CEILING.
 *
 * Why: outputs come and go. A module comes when its output appears and goes when the output goes. Each module is
 * the same HeadphonesModule. The Cue/HP M475A and the M475A of the Speakers (the output that HW 1 reaches) take the
 * router's inputs as their INPUT keys (`links`). The others keep the Tap's buses. monitor-view.ts uses it.
 */

import { HeadphonesModule, hpStatus, outputName, type RouterLink } from './headphones-module';
import { shownEvery } from '../../src/modules/visible-loop';

/** The bank of M475As. Why: monitor-view.ts builds one in the bay. */
export class M475aBank {
  private stopTimer: () => void = () => {};
  private key = '';
  private mods = new Map<string, HeadphonesModule>();

  /** `host`: the bay. The modules stand in it just before `before` (the HW OUT module). */
  constructor(private host: HTMLElement, private before: HTMLElement | null, private daemonUrl: string,
    private links: { speakers?: RouterLink; cue?: RouterLink } = {}) {}

  /** Adds the Cue/HP M475A and starts the sync each 2 s (while on screen). */
  mount(): this {
    this.add('');
    this.mods.get('')?.setLink(this.links.cue ?? null);
    this.stopTimer();
    void this.sync();
    this.stopTimer = shownEvery(this.host, 2000, () => void this.sync()); // Lazy: only while on screen.
    return this;
  }

  /** Adds the M475A of `sink` ("": Cue/HP) to the bay. */
  private add(sink: string): HTMLElement {
    const el = document.createElement('section');
    el.className = 'wbs-mod wr-hp-mod';
    el.dataset.hpSink = sink;
    el.setAttribute('aria-label', sink ? `Hardware output ${sink}` : 'Headphones');
    this.host.insertBefore(el, this.before);
    this.mods.set(sink, new HeadphonesModule(el, this.daemonUrl, sink).mount());
    return el;
  }

  /** Keeps one module for each output that the Tap lists, in its order. It removes the modules of outputs that are gone. */
  private async sync(): Promise<void> {
    const st = await hpStatus(this.daemonUrl);
    if (!st) return; // The Tap is away: keep the modules (they dim themselves).
    const outs = st.outputs ?? [];
    const sinks = outs.map((o) => o.sink);
    const key = outs.map((o) => `${o.sink}\t${outputName(o)}`).join('\n');
    if (key === this.key) return;
    this.key = key;
    const have = new Map<string, HTMLElement>();
    this.host.querySelectorAll<HTMLElement>(':scope > .wr-hp-mod[data-hp-sink]').forEach((el) => {
      if (el.dataset.hpSink) have.set(el.dataset.hpSink, el);
    });
    for (const [sink, el] of have) if (!sinks.includes(sink)) { el.remove(); this.mods.get(sink)?.setLink(null); this.mods.delete(sink); }
    for (const o of outs) {
      const el = have.get(o.sink) ?? this.add(o.sink);
      this.host.insertBefore(el, this.before); // Keep the Tap's order.
      // The speakers (the output that HW 1 reaches) choose from the router's inputs.
      this.mods.get(o.sink)?.setLink(outputName(o) === 'Speakers' ? this.links.speakers ?? null : null);
    }
  }
}
