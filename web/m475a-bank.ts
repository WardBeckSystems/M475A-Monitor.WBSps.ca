/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The M475As in the bay: the one of the Cue/HP headphones, then one for each hardware output of the Tap (GET
 * /api/headphones `outputs`: the speakers, the loopback card, and each sound card plugged in later). Each has its own
 * input, level, MUTE, MONO and CEILING.
 *
 * Why: outputs come and go. A module comes when its output appears and goes when the output goes. Each module is
 * the same HeadphonesModule. The Cue/HP M475A and the M475A of the Speakers (the output that hardware output 1 reaches) take the
 * router's inputs as their INPUT keys (`links`). The others keep the Tap's buses. monitor-view.ts uses it.
 */

import { HeadphonesModule, hpStatus, outputName, isSpeakers, type RouterLink } from './headphones-module';
import { shownEvery } from '../../src/modules/visible-loop';
import { boardSource } from '../../src/modules/board-parts';
import { consoleListenExtra } from './console-listen';
import { joinExtras, soloAssignExtra } from './solo-assign';

/** The bank of M475As. Why: monitor-view.ts builds one in the bay. */
export class M475aBank {
  private stopTimer: () => void = () => {};
  private key = '';
  private modules = new Map<string, HeadphonesModule>();

  /** `host`: the bay. The modules stand in it just before `before` (the hardware output module). */
  constructor(private host: HTMLElement, private before: HTMLElement | null, private daemonUrl: string,
    private links: { speakers?: RouterLink; cue?: RouterLink } = {}) {}

  /** Adds the Cue/HP M475A and starts the sync every 2 seconds (while on screen). */
  mount(): this {
    // The circuit board of each M475A has its SOLO ASSIGN (XTM (Ward-Beck XTM console) issue 452). The board of the Cue/HP module also has the
    // console's PFL place and SOLO mode.
    boardSource({
      root: this.host,
      of: (moduleElement) => {
        const sink = moduleElement.dataset.hpSink;
        if (sink === undefined) return null;
        return { model: 'M475A', open: async () => joinExtras(sink === '' ? [consoleListenExtra(this.daemonUrl), soloAssignExtra(this.daemonUrl, sink)] : [soloAssignExtra(this.daemonUrl, sink)]) };
      },
    });
    this.add('');
    this.modules.get('')?.setLink(this.links.cue ?? null);
    this.stopTimer();
    void this.sync();
    this.stopTimer = shownEvery(this.host, 2000, () => void this.sync()); // Lazy: only while on screen.
    return this;
  }

  /** Adds the M475A of `sink` ("": Cue/HP) to the bay. */
  private add(sink: string): HTMLElement {
    const element = document.createElement('section');
    element.className = 'wbs-mod wr-hp-mod';
    element.dataset.hpSink = sink;
    element.setAttribute('aria-label', sink ? `Hardware output ${sink}` : 'Headphones');
    this.host.insertBefore(element, this.before);
    this.modules.set(sink, new HeadphonesModule(element, this.daemonUrl, sink).mount());
    return element;
  }

  /** Keeps one module for each output that the Tap lists, in its order. It removes the modules of outputs that are gone. */
  private async sync(): Promise<void> {
    const status = await hpStatus(this.daemonUrl);
    if (!status) return; // The Tap is away: keep the modules (they dim themselves).
    const outputs = status.outputs ?? [];
    const sinks = outputs.map((output) => output.sink);
    const key = outputs.map((output) => `${output.sink}\t${outputName(output)}`).join('\n');
    if (key === this.key) return;
    this.key = key;
    const have = new Map<string, HTMLElement>();
    this.host.querySelectorAll<HTMLElement>(':scope > .wr-hp-mod[data-hp-sink]').forEach((element) => {
      if (element.dataset.hpSink) have.set(element.dataset.hpSink, element);
    });
    for (const [sink, element] of have) if (!sinks.includes(sink)) { element.remove(); this.modules.get(sink)?.setLink(null); this.modules.delete(sink); }
    for (const output of outputs) {
      const element = have.get(output.sink) ?? this.add(output.sink);
      this.host.insertBefore(element, this.before); // Keep the Tap's order.
      // The speakers (the output that hardware output 1 reaches) choose from the router's inputs.
      this.modules.get(output.sink)?.setLink(isSpeakers(output) ? this.links.speakers ?? null : null);
    }
  }
}
