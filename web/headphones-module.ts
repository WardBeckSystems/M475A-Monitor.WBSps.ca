/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The headphones, an M475A stereo monitor module in the Monitoring rack: the input selector
 * (five interlocked keys: what the headphones hear), the headphones the TAP found (Bluetooth, the wired
 * jack) lit while it feeds them, the level wheel, MUTE and MONO, and the CEILING the TAP's limiter never
 * lets them pass. The TAP does the work (apps/hardware/src/headphones.rs, /api/headphones): it follows
 * the headphones, fades every new pair in from -40 dB, cuts the feed the moment they go (never onto the
 * speakers) and limits at the ceiling. Markup follows the WBS module contract (XTM docs/MODULE-CONTRACT.md).
 *
 * The same module, given a `sink`, is that hardware output's own M475A (the TAP's `outputs` in
 * /api/headphones): no HEADPHONES list, its INPUT starts off; its OFF row (last, never lit) takes it off.
 * M475aBank (m475a-bank.ts) stands one in the bay for every hardware output the TAP has.
 */

interface HpState {
  level: number; ceiling_db: number; mute: boolean; mono: boolean; dim?: boolean; source: string; peak_db: number;
  /** what its source carries, every channel (dBFS peak): six from the TAP's 5.1 points, folded to stereo at the output */
  source_db?: number[];
  sources: { bus: string; label: string }[];
  headphones: { sink: string; label: string; kind: 'bluetooth' | 'wired'; feeding: boolean; ramping: boolean }[];
  /** every other hardware output's M475A (the TAP's `outputs`) */
  outputs?: HwOutState[];
  /** this module's designation (white strip) */
  name?: string;
}
export interface HwOutState {
  sink: string; label: string; card: string; card_name: string; level: number; ceiling_db: number; source: string;
  mute: boolean; mono: boolean; dim?: boolean; hears: string[]; feeding: boolean; ramping: boolean; peak_db: number;
  source_db?: number[];
}

/** The channel names a bar per channel takes (5.1: SMPTE / ITU order). */
const CH_NAMES: Record<number, string[]> = { 1: ['M'], 2: ['L', 'R'], 6: ['L', 'R', 'C', 'LFE', 'Ls', 'Rs'] };

/** "GP104 High Definition Audio Controller Digital Stereo (HDMI 2)" → "HDMI 2"; the output that HW 1 reaches is the Speakers. */
export const outputName = (o: HwOutState): string =>
  o.hears.includes('wbs_hw1') || o.source === 'wbs_hw1' ? 'Speakers' : o.label.match(/\(([^)]+)\)\s*$/)?.[1] ?? (o.card_name || o.label || o.sink);

// The router's side of an M475A is the router's to define (WebRouter src/types.ts)
import type { RouterLink } from '../../WebRouter/src';
import { registerApiHover, type ApiTarget } from '../../src/app/api-hover';
import { shownEvery } from '../../src/modules/visible-loop';
import { type StepOpt } from '../../src/views/xtm/lib/dot-step';
import { dotName, setDotName, setDotAlarm, clearDotAlarm } from '../../src/views/xtm/lib/dot-name';
export type { RouterLink };

/** One GET /api/headphones shared by every M475A in the bay (and the bank), at most one a second. */
const polls = new Map<string, { t: number; p: Promise<HpState | null> }>();
export function hpStatus(daemonUrl: string): Promise<HpState | null> {
  const c = polls.get(daemonUrl);
  if (c && Date.now() - c.t < 800) return c.p;
  const p = fetch(`${daemonUrl}/api/headphones`, { cache: 'no-store' }).then((r) => (r.ok ? r.json() : null)).catch(() => null);
  polls.set(daemonUrl, { t: Date.now(), p });
  return p;
}

const SOURCES: [string, string][] = [['wbs_hw2', 'Cue/HP'], ['wbs_hw1', 'Speakers'], ['wbs_input_bus', 'To Tap'], ['wbs_meter_tap', 'Meter'], ['wbs_test_point', 'Test point']];
/** Short keys (the engraving says dBFS once) */
const CEILINGS: [number, string][] = [[-6, '-6'], [-12, '-12'], [-18, '-18'], [-24, '-24']];
const esc = (v: unknown) => String(v ?? '').replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]!));
/** A headphone, drawn: Bluetooth gets the rune beside it. */
const ICON = (kind: string) => `<svg viewBox="0 0 34 14" aria-hidden="true"><path d="M3 11V8a6 6 0 0 1 12 0v3" fill="none" stroke="currentColor" stroke-width="1.6"/><rect x="2" y="8.5" width="3" height="5" rx="1" fill="currentColor"/><rect x="13" y="8.5" width="3" height="5" rx="1" fill="currentColor"/>${kind === 'bluetooth'
  ? '<path d="M22 4l6 5-3 2.5V1.5l3 2.5-6 5" fill="none" stroke="currentColor" stroke-width="1.4"/>' : '<path d="M20 11h8M28 9v4" stroke="currentColor" stroke-width="1.6"/>'}</svg>`;

/** The level wheel, like the Renaissance console's monitor wheel: endless, ten turns from silence to full,
 *  faster the faster it is spun. */
const TURNS = 10;
/** Speed (turns a second, smoothed) → how far a turn goes: up to a turn a second exactly ten turns end to
 *  end (user: "ten turns = full range"; slow hands make slow changes), faster flicks up to eight times. */
const accel = (speed: number) => Math.min(8, Math.max(1, speed * speed));
/** The LED ring: 25 lamps over 270° (7 o'clock to 5 o'clock), lit up to the level. */
const LEDS = 25;
const ledAngle = (i: number) => -135 + (270 * i) / (LEDS - 1);
const pt = (r: number, deg: number) => {
  const a = ((deg - 90) * Math.PI) / 180;
  return `${(r * Math.cos(a)).toFixed(2)},${(r * Math.sin(a)).toFixed(2)}`;
};
/** A knurled rim: `ribs` grooves round a wheel of radius r. */
const knurl = (r: number, depth: number, ribs: number) => {
  let d = '';
  for (let i = 0; i <= ribs * 8; i++) {
    const t = (i / (ribs * 8)) * Math.PI * 2;
    const rr = r - depth * (0.5 - 0.5 * Math.cos(ribs * t));
    d += `${i ? 'L' : 'M'}${(rr * Math.sin(t)).toFixed(2)} ${(-rr * Math.cos(t)).toFixed(2)}`;
  }
  return `${d}Z`;
};
/** The wheel's drawing; `id` keeps each module's gradients its own (there is an M475A per output). Also the M5200
 *  COMPUTER's (XTM LOGIC): the same wheel turns its list of programs. */
let wheels = 0;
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

export class HeadphonesModule {
  private st: HpState | null = null;
  private stopTimer: () => void = () => {};
  private turnedAt = 0;
  private pending: Record<string, unknown> | null = null;
  private busy = false;
  /** on-air keys waiting for the TAP's answer (data-hp-key / -ceil / -src / 'input'), lit only once it answers */
  private waiting = new Set<string>();
  /** the last key the TAP did not take: a dot alarm on the name screen (the message its tooltip) */
  private alarm = '';
  private alarmAt = 0;
  /** The wheel's own angle (degrees): it turns with the hand, the level follows at the wheel's rate */
  private spin = 0;
  private level = -1; // not painted yet

  /** the router's inputs on this M475A (Speakers, Cue/HP), else the TAP's buses */
  private link: RouterLink | null = null;
  /** the TAP's own mute on this output (it plays the router's bus to the device itself) */
  private tapMute = false;
  private unlink: (() => void) | null = null;

  /** `sink`: a hardware output's own M475A; none: the Cue/HP headphones */
  constructor(private el: HTMLElement, private daemonUrl: string, private sink = '') {}

  /** Every M475A on the page, for the one API card resolver (src/app/api-hover.ts) */
  private static live = new Set<HeadphonesModule>();
  private static hovering = false;
  private static hover(): void {
    if (HeadphonesModule.hovering) return;
    HeadphonesModule.hovering = true;
    registerApiHover((el) => {
      for (const m of HeadphonesModule.live) {
        if (!m.el.isConnected) { HeadphonesModule.live.delete(m); continue; } // taken out of the bay: its timer has stopped too
        const t = m.apiOf(el);
        if (t) return t;
      }
      return null;
    });
  }

  /** What an M475A control is on the Audio Tap, for the card a resting pointer opens. */
  private apiOf(el: Element): ApiTarget | null {
    if (!this.el.contains(el)) return null;
    const s = this.st;
    const out = this.sink ? s?.name || this.sink : 'Cue/HP';
    const module = `M475A ${out}`;
    const does = this.sink
      ? `The hardware output ${this.sink}'s monitor module: its input, level, MUTE, MONO and the CEILING its limiter never passes`
      : 'The Cue/HP headphones: what they hear, their level, MUTE, MONO and the CEILING the TAP\'s limiter never lets them pass';
    const read = (f: string) => `/api/headphones → ${this.sink ? `outputs[sink="${this.sink}"].${f}` : f}`;
    const post = (control: string, value: string, range: string, body: Record<string, unknown>, f: string): ApiTarget =>
      ({ module, does, control, value, range, method: 'POST', path: '/api/headphones', body: this.sink ? { ...body, sink: this.sink } : body, read: read(f) });
    const onOff = (v: boolean | undefined) => (v ? 'on' : 'off');
    const h = el as HTMLElement;
    const d = h.dataset ?? {};
    if (d.hpSrc !== undefined) {
      const label = SOURCES.find(([b]) => b === s?.source)?.[1] ?? (s?.source || 'off');
      return post(`INPUT ${SOURCES.find(([b]) => b === d.hpSrc)?.[1] ?? (d.hpSrc || 'off')}`, label, `source: ${SOURCES.map(([b]) => b).join(' | ')}${this.sink ? ' | "" (off)' : ''}`,
        { source: d.hpSrc }, 'source');
    }
    if (d.hpRow !== undefined && this.link) {
      const row = +d.hpRow;
      const label = this.link.inputs().find((i) => i.row === row)?.label ?? `row ${row}`;
      const on = this.link.selected() === row;
      return { module, does, control: `INPUT ${label}`, value: on ? 'on' : 'off', range: 'one input at a time; the OFF row: none',
        method: 'LOCAL', path: `the router's crosspoint ${label} → ${this.sink ? 'Speakers' : 'Cue/HP'}${this.sink ? '' : ' (and POST /api/headphones {"source":"wbs_hw2"}: the headphones hear the Cue/HP bus)'}`,
        js: `xtmWebRouter.toggleCrosspoint(${row}, ${this.sink ? 4 : 5})` };
    }
    if (d.hpKey === 'mute') {
      const both = !!(this.link?.setMute && this.link.muted);
      return post('MUTE', onOff(s?.mute), both ? 'true | false (the router\'s Speakers mute in the page follows the key too)' : 'true | false', { mute: !s?.mute }, 'mute');
    }
    if (d.hpKey === 'dim') return post('DIM', onOff(s?.dim), 'true | false: the level 20 dB down', { dim: !s?.dim }, 'dim');
    if (d.hpKey === 'mono') return post('MONO', onOff(s?.mono), 'true | false: L + R in both ears', { mono: !s?.mono }, 'mono');
    if (d.hpCeil !== undefined) {
      return post(`CEILING ${d.hpCeil}`, s ? `${s.ceiling_db} dBFS` : '', 'ceiling_db: -24 … 0 dBFS (keys -6 -12 -18 -24)', { ceiling_db: +d.hpCeil }, 'ceiling_db');
    }
    if (h.matches('.wr-hp-wheel')) {
      const v = this.level < 0 ? s?.level ?? 0 : this.level;
      if (this.link?.setLevel) {
        return { module, does, control: 'LEVEL', value: `${Math.round(v * 100)} %`, range: '0 … 1, ten turns end to end; double-click: 0.5',
          method: 'LOCAL', path: 'the router\'s Speakers monitor gain (WebRouter setSpeakerLevel)', js: `xtmWebRouter.setSpeakerLevel(${Math.round(v * 1000) / 1000})` };
      }
      return post('LEVEL', `${Math.round(v * 100)} %`, 'level: 0 … 1, ten turns end to end; double-click: 0.5', { level: Math.round(v * 1000) / 1000 }, 'level');
    }
    return null;
  }

  /** Give the INPUT keys to the router (the Speakers / Cue/HP) or back to the TAP's buses (null). */
  setLink(link: RouterLink | null): this {
    if (link === this.link) return this;
    this.unlink?.();
    this.link = link;
    this.unlink = link ? link.onChange(() => this.paint()) : null;
    const grp = this.el.querySelector<HTMLElement>('.wr-hp-inputs');
    if (grp) grp.outerHTML = this.inputKeys();
    this.paint();
    return this;
  }

  /** INPUT as a list of red dot-matrix screens (no lamps, no INPUT legend: the green screen is enough; user,
   *  2026-12-06), first like the IFB's INTERRUPT ORDER (user, 2026-12-05:
   *  "need a list with selectors" … "dot matrix list like the ifb"; was a BACK / NEXT ring): every input at once,
   *  a click picks it, the one playing lit green (screen and lamp); OFF is its own row (last, never lit) and a lit row
   *  pressed again stays (product audit 2026-12-10: one slip took an output off air). Rows drawn by paint(). */
  private inputKeys(): string {
    return `<div class="wbs-mod-grp wr-hp-inputs" role="radiogroup" aria-label="${this.sink ? 'Output' : 'Headphones'} input"></div>`;
  }

  /** The ring's states: the router's inputs (row -1: none) or the TAP buses ("": off, an output only). */
  private inputOpts(): StepOpt[] {
    if (this.link) return [['-1', 'Off', 'Nothing routed here'], ...this.link.inputs().map(({ row, label }): StepOpt => [String(row), label, `${label} on ${this.sink ? 'the speakers' : 'Cue/HP'}`])];
    return [...(this.sink ? [['', 'Off', 'This output plays nothing'] as StepOpt] : []), ...SOURCES.map(([b, l]): StepOpt => [b, l, this.sink ? `This output plays ${l}` : `The headphones hear ${l}`])];
  }
  private inputAttrs(v: string): Record<string, string> { return this.link ? { 'hp-row': v } : { 'hp-src': v }; }

  /** This module's slice of the TAP's status (an output's M475A in the Cue/HP shape). */
  private view(d: HpState | null): HpState | null {
    if (!d || !this.sink) return d && { ...d, name: 'Cue/HP' };
    const o = d.outputs?.find((x) => x.sink === this.sink);
    if (!o) return null;
    const l = this.link;
    this.tapMute = o.mute;
    // MUTE is lit only while the output is silent: the router's browser path AND the TAP's own feed to it
    return { ...o, sources: d.sources, headphones: [], name: outputName(o),
      ...(l?.level && l.muted ? { level: l.level(), mute: l.muted() && o.mute } : {}) };
  }

  mount(): this {
    HeadphonesModule.hover();
    HeadphonesModule.live.add(this);
    this.el.innerHTML = `
      <div class="wbs-mod-top"><span>WBS</span><i class="wbs-screw"></i><span>M475A</span></div><div class="wbs-mod-does">${this.sink ? 'MONITOR / OUT' : 'CUE / HEADPHONES'}</div>
      <div class="wbs-mod-label wr-hp-name"></div>
      <div class="wr-chbars wr-hp-chbars" data-hp-ch title="Its source, every channel (a 5.1 source is folded to stereo at this output)"></div>
      ${this.inputKeys()}
      ${this.sink ? '' : '<div class="wbs-mod-grp" data-title="HEADPHONES"><div class="wbs-sels wr-hp-list" aria-live="polite"></div></div>'}
      <!-- MUTE · DIM · MONO over the level wheel (user, 2026-12-08: "this should be above the knob as there should be a DIM button") -->
      <!-- on-air keys: lit only once the TAP answers; no answer: unlit and a dot alarm on the name screen -->
      <div class="wbs-mod-grp wr-hp-keys"><div class="wbs-keys" style="--wbs-keys:3">
        <button type="button" class="wbs-key wr-hp-mute" data-hp-key="mute" aria-pressed="false" title="Mute ${this.sink ? 'this output' : 'the headphones'}">MUTE</button>
        <button type="button" class="wbs-key" data-hp-key="dim" aria-pressed="false" title="Dim: the level 20 dB down">DIM</button>
        <button type="button" class="wbs-key" data-hp-key="mono" aria-pressed="false" title="L + R in both ${this.sink ? 'speakers' : 'ears'}">MONO</button></div></div>
      <div class="wr-hp-wheel" role="slider" tabindex="0" aria-label="${this.sink ? 'Output' : 'Headphone'} level" aria-valuemin="0" aria-valuemax="100" aria-valuenow="50"
        title="${this.sink ? 'Output' : 'Headphone'} level: spin the wheel (ten turns end to end; spin faster for bigger steps), or scroll; double-click: half">${wheelArt()}</div>
      <div class="wbs-mod-grp" data-title="CEILING dBFS"><div class="wbs-keys" style="--wbs-keys:2" role="radiogroup" aria-label="Loudest the headphones may ever get">${CEILINGS.map(([v, l]) =>
        `<button type="button" class="wbs-key" data-hp-ceil="${v}" title="Never louder than ${l} dBFS peak${v === -12 ? ' (normal)' : ''}">${l}</button>`).join('')}</div></div>`;
    this.el.addEventListener('click', (e) => {
      const b = (e.target as HTMLElement).closest<HTMLElement>('button');
      if (!b || !this.el.contains(b)) return;
      const d = b.dataset;
      const s = this.st;
      if (d.hpRow !== undefined && this.link) {
        if (!s) return;
        const row = +d.hpRow;
        // the lit row pressed again stays (Off is its own row): one slip never takes an output off air
        if (row === this.link.selected()) return;
        this.link.select(row);
        // Cue/HP: the headphones hear the Cue/HP bus the router feeds
        if (!this.sink && s.source !== 'wbs_hw2') this.press({ source: 'wbs_hw2' }, 'input');
        this.paint();
        return;
      }
      // the keys work with the TAP away too: the press is tried, and its failure said (never lit)
      if (d.hpSrc !== undefined) { if (s?.source !== d.hpSrc) this.press({ source: d.hpSrc }, `src:${d.hpSrc}`); }
      else if (d.hpCeil) this.press({ ceiling_db: +d.hpCeil }, `ceil:${d.hpCeil}`);
      else if (d.hpKey === 'mute' || d.hpKey === 'mono' || d.hpKey === 'dim') this.press({ [d.hpKey]: !s?.[d.hpKey] }, d.hpKey);
    });
    this.bindWheel(this.el.querySelector<HTMLElement>('.wr-hp-wheel')!);
    this.stopTimer();
    this.stopTimer = shownEvery(this.el, 1000, () => void this.poll()); // lazy: only while on screen
    return this;
  }

  private async poll(): Promise<void> {
    try {
      this.st = this.view(await hpStatus(this.daemonUrl));
    } catch { this.st = null; }
    // the alarm stays while the TAP is away; answering again, it goes after 5 s (read first)
    if (this.alarm && this.st && Date.now() - this.alarmAt > 5000) this.alarm = '';
    this.paint();
  }

  /** Latest wins: one request in flight, the newest change waiting behind it. */
  private send(body: Record<string, unknown>): void {
    if (this.st) Object.assign(this.st, body);
    // The Speakers' level is the router's (its monitor gain), not the TAP's
    if (this.link?.setLevel && typeof body.level === 'number') {
      this.link.setLevel(body.level);
      const { level: _l, ...rest } = body;
      body = rest;
      if (!Object.keys(body).length) { this.paint(); return; }
    }
    this.paint();
    this.pending = { ...(this.pending ?? {}), ...body };
    if (this.busy) return;
    const go = () => {
      const b = this.pending;
      if (!b) { this.busy = false; return; }
      this.pending = null;
      this.busy = true;
      fetch(`${this.daemonUrl}/api/headphones`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(this.sink ? { ...b, sink: this.sink } : b) })
        .then((r) => (r.ok ? r.json() : null)).then((d) => { if (d && !this.pending) { this.st = this.view(d); this.paint(); } })
        .catch(() => {}).finally(go);
    };
    go();
  }

  /**
   * An on-air key (MUTE, DIM, MONO, CEILING, INPUT): it waits for the TAP (pending, aria-busy) and lights only from
   * its answer. No answer in 3 s, or a refusal: the key stays as it was and the name screen shows a dot alarm,
   * e.g. "NOT MUTED: TAP did not answer" (user rule: faults are two lines of big yellow blinking dot matrix).
   * MUTE on the Speakers also mutes the router's path in the page, once the TAP has taken it.
   */
  private press(body: Record<string, unknown>, key: string): void {
    this.waiting.add(key);
    this.paint();
    const what = typeof body.mute === 'boolean' ? (body.mute ? 'NOT MUTED' : 'STILL MUTED')
      : typeof body.dim === 'boolean' ? (body.dim ? 'NOT DIMMED' : 'STILL DIMMED')
        : typeof body.mono === 'boolean' ? (body.mono ? 'NOT MONO' : 'STILL MONO')
          : body.ceiling_db !== undefined ? 'CEILING NOT SET' : 'INPUT NOT SET';
    fetch(`${this.daemonUrl}/api/headphones`, { method: 'POST', headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(this.sink ? { ...body, sink: this.sink } : body), signal: AbortSignal.timeout(3000) })
      .catch(() => { throw new Error('TAP did not answer'); })
      .then(async (r) => {
        const d = await r.json().catch(() => null);
        if (!r.ok || !d || d.error) throw new Error(d?.error ? `the TAP said ${d.error}` : `the TAP answered ${r.status}`);
        return d as HpState;
      })
      .then((d) => {
        if (typeof body.mute === 'boolean' && this.link?.setMute && this.link.muted) this.link.setMute(body.mute);
        this.st = this.view(d);
        this.alarm = '';
      })
      .catch((err: Error) => { this.alarm = `${what}: ${err.message}`; this.alarmAt = Date.now(); })
      .finally(() => { this.waiting.delete(key); this.paint(); });
  }

  /** Spin the wheel by `turns` (hand or scroll) at `speed` turns a second: the level moves a tenth of
   *  the range a turn, times the speed's acceleration. */
  private turn(turns: number, speed: number): void {
    this.spin += turns * 360;
    const v = Math.max(0, Math.min(1, this.level + (turns / TURNS) * accel(speed)));
    this.turnedAt = Date.now();
    this.paintKnob(v);
    const sent = Math.round(v * 1000) / 1000;
    if (this.st && sent === this.st.level) return;
    this.send({ level: sent });
  }

  private bindWheel(w: HTMLElement): void {
    let drag: { id: number; cx: number; cy: number; a: number; t: number; speed: number } | null = null;
    const angle = (e: PointerEvent, d: { cx: number; cy: number }) => Math.atan2(e.clientY - d.cy, e.clientX - d.cx);
    w.addEventListener('pointerdown', (e) => {
      if (e.button !== 0) return;
      e.preventDefault();
      const r = w.getBoundingClientRect();
      const c = { cx: r.left + r.width / 2, cy: r.top + r.height / 2 };
      drag = { id: e.pointerId, ...c, a: angle(e, c), t: e.timeStamp, speed: 0 };
      w.classList.add('is-turning');
      w.focus({ preventScroll: true });
      try { w.setPointerCapture(e.pointerId); } catch { /* not capturable */ }
    });
    w.addEventListener('pointermove', (e) => {
      if (!drag || e.pointerId !== drag.id) return;
      // too near the hub the angle jumps about: wait for the hand to move out
      if (Math.hypot(e.clientX - drag.cx, e.clientY - drag.cy) < 8) return;
      const a = angle(e, drag);
      let da = a - drag.a;
      if (da > Math.PI) da -= 2 * Math.PI; else if (da < -Math.PI) da += 2 * Math.PI;
      const turns = da / (2 * Math.PI); // clockwise = up
      const dt = Math.max(1, e.timeStamp - drag.t) / 1000;
      drag.speed = 0.7 * drag.speed + 0.3 * (Math.abs(turns) / dt);
      drag.a = a;
      drag.t = e.timeStamp;
      this.turn(turns, drag.speed);
    });
    const end = (e: PointerEvent) => {
      if (!drag || e.pointerId !== drag.id) return;
      drag = null;
      w.classList.remove('is-turning');
    };
    w.addEventListener('pointerup', end);
    w.addEventListener('pointercancel', end);
    // A scroll notch is a sixteenth of a turn; quick notches spin it faster
    let wheelT = 0, wheelSpeed = 0;
    w.addEventListener('wheel', (e) => {
      e.preventDefault();
      if (!e.deltaY) return;
      const notches = Math.max(-4, Math.min(4, e.deltaMode ? e.deltaY / 3 : e.deltaY / 100));
      const turns = -notches / 16;
      const dt = Math.max(16, Math.min(1000, e.timeStamp - wheelT)) / 1000;
      wheelSpeed = e.timeStamp - wheelT > 400 ? 0 : 0.6 * wheelSpeed + 0.4 * (Math.abs(turns) / dt);
      wheelT = e.timeStamp;
      this.turn(turns, wheelSpeed);
    }, { passive: false });
    w.addEventListener('dblclick', () => { this.turnedAt = Date.now(); this.paintKnob(0.5); this.send({ level: 0.5 }); });
    w.addEventListener('keydown', (e) => {
      const step = e.shiftKey ? 0.1 : 1; // a tenth of a turn, or a whole turn (a tenth of the range)
      if (e.key === 'ArrowUp' || e.key === 'ArrowRight') this.turn(step, 0.7);
      else if (e.key === 'ArrowDown' || e.key === 'ArrowLeft') this.turn(-step, 0.7);
      else return;
      e.preventDefault();
    });
  }

  /** The wheel turned to its angle, the LED ring lit up to the level. */
  private paintKnob(v: number): void {
    this.level = v;
    const w = this.el.querySelector<HTMLElement>('.wr-hp-wheel');
    if (!w) return;
    w.querySelector('.wr-hp-rotor')?.setAttribute('transform', `rotate(${(this.spin % 360).toFixed(1)})`);
    const lit = Math.round(v * (LEDS - 1));
    w.querySelectorAll('.wr-hp-leds circle').forEach((c, i) => c.classList.toggle('lit', v > 0 && i <= lit));
    const pct = Math.round(v * 100);
    w.setAttribute('aria-valuenow', String(pct));
    w.setAttribute('aria-valuetext', `${pct}%`);
  }

  /** A bar per channel of what it monitors (peak dBFS, -60 … 0), while it feeds. */
  private paintChannels(db: number[]): void {
    const box = this.el.querySelector<HTMLElement>('[data-hp-ch]');
    if (!box) return;
    // always there (user, 2026-12-06: "the signal bar graphs should always be there"): two quiet bars when nothing feeds
    if (!db.length) db = [-120, -120];
    box.hidden = false;
    if (box.childElementCount !== db.length) {
      const names = CH_NAMES[db.length];
      box.innerHTML = db.map((_, c) => `<i title="${names?.[c] ?? `CH ${c + 1}`}"></i>`).join('');
    }
    db.forEach((v, c) => (box.children[c] as HTMLElement).style.setProperty('--h', `${Math.max(0, Math.min(100, ((v + 60) / 60) * 100)).toFixed(0)}%`));
  }

  private paint(): void {
    const s = this.st;
    this.el.classList.toggle('wr-hp-off', !s);
    const name = this.el.querySelector<HTMLElement>('.wr-hp-name');
    // a key the TAP did not take: the name screen alarms, over the name
    if (this.alarm) setDotAlarm(name, this.alarm, 8);
    else clearDotAlarm(name);
    for (const b of this.el.querySelectorAll<HTMLElement>('[data-hp-key], [data-hp-ceil], [data-hp-src]')) {
      const k = b.dataset.hpKey ?? (b.dataset.hpCeil !== undefined ? `ceil:${b.dataset.hpCeil}` : `src:${b.dataset.hpSrc}`);
      const wait = this.waiting.has(k);
      b.classList.toggle('wr-hp-wait', wait);
      if (wait) b.setAttribute('aria-busy', 'true'); else b.removeAttribute('aria-busy');
    }
    if (!s) {
      // the TAP away: nothing it does is lit (if it glows it goes)
      this.el.querySelectorAll('[data-hp-key], [data-hp-ceil]').forEach((b) => b.classList.remove('active'));
      this.el.querySelectorAll('[data-hp-key]').forEach((b) => b.setAttribute('aria-pressed', 'false'));
      // and its name screen says why, in the house words (product review S17, XTM#54); an alarm still wins
      if (!this.alarm) setDotName(name, 'NO TAP', 8, 'yellow');
      return;
    }
    // the output's name: a label, so yellow dot matrix, 8 characters (user, 2026-12-05: "should be dot matrix yellow label");
    // set whenever no alarm shows, an empty name too, so NO TAP never sticks once the TAP is back
    if (!this.alarm) setDotName(name, s.name ?? '', 8, 'yellow');
    if (this.link) {
      if (this.link.muted) {
        s.mute = this.link.muted() && this.tapMute;
        if (this.link.level && Date.now() - this.turnedAt > 1500) s.level = this.link.level();
      }
    }
    // INPUT: every input a row, the one playing green (user, 2026-12-04: "it should go from red to green")
    const ins = this.el.querySelector<HTMLElement>('.wr-hp-inputs');
    const cur = this.link ? String(this.link.selected()) : s.source ?? '';
    // an output's Off is its own row, last and never lit (if it glows it goes); a lit row pressed again stays; Cue/HP
    // always listens (MUTE silences it)
    const all = this.inputOpts();
    const opts = [...all.filter(([v]) => v !== '-1' && v !== ''), ...(this.sink ? all.filter(([v]) => v === '-1' || v === '') : [])];
    const sig = JSON.stringify([opts.map(([v, l]) => [v, l]), cur]);
    if (ins && ins.dataset.sig !== sig) {
      ins.dataset.sig = sig;
      ins.innerHTML = opts.map(([v, l, t]) => {
        const on = v === cur && v !== '-1' && v !== '';
        const attrs = Object.entries(this.inputAttrs(v)).map(([a, x]) => ` data-${a}="${esc(x)}"`).join('');
        return `<button type="button" class="wr-hp-irow${on ? ' active' : ''}"${attrs} role="radio" aria-checked="${on}" title="${esc(t ?? l)}">${dotName(l.toUpperCase(), 10, '', on ? 'green' : 'red')}</button>`;
      }).join('');
    }
    this.el.querySelectorAll<HTMLElement>('[data-hp-ceil]').forEach((b) => b.classList.toggle('active', +b.dataset.hpCeil! === s.ceiling_db));
    for (const [k, on] of [['mute', s.mute], ['mono', s.mono], ['dim', !!s.dim]] as const) {
      const b = this.el.querySelector(`[data-hp-key="${k}"]`);
      b?.classList.toggle('active', on);
      b?.setAttribute('aria-pressed', String(on));
    }
    if (Date.now() - this.turnedAt > 1500 && s.level !== this.level) {
      // turned from elsewhere: the wheel shows it spinning by as many turns
      if (this.level >= 0) this.spin += (s.level - this.level) * TURNS * 360;
      this.paintKnob(s.level);
    }
    this.paintChannels(s.source_db ?? []);
    const list = this.el.querySelector<HTMLElement>('.wr-hp-list');
    if (!list) return;
    const key = JSON.stringify(s.headphones);
    if (list.dataset.key !== key) {
      list.dataset.key = key;
      // lit = the TAP is feeding them (if it glows it goes); none = Cue/HP is silent
      list.innerHTML = s.headphones.length
        ? s.headphones.map((h) => `<div class="wbs-sel wr-hp-phone${h.feeding ? ' active' : ''}${h.ramping ? ' wr-hp-ramp' : ''}" title="${esc(h.label)} (${h.kind})${h.ramping ? ': fading in' : ''}">${ICON(h.kind)}<span>${esc(h.label)}</span></div>`).join('')
        : '<div class="wr-hp-none">none connected</div>';
    }
  }
}

/**
 * Settings → MONITOR OVERLOAD PROTECTION · Soft start (user, 2026-12-04: "I love the soft recovery … be sure that is a
 * check box"): the TAP's `soft_start`, every M475A fading up from -40 dB. The box follows the TAP; a click sets it.
 */
export function bindSoftStart(box: HTMLInputElement | null): void {
  if (!box) return;
  const API = 'http://localhost:8467/api/headphones';
  let touched = 0;
  const read = () => {
    if (document.hidden || Date.now() - touched < 2000) return;
    fetch(API, { cache: 'no-store' }).then((r) => (r.ok ? r.json() : null)).then((d) => {
      box.disabled = !d;
      if (d && typeof d.soft_start === 'boolean') box.checked = d.soft_start;
    }).catch(() => { box.disabled = true; });
  };
  box.addEventListener('change', () => {
    touched = Date.now();
    void fetch(API, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ soft_start: box.checked }) }).catch(() => {});
  });
  read();
  shownEvery(box, 5000, read); // lazy: only while the box is on screen (Settings)
  registerApiHover((el) => (el !== box && el !== box.closest('label') ? null : {
    module: 'MONITOR OVERLOAD PROTECTION', does: 'Soft start: every M475A fades up from -40 dB',
    control: 'Soft start', value: box.checked ? 'on' : 'off', range: 'soft_start: true | false',
    method: 'POST', path: '/api/headphones', body: { soft_start: !box.checked }, read: '/api/headphones → soft_start',
  }));
}
