/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The M475A stereo monitor module in the MONITORING rack, for the headphones and for each hardware output.
 *
 * Why: the user listens on it. This file draws one M475A and sends its keys. The Tap does the work
 * (SUB MODULE - Monitor.WBSps.ca/rust/headphones, /api/headphones): it follows the headphones, fades each new pair in from −40 decibels,
 * stops the feed when they go (never onto the speakers) and limits at the ceiling. The markup follows the WBS (Ward-Beck Systems) module
 * contract (XTM (Ward-Beck XTM console) docs/MODULE-CONTRACT.md). m475a-bank.ts and index.ts use it.
 *
 * - INPUT: the input selector (what the headphones hear).
 * - SOLO INPUTS: the console's PFL and AFL, lit while the module plays one. SOLO IN says whether it follows them. SOLO
 *   CLEAR puts every SOLO, PFL and AFL key of the console out, and is lit while one is in.
 * - HEADPHONES: the headphones that the Tap found (Bluetooth, the wired jack), lit while it feeds them.
 * - The level wheel, MUTE, DIM and MONO.
 * - DIM DEPTH: how far DIM goes, a ring of 10, 15, 20 and 30 decibels (XTM issue 437). Each M475A has its own.
 * - CEILING: the level that the Tap's limiter never lets pass.
 *
 * With a `sink`, the same module is the M475A of that hardware output (the Tap's `outputs` in /api/headphones). It
 * has no HEADPHONES list, and its INPUT starts off. Its OFF row (last, never lit) takes it off. M475aBank
 * (m475a-bank.ts) puts one in the bay for each hardware output of the Tap.
 *
 * The wheel drawing is in wheel.ts. The Soft start check box is in soft-start.ts.
 */

/** The GET /api/headphones reply, in the shape of one M475A. */
interface HpState {
  level: number; ceiling_db: number; mute: boolean; mono: boolean; dim?: boolean; source: string; peak_db: number;
  /** The depth of DIM, in decibels (−30 … −10). */
  dim_db?: number;
  /** The range that the Tap takes for `dim_db`. An older Tap has none: it cannot set the depth, so the ring is hidden. */
  dim_range?: [number, number];
  /** What its source carries, on each channel (dBFS peak): six from the Tap's 5.1 points, folded to stereo at the output. */
  source_db?: number[];
  sources: { bus: string; label: string }[];
  headphones: { sink: string; label: string; kind: 'bluetooth' | 'wired'; feeding: boolean; ramping: boolean }[];
  /** The M475A of each other hardware output (the Tap's `outputs`). */
  outputs?: HardwareOutputState[];
  /** The name of this module (white strip). */
  name?: string;
  /** The console's listen bus that this module plays in place of its source: "pfl" or "afl" (none: its source). */
  listen?: string;
  /** SOLO IN: it follows the console's PFL and AFL (none: a TAP without the key). */
  solo_in?: boolean;
  /** SOLO ASSIGN: "off", "direct" or "logic", and what the module does for a solo now (none: an older TAP; solo-assign.ts). */
  solo_assign?: string;
  solo?: SoloState;
}
/** The whole GET /api/headphones reply: Cue/HP, and what the control room faces read (XTM issue 436). An older Tap sends none of the added keys. */
export interface MonitorReply extends HpState, CheckState {
  preselects?: PreselectState[];
  control_room?: ControlRoomState;
}
/** One hardware output's M475A, as GET /api/headphones gives it (`outputs[]`). */
export interface HardwareOutputState {
  sink: string; label: string; card: string; card_name: string; level: number; ceiling_db: number; source: string;
  mute: boolean; mono: boolean; dim?: boolean; dim_db?: number; hears: string[]; feeding: boolean; ramping: boolean; peak_db: number;
  source_db?: number[];
  listen?: string;
  solo_in?: boolean;
  solo_assign?: string;
  solo?: SoloState;
  /** Its place in the control room: pair A, pair B, or none (XTM issue 436). An older Tap sends no key. */
  control_room?: 'a' | 'b' | null;
}

/** The channel names of the bars, one bar for each channel (5.1: SMPTE (Society of Motion Picture and Television Engineers) / ITU (International
 * Telecommunication Union) order). */
const CHANNEL_NAMES: Record<number, string[]> = { 1: ['M'], 2: ['L', 'R'], 6: ['L', 'R', 'C', 'LFE', 'Ls', 'Rs'] };

/**
 * Gives the short name of an output: "GP104 High Definition Audio Controller Digital Stereo (HDMI 2)" → "HDMI 2". The
 * output that hardware output 1 reaches is the Speakers. A pair of loudspeakers of the control room is LS A or LS B.
 *
 * Why: the name screen has 8 characters, and the bank finds the Speakers by this name.
 */
export const outputName = (output: HardwareOutputState): string =>
  output.control_room ? `LS ${output.control_room.toUpperCase()}`
    : isSpeakers(output) ? 'Speakers' : output.label.match(/\(([^)]+)\)\s*$/)?.[1] ?? (output.card_name || output.label || output.sink);

/**
 * Tells if an output is the Speakers: the output that hardware output 1 reaches.
 *
 * Why: the bank gives the Speakers the router's inputs. Their name can be LS A or LS B (a pair of the control room), so
 * the name alone does not say it.
 */
export const isSpeakers = (output: HardwareOutputState): boolean => output.hears.includes('wbs_hw1') || output.source === 'wbs_hw1';

// The router defines the router's side of an M475A (WebRouter src/types.ts). The face takes it through the shell.
import type { RouterLink } from '../../src/modules/router-flows';
import type { CheckState, ControlRoomState, PreselectState } from './control-room';
import { registerApiHover, type ApiTarget } from '../../src/app/api-hover';
import { shownEvery } from '../../src/modules/visible-loop';
import { type StepOption, stepHtml, paintStep, stepScreenClick } from '../../src/views/xtm/lib/dot-step';
import { dotName, setDotName, setDotAlarm, clearDotAlarm } from '../../src/views/xtm/lib/dot-name';
export type { RouterLink };
import { TURNS, accel, LEDS, wheelArt } from './wheel';
import { knobDrag, wheelTurn } from '../../src/modules/knob-drag';
import { escapeMarkup } from '../../src/core/escape-markup';
import { openBoardOf } from '../../src/modules/board-parts';
import { clearListenKeys, consoleListen, type ConsoleListen } from './console-listen';
import { busTitle, soloLine, type SoloBusName, type SoloState } from './solo-words';
export { wheelArt } from './wheel';
export { bindSoftStart } from './soft-start';

/** The last GET /api/headphones for each Tap address, with its time. */
const polls = new Map<string, { time: number; reply: Promise<MonitorReply | null> }>();
/**
 * Gives the GET /api/headphones reply (null: no Tap). Calls within 0.8 seconds share one request.
 *
 * Why: each M475A in the bay and the bank poll it. One request a second is enough for all of them.
 */
export function hpStatus(daemonUrl: string): Promise<MonitorReply | null> {
  const cached = polls.get(daemonUrl);
  if (cached && Date.now() - cached.time < 800) return cached.reply;
  const reply = fetch(`${daemonUrl}/api/headphones`, { cache: 'no-store' }).then((response) => (response.ok ? response.json() : null)).catch(() => null);
  polls.set(daemonUrl, { time: Date.now(), reply: reply });
  return reply;
}

/** The Tap's buses for INPUT: bus and label (the same as the Tap's SOURCES). */
const SOURCES: [string, string][] = [['wbs_hw2', 'Cue/HP'], ['wbs_hw1', 'Speakers'], ['wbs_input_bus', 'To Tap'], ['wbs_meter_tap', 'Meter'], ['wbs_test_point', 'Test point']];
/** The CEILING keys, in dBFS. The keys are short: the engraving says dBFS one time. */
const CEILINGS: [number, string][] = [[-6, '-6'], [-12, '-12'], [-18, '-18'], [-24, '-24']];
/** The ring of DIM DEPTH, in decibels down (XTM issue 437: a ring of 10, 15, 20 and 30). After 30 comes 10. */
const DIM_DEPTHS = [-10, -15, -20, -30];
/** Gives the words of a depth on the face: 20 decibels down reads as 20 and the unit. */
const depthLabel = (decibels: number): string => `${Math.abs(decibels)} dB`;
/**
 * Gives the states of the DIM DEPTH ring. A depth that is not on the ring (set from a control protocol, for example
 * −12) joins it, in order, while it is set.
 *
 * Why: without it, the screen is empty and NEXT jumps to the first state.
 */
export function dimDepthOptions(current: number | undefined): StepOption[] {
  const depths = current === undefined || DIM_DEPTHS.includes(current) ? DIM_DEPTHS : [...DIM_DEPTHS, current].sort((first, second) => second - first);
  return depths.map((decibels): StepOption => [String(decibels), depthLabel(decibels), `DIM takes the level ${depthLabel(decibels)} down`, [depthLabel(decibels)]]);
}
/** Gives the drawing of a pair of headphones. Bluetooth gets the rune beside it. */
const ICON = (kind: string) => `<svg viewBox="0 0 34 14" aria-hidden="true"><path d="M3 11V8a6 6 0 0 1 12 0v3" fill="none" stroke="currentColor" stroke-width="1.6"/><rect x="2" y="8.5" width="3" height="5" rx="1" fill="currentColor"/><rect x="13" y="8.5" width="3" height="5" rx="1" fill="currentColor"/>${kind === 'bluetooth'
  ? '<path d="M22 4l6 5-3 2.5V1.5l3 2.5-6 5" fill="none" stroke="currentColor" stroke-width="1.4"/>' : '<path d="M20 11h8M28 9v4" stroke="currentColor" stroke-width="1.6"/>'}</svg>`;

/**
 * One M475A module: Cue/HP (no `sink`) or the M475A of one hardware output.
 *
 * Why: m475a-bank.ts puts one in the bay for Cue/HP and one for each hardware output.
 */
export class HeadphonesModule {
  private status: HpState | null = null;
  private stopTimer: () => void = () => {};
  private turnedAt = 0;
  private pending: Record<string, unknown> | null = null;
  private busy = false;
  /** The console's listen settings. */
  private console: ConsoleListen | null = null;
  /** The on-air keys that wait for the Tap's answer (data-hp-key / -ceil / -src / 'input'). They light only after the answer. */
  private waiting = new Set<string>();
  /** The last key that the Tap did not take: a dot alarm on the name screen (the message is its tooltip). */
  private alarm = '';
  private alarmAt = 0;
  /** The angle of the wheel, in degrees. It turns with the hand. The level follows at the rate of the wheel. */
  private spin = 0;
  private level = -1; // Not painted yet.

  /** The router's inputs on this M475A (Speakers, Cue/HP). Null: the Tap's buses. */
  private link: RouterLink | null = null;
  /** The Tap's own mute on this output (the Tap plays the router's bus to the device itself). */
  private tapMute = false;
  /** This output is a pair of the control room: its level is the Tap's alone (the page's wheel joined it one time). */
  private inControlRoom = false;
  private unlink: (() => void) | null = null;

  /** Makes an M475A in `el`. `sink`: a hardware output's own M475A. No sink: the Cue/HP headphones. */
  constructor(private element: HTMLElement, private daemonUrl: string, private sink = '') {}

  /** Each M475A on the page, for the one API (Application Programming Interface) card resolver (src/app/api-hover.ts). */
  private static live = new Set<HeadphonesModule>();
  private static hovering = false;
  /** Registers the API card resolver one time for all M475As. Why: one resolver finds the module under the pointer. */
  private static hover(): void {
    if (HeadphonesModule.hovering) return;
    HeadphonesModule.hovering = true;
    registerApiHover((element) => {
      for (const module of HeadphonesModule.live) {
        if (!module.element.isConnected) { HeadphonesModule.live.delete(module); continue; } // taken out of the bay: its timer has stopped too
        const target = module.apiOf(element);
        if (target) return target;
      }
      return null;
    });
  }

  /** Gives the Audio Tap call of an M475A control, for the card that a resting pointer opens. */
  private apiOf(element: Element): ApiTarget | null {
    if (!this.element.contains(element)) return null;
    const status = this.status;
    const out = this.sink ? status?.name || this.sink : 'Cue/HP';
    const module = `M475A ${out}`;
    const does = this.sink
      ? `The hardware output ${this.sink}'s monitor module: its input, level, MUTE, MONO and the CEILING its limiter never passes`
      : 'The Cue/HP headphones: what they hear, their level, MUTE, MONO and the CEILING the TAP\'s limiter never lets them pass';
    const read = (field: string) => `/api/headphones → ${this.sink ? `outputs[sink="${this.sink}"].${field}` : field}`;
    const post = (control: string, value: string, range: string, body: Record<string, unknown>, field: string): ApiTarget =>
      ({ module, does, control, value, range, method: 'POST', path: '/api/headphones', body: this.sink ? { ...body, sink: this.sink } : body, read: read(field) });
    const onOff = (value: boolean | undefined) => (value ? 'on' : 'off');
    const hovered = element as HTMLElement;
    const data = hovered.dataset ?? {};
    if (data.hpSrc !== undefined) {
      const label = SOURCES.find(([bus]) => bus === status?.source)?.[1] ?? (status?.source || 'off');
      return post(`INPUT ${SOURCES.find(([bus]) => bus === data.hpSrc)?.[1] ?? (data.hpSrc || 'off')}`, label, `source: ${SOURCES.map(([bus]) => bus).join(' | ')}${this.sink ? ' | "" (off)' : ''}`,
        { source: data.hpSrc }, 'source');
    }
    if (data.hpRow !== undefined && this.link) {
      const row = +data.hpRow;
      const label = this.link.inputs().find((input) => input.row === row)?.label ?? `row ${row}`;
      const on = this.link.selected() === row;
      return { module, does, control: `INPUT ${label}`, value: on ? 'on' : 'off', range: 'one input at a time; the OFF row: none',
        method: 'LOCAL', path: `the router's crosspoint ${label} → ${this.sink ? 'Speakers' : 'Cue/HP'}${this.sink ? '' : ' (and POST /api/headphones {"source":"wbs_hw2"}: the headphones hear the Cue/HP bus)'}`,
        javascript: `xtmWebRouter.toggleCrosspoint(${row}, ${this.sink ? 4 : 5})` };
    }
    if (data.hpKey === 'mute') {
      const both = !!(this.link?.setMute && this.link.muted);
      return post('MUTE', onOff(status?.mute), both ? 'true | false (the router\'s Speakers mute in the page follows the key too)' : 'true | false', { mute: !status?.mute }, 'mute');
    }
    if (data.hpKey === 'dim') return post('DIM', onOff(status?.dim), `true | false: the level ${depthLabel(status?.dim_db ?? -20)} down`, { dim: !status?.dim }, 'dim');
    if (data.hpDepth !== undefined || hovered.closest('[data-step="dim-depth"]')) {
      const depth = data.hpDepth !== undefined ? +data.hpDepth : status?.dim_db ?? -20;
      return post('DIM DEPTH', status?.dim_db === undefined ? '' : `${status.dim_db} dB`, 'dim_db: -30 … -10 dB (the ring: -10 -15 -20 -30)', { dim_db: depth }, 'dim_db');
    }
    if (data.hpKey === 'mono') return post('MONO', onOff(status?.mono), 'true | false: L + R in both ears', { mono: !status?.mono }, 'mono');
    if (data.hpKey === 'solo_in') return post('SOLO IN', status?.solo_assign?.toUpperCase() ?? onOff(status?.solo_in), 'solo_assign: off | direct | logic (the key: off or direct; LOGIC is on the circuit board)', this.soloInBody(), status?.solo_assign ? 'solo_assign' : 'solo_in');
    if (data.hpClear !== undefined) {
      return { module, does, control: 'SOLO CLEAR', value: onOff(this.console?.anyKey ?? undefined), range: 'true: every SOLO, PFL and AFL key of the console out; SOLO SAFE and the SOLO mode stay',
        method: 'POST', path: '/api/faders', body: { listen_clear: true }, read: '/api/faders → listen_clear' };
    }
    if (data.hpCeil !== undefined) {
      return post(`CEILING ${data.hpCeil}`, status ? `${status.ceiling_db} dBFS` : '', 'ceiling_db: -24 … 0 dBFS (keys -6 -12 -18 -24; -6 again while lit: 0)', { ceiling_db: +data.hpCeil }, 'ceiling_db');
    }
    if (hovered.matches('.wr-hp-wheel')) {
      const level = this.level < 0 ? status?.level ?? 0 : this.level;
      if (this.link?.setLevel && !this.inControlRoom) {
        return { module, does, control: 'LEVEL', value: `${Math.round(level * 100)} %`, range: '0 … 1, ten turns end to end; double-click: 0.5',
          method: 'LOCAL', path: 'the router\'s Speakers monitor gain (WebRouter setSpeakerLevel)', javascript: `xtmWebRouter.setSpeakerLevel(${Math.round(level * 1000) / 1000})` };
      }
      return post('LEVEL', `${Math.round(level * 100)} %`, 'level: 0 … 1, ten turns end to end; double-click: 0.5', { level: Math.round(level * 1000) / 1000 }, 'level');
    }
    return null;
  }

  /**
   * Gives the INPUT keys to the router (the Speakers / Cue/HP), or back to the Tap's buses (null).
   *
   * Why: the Speakers and Cue/HP pick from the router's inputs. The bank calls it when an output comes or goes.
   */
  setLink(link: RouterLink | null): this {
    if (link === this.link) return this;
    this.unlink?.();
    this.link = link;
    this.unlink = link ? link.onChange(() => this.paint()) : null;
    const group = this.element.querySelector<HTMLElement>('.wr-hp-inputs');
    if (group) group.outerHTML = this.inputKeys();
    this.paint();
    return this;
  }

  /**
   * Gives the empty INPUT group. paint() draws its rows: a list of red dot-matrix screens, one for each input.
   *
   * Why: the user asked for a list like the IFB's (Interruptible Foldback's) INTERRUPT ORDER (user, 2026-12-05: "need a list with selectors" …
   * "dot matrix list like the ifb"; it was a BACK / NEXT ring). No lamps and no INPUT legend: the green screen is
   * enough (user, 2026-12-06). A click picks an input. The input that plays is green. OFF is its own row (last, never
   * lit). A lit row pressed again stays (product audit 2026-12-10: one slip took an output off air).
   */
  private inputKeys(): string {
    return `<div class="wbs-mod-grp wr-hp-inputs" role="radiogroup" aria-label="${this.sink ? 'Output' : 'Headphones'} input"></div>`;
  }

  /** Gives the INPUT rows: the router's inputs (row −1: none) or the Tap's buses ("": off, an output only). */
  private inputOptions(): StepOption[] {
    if (this.link) return [['-1', 'Off', 'Nothing routed here'], ...this.link.inputs().map(({ row, label }): StepOption => [String(row), label, `${label} on ${this.sink ? 'the speakers' : 'Cue/HP'}`])];
    return [...(this.sink ? [['', 'Off', 'This output plays nothing'] as StepOption] : []), ...SOURCES.map(([bus, label]): StepOption => [bus, label, this.sink ? `This output plays ${label}` : `The headphones hear ${label}`])];
  }
  /** Gives the data attribute of an INPUT row: hp-row (router) or hp-src (Tap bus). */
  private inputAttributes(value: string): Record<string, string> { return this.link ? { 'hp-row': value } : { 'hp-src': value }; }

  /** Gives the part of the Tap's status for this module (an output's M475A in the Cue/HP shape). */
  private view(status: HpState | null): HpState | null {
    if (!status || !this.sink) return status && { ...status, name: 'Cue/HP' };
    const output = status.outputs?.find((candidate) => candidate.sink === this.sink);
    if (!output) return null;
    const link = this.link;
    this.tapMute = output.mute;
    this.inControlRoom = !!output.control_room;
    // MUTE is lit only while the output is silent: the router's browser path AND the Tap's own feed to it.
    return { ...output, sources: status.sources, dim_range: status.dim_range, headphones: [], name: outputName(output),
      ...(link?.level && link.muted ? { level: this.inControlRoom ? output.level : link.level(), mute: link.muted() && output.mute } : {}) };
  }

  /** Draws the module, connects its events and starts its poll (while on screen). Why: the bank calls it one time. */
  mount(): this {
    HeadphonesModule.hover();
    HeadphonesModule.live.add(this);
    this.element.innerHTML = `
      <div class="wbs-mod-top"><span>WBS</span><i class="wbs-screw"></i><span>M475A</span></div><div class="wbs-mod-does">${this.sink ? 'MONITOR / OUT' : 'CUE / HEADPHONES'}</div>
      <div class="wbs-mod-label wr-hp-name"></div>
      <button type="button" class="wr-hp-listen" hidden></button>
      <div class="wr-chbars wr-hp-chbars" data-hp-ch title="Its source, every channel (a 5.1 source is folded to stereo at this output)"></div>
      ${this.inputKeys()}
      <div class="wbs-mod-grp wr-hp-solo" data-title="SOLO INPUTS"><div class="wbs-keys" style="--wbs-keys:2">
        <span class="wr-hp-bus" data-hp-bus="pfl">PFL</span><span class="wr-hp-bus" data-hp-bus="afl">AFL</span>
        <button type="button" class="wbs-key" data-hp-key="solo_in" aria-pressed="false">SOLO IN</button>
        <button type="button" class="wbs-key" data-hp-clear aria-label="SOLO CLEAR" disabled>SOLO CLEAR</button></div></div>
      ${this.sink ? '' : '<div class="wbs-mod-grp" data-title="HEADPHONES"><div class="wbs-sels wr-hp-list" aria-live="polite"></div></div>'}
      <!-- MUTE · DIM · MONO over the level wheel (user, 2026-12-08: "this should be above the knob as there should be a DIM button") -->
      <!-- on-air keys: lit only once the TAP answers; no answer: unlit and a dot alarm on the name screen -->
      <div class="wbs-mod-grp wr-hp-keys"><div class="wbs-keys" style="--wbs-keys:3">
        <button type="button" class="wbs-key wr-hp-mute" data-hp-key="mute" aria-pressed="false" title="Mute ${this.sink ? 'this output' : 'the headphones'}">MUTE</button>
        <button type="button" class="wbs-key" data-hp-key="dim" aria-pressed="false" title="Dim: the level 20 dB down">DIM</button>
        <button type="button" class="wbs-key" data-hp-key="mono" aria-pressed="false" title="L + R in both ${this.sink ? 'speakers' : 'ears'}">MONO</button></div></div>
      <!-- DIM DEPTH: hidden until the TAP says that it takes a depth (dim_range); an older TAP would ignore the press -->
      ${stepHtml('DIM DEPTH', 'dim-depth', 'DIM depth', true).replace('class="wbs-mod-grp dm-step', 'hidden class="wr-hp-depth wbs-mod-grp dm-step')}
      <div class="wr-hp-wheel" role="slider" tabindex="0" aria-label="${this.sink ? 'Output' : 'Headphone'} level" aria-valuemin="0" aria-valuemax="100" aria-valuenow="50"
        title="${this.sink ? 'Output' : 'Headphone'} level: spin the wheel (ten turns end to end; spin faster for bigger steps), or scroll; double-click: half">${wheelArt()}</div>
      <div class="wbs-mod-grp" data-title="CEILING dBFS"><div class="wbs-keys" style="--wbs-keys:2" role="radiogroup" aria-label="Loudest the headphones may ever get">${CEILINGS.map(([value, label]) =>
        `<button type="button" class="wbs-key" data-hp-ceil="${value}" title="Never louder than ${label} dBFS peak${value === -12 ? ' (normal)' : ''}">${label}</button>`).join('')}</div></div>`;
    this.element.addEventListener('click', (clickEvent) => {
      if (stepScreenClick(clickEvent, () => dimDepthOptions(this.status?.dim_db), (_group, value) => ({ 'hp-depth': value }))) return;
      const button = (clickEvent.target as HTMLElement).closest<HTMLElement>('button');
      if (!button || !this.element.contains(button)) return;
      if (button.matches('.wr-hp-listen')) { openBoardOf(this.element); return; }
      if (button.matches('[data-hp-clear]')) { this.clearSolo(); return; }
      const data = button.dataset;
      const status = this.status;
      if (data.hpRow !== undefined && this.link) {
        if (!status) return;
        const row = +data.hpRow;
        // A lit row pressed again stays (Off is its own row): one slip never takes an output off air.
        if (row === this.link.selected()) return;
        this.link.select(row);
        // Cue/HP: the headphones hear the Cue/HP bus that the router feeds.
        if (!this.sink && status.source !== 'wbs_hw2') this.press({ source: 'wbs_hw2' }, 'input');
        this.paint();
        return;
      }
      // The keys also work while the Tap is away: the module tries the press and shows the failure (never lit).
      if (data.hpSrc !== undefined) { if (status?.source !== data.hpSrc) this.press({ source: data.hpSrc }, `src:${data.hpSrc}`); }
      else if (data.hpCeil) {
        // -6 pushed while lit: 0 dBFS, no headroom left; pushed again at 0: back to -6 (user, 2026-12-19: "pushing ONLY -6
        // while lit should allow 0 as the ceiling"). The other keys set their own value only.
        const ceiling = +data.hpCeil === -6 && status?.ceiling_db === -6 ? 0 : +data.hpCeil;
        this.press({ ceiling_db: ceiling }, `ceil:${ceiling}`);
      }
      else if (data.hpDepth !== undefined) { if (status?.dim_db !== +data.hpDepth) this.press({ dim_db: +data.hpDepth }, 'depth'); }
      else if (data.hpKey === 'solo_in') this.press(this.soloInBody(), 'solo_in');
      else if (data.hpKey === 'mute' || data.hpKey === 'mono' || data.hpKey === 'dim') this.press({ [data.hpKey]: !status?.[data.hpKey] }, data.hpKey);
    });
    this.bindWheel(this.element.querySelector<HTMLElement>('.wr-hp-wheel')!);
    this.stopTimer();
    this.stopTimer = shownEvery(this.element, 1000, () => void this.poll()); // Lazy: only while on screen.
    return this;
  }

  /** Reads the Tap's status for this module and paints. Why: the module shows the Tap's state. */
  private async poll(): Promise<void> {
    try {
      this.status = this.view(await hpStatus(this.daemonUrl));
      this.console = await consoleListen(this.daemonUrl);
    } catch { this.status = null; }
    // The alarm stays while the Tap is away. When the Tap answers again, the alarm goes after 5 seconds (to be read first).
    if (this.alarm && this.status && Date.now() - this.alarmAt > 5000) this.alarm = '';
    this.paint();
  }

  /**
   * Sends a change to the Tap. The latest wins: one request at a time, and the newest change waits behind it.
   *
   * Why: a fast wheel makes many changes. Only the last one must arrive.
   */
  private send(body: Record<string, unknown>): void {
    if (this.status) Object.assign(this.status, body);
    // The level of the Speakers is the router's (its monitor gain), not the Tap's.
    if (this.link?.setLevel && typeof body.level === 'number' && !this.inControlRoom) {
      this.link.setLevel(body.level);
      const { level: _level, ...rest } = body;
      body = rest;
      if (!Object.keys(body).length) { this.paint(); return; }
    }
    this.paint();
    this.pending = { ...(this.pending ?? {}), ...body };
    if (this.busy) return;
    const go = () => {
      const batch = this.pending;
      if (!batch) { this.busy = false; return; }
      this.pending = null;
      this.busy = true;
      fetch(`${this.daemonUrl}/api/headphones`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(this.sink ? { ...batch, sink: this.sink } : batch) })
        .then((response) => (response.ok ? response.json() : null)).then((status) => { if (status && !this.pending) { this.status = this.view(status); this.paint(); } })
        .catch(() => {}).finally(go);
    };
    go();
  }

  /**
   * Sends an on-air key (MUTE, DIM, MONO, CEILING, INPUT). The key waits for the Tap (pending, aria-busy) and lights
   * only from its answer. No answer in 3 seconds, or a refusal: the key stays as it was, and the name screen shows a dot
   * alarm, for example "NOT MUTED: TAP did not answer".
   *
   * Why: the user rule is that faults are two lines of big yellow blinking dot matrix, and a key must not show a
   * state that the Tap did not take. MUTE on the Speakers also mutes the router's path in the page, after the Tap
   * took it.
   */
  private press(body: Record<string, unknown>, key: string): void {
    this.waiting.add(key);
    this.paint();
    const what = typeof body.mute === 'boolean' ? (body.mute ? 'NOT MUTED' : 'STILL MUTED')
      : typeof body.dim === 'boolean' ? (body.dim ? 'NOT DIMMED' : 'STILL DIMMED')
        : typeof body.mono === 'boolean' ? (body.mono ? 'NOT MONO' : 'STILL MONO')
          : body.ceiling_db !== undefined ? 'CEILING NOT SET' : body.dim_db !== undefined ? 'DEPTH NOT SET' : body.solo_in !== undefined || body.solo_assign !== undefined ? 'SOLO IN NOT SET' : 'INPUT NOT SET';
    fetch(`${this.daemonUrl}/api/headphones`, { method: 'POST', headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(this.sink ? { ...body, sink: this.sink } : body), signal: AbortSignal.timeout(3000) })
      .catch(() => { throw new Error('TAP did not answer'); })
      .then(async (response) => {
        const reply = await response.json().catch(() => null);
        if (!response.ok || !reply || reply.error) throw new Error(reply?.error ? `the TAP said ${reply.error}` : `the TAP answered ${response.status}`);
        return reply as HpState;
      })
      .then((reply) => {
        if (typeof body.mute === 'boolean' && this.link?.setMute && this.link.muted) this.link.setMute(body.mute);
        this.status = this.view(reply);
        this.alarm = '';
      })
      .catch((error: Error) => { this.alarm = `${what}: ${error.message}`; this.alarmAt = Date.now(); })
      .finally(() => { this.waiting.delete(key); this.paint(); });
  }

  /** SOLO CLEAR: one press puts every SOLO, PFL and AFL key of the console out. The lamp follows the TAP's answer. */
  private clearSolo(): void {
    this.waiting.add('clear');
    this.paint();
    clearListenKeys(this.daemonUrl)
      .then(async () => { this.console = await consoleListen(this.daemonUrl); this.alarm = ''; })
      .catch((error: Error) => { this.alarm = `SOLO NOT CLEARED: ${error.message}`; this.alarmAt = Date.now(); })
      .finally(() => { this.waiting.delete('clear'); this.paint(); });
  }

  /**
   * Gives the body that the SOLO IN key sends: SOLO ASSIGN off when it is on (DIRECT or LOGIC), else DIRECT. An older
   * TAP has no SOLO ASSIGN: it gets its own `solo_in`.
   */
  private soloInBody(): Record<string, unknown> {
    const follows = !!this.status?.solo_in;
    return this.status?.solo_assign ? { solo_assign: follows ? 'off' : 'direct' } : { solo_in: !follows };
  }

  /**
   * Paints the SOLO INPUTS: a lamp for each solo input (amber while its trigger is on, green while the module plays it),
   * the SOLO IN key and SOLO CLEAR, each dead with its reason on an older TAP.
   */
  private paintSolo(): void {
    const follows = this.status?.solo_in;
    const anyKey = this.status ? this.console?.anyKey ?? null : null;
    const heard = this.status?.listen ?? '';
    for (const lamp of this.element.querySelectorAll<HTMLElement>('[data-hp-bus]')) {
      const bus = lamp.dataset.hpBus as SoloBusName;
      lamp.classList.toggle('cl-hearing', heard === bus);
      lamp.classList.toggle('cl-trigger', !!this.status?.solo?.[bus]);
      lamp.title = busTitle(bus, this.status);
    }
    const key = this.element.querySelector<HTMLButtonElement>('[data-hp-key="solo_in"]');
    if (key) {
      key.disabled = !!this.status && follows === undefined;
      key.classList.toggle('active', !!follows);
      key.setAttribute('aria-pressed', String(!!follows));
      key.title = key.disabled ? 'This Audio Tap has no SOLO IN: update it' : `SOLO IN${this.status?.solo_assign ? ` (SOLO ASSIGN ${this.status.solo_assign.toUpperCase()})` : ''}: lit, this module plays the console's PFL or AFL in front of its INPUT, when it has an INPUT`;
    }
    const clear = this.element.querySelector<HTMLButtonElement>('[data-hp-clear]');
    if (clear) {
      clear.disabled = anyKey === null;
      clear.classList.toggle('active', !!anyKey);
      // The name says what is on: `SOLO CLEAR: PFL 3, 7; SOLO 12` (XTM issue 404).
      clear.title = anyKey !== null ? this.console?.clearName || 'SOLO CLEAR: put every SOLO, PFL and AFL key of the console out' : this.status ? 'This Audio Tap has no SOLO CLEAR: update it' : 'NO TAP';
      clear.setAttribute('aria-label', anyKey ? clear.title : 'SOLO CLEAR');
    }
  }

  /**
   * Turns the wheel by `turns` (hand or scroll) at `speed` turns a second. The level moves a tenth of the range for
   * each turn, times the acceleration of the speed.
   */
  private turn(turns: number, speed: number): void {
    this.spin += turns * 360;
    const level = Math.max(0, Math.min(1, this.level + (turns / TURNS) * accel(speed)));
    this.turnedAt = Date.now();
    this.paintKnob(level);
    const sent = Math.round(level * 1000) / 1000;
    if (this.status && sent === this.status.level) return;
    this.send({ level: sent });
  }

  /** Connects the drag (up / down, the drag law), the scroll and the double-click of the wheel. Why: the wheel is endless and turns by hand. */
  private bindWheel(wheel: HTMLElement): void {
    // The drag law (src/modules/knob-drag.ts): up / down, 200 pixels for the whole level (the wheel spins its TURNS turns
    // over it), 4× finer with Shift / Control / a second finger; a tap changes nothing.
    wheel.addEventListener('pointerdown', (pointerEvent) => {
      if (pointerEvent.button !== 0) return;
      wheel.classList.add('is-turning');
      wheel.focus({ preventScroll: true });
      knobDrag(pointerEvent, wheel, { endless: true, from: 0, to: (_value, delta) => this.turn(delta * TURNS, 0), end: () => wheel.classList.remove('is-turning') });
    });
    // A scroll notch is 1 % of the level (the drag law's wheel; a quarter with Shift / Control).
    wheel.addEventListener('wheel', (wheelEvent) => {
      wheelEvent.preventDefault();
      const delta = wheelTurn(wheelEvent);
      if (delta) this.turn(delta * TURNS, 0);
    }, { passive: false });
    wheel.addEventListener('dblclick', () => { this.turnedAt = Date.now(); this.paintKnob(0.5); this.send({ level: 0.5 }); });
    wheel.addEventListener('keydown', (keyEvent) => {
      const step = keyEvent.shiftKey ? 0.1 : 1; // A tenth of a turn, or a whole turn (a tenth of the range).
      if (keyEvent.key === 'ArrowUp' || keyEvent.key === 'ArrowRight') this.turn(step, 0.7);
      else if (keyEvent.key === 'ArrowDown' || keyEvent.key === 'ArrowLeft') this.turn(-step, 0.7);
      else return;
      keyEvent.preventDefault();
    });
  }

  /** Turns the wheel to its angle and lights the LED ring up to the level `v`. */
  private paintKnob(level: number): void {
    this.level = level;
    const wheel = this.element.querySelector<HTMLElement>('.wr-hp-wheel');
    if (!wheel) return;
    wheel.querySelectorAll('.wr-hp-rotor').forEach((rotor) => rotor.setAttribute('transform', `rotate(${(this.spin % 360).toFixed(1)})`));
    const lit = Math.round(level * (LEDS - 1));
    wheel.querySelectorAll('.wr-hp-leds circle').forEach((circle, ledIndex) => circle.classList.toggle('lit', level > 0 && ledIndex <= lit));
    const percent = Math.round(level * 100);
    wheel.setAttribute('aria-valuenow', String(percent));
    wheel.setAttribute('aria-valuetext', `${percent}%`);
  }

  /**
   * Shows what the monitor hears in front of its source (PFL or AFL), and that solo in place is on. The Cue/HP module
   * also names the PFL place; a press on it opens the circuit board, where both are set.
   */
  private paintListen(): void {
    const lamp = this.element.querySelector<HTMLElement>('.wr-hp-listen');
    if (!lamp) return;
    const heard = this.status?.listen?.toUpperCase() ?? '';
    const inPlace = !this.sink && !!this.console?.inPlace;
    const text = [heard && `${heard} IN MONITOR`, soloLine(this.status, !!this.sink), inPlace && 'SOLO IN PLACE'].filter(Boolean).join(' · ') || (this.sink || !this.console?.point ? '' : 'PFL · SOLO SETTINGS');
    lamp.hidden = !text;
    lamp.textContent = text;
    lamp.classList.toggle('cl-hearing', !!heard);
    lamp.classList.toggle('cl-in-place', inPlace);
  }

  /** Draws one bar for each channel of what it monitors (peak dBFS, −60 … 0). */
  private paintChannels(decibels: number[]): void {
    const box = this.element.querySelector<HTMLElement>('[data-hp-ch]');
    if (!box) return;
    // Always there (user, 2026-12-06: "the signal bar graphs should always be there"): two quiet bars when nothing feeds.
    if (!decibels.length) decibels = [-120, -120];
    box.hidden = false;
    if (box.childElementCount !== decibels.length) {
      const names = CHANNEL_NAMES[decibels.length];
      box.innerHTML = decibels.map((_, channel) => `<i title="${names?.[channel] ?? `CH ${channel + 1}`}"></i>`).join('');
    }
    decibels.forEach((channelDecibels, channel) => (box.children[channel] as HTMLElement).style.setProperty('--h', `${Math.max(0, Math.min(100, ((channelDecibels + 60) / 60) * 100)).toFixed(0)}%`));
  }

  /**
   * Paints the DIM DEPTH ring and the tooltip of DIM from the Tap's depth. The screen is green while DIM is on.
   *
   * Why: the screen changes only from the Tap's answer, and an older Tap (no `dim_range`) gets no ring.
   */
  private paintDepth(status: HpState): void {
    const group = this.element.querySelector<HTMLElement>('.wr-hp-depth');
    if (!group) return;
    const settable = Array.isArray(status.dim_range) && typeof status.dim_db === 'number';
    group.hidden = !settable;
    const dimKey = this.element.querySelector<HTMLElement>('[data-hp-key="dim"]');
    if (dimKey) dimKey.title = `Dim: the level ${depthLabel(status.dim_db ?? -20)} down`;
    if (!settable) return;
    paintStep(group, dimDepthOptions(status.dim_db), String(status.dim_db), (value) => ({ 'hp-depth': value }), !!status.dim);
    group.querySelectorAll<HTMLElement>('[data-step-dir]').forEach((stepKey) => stepKey.classList.toggle('wr-hp-wait', this.waiting.has('depth')));
  }

  /** Paints the module from the state: alarm, name, INPUT rows, keys, wheel, bars and headphones. */
  private paint(): void {
    const status = this.status;
    this.element.classList.toggle('wr-hp-off', !status);
    const name = this.element.querySelector<HTMLElement>('.wr-hp-name');
    // A key that the Tap did not take: the name screen shows the alarm, over the name.
    if (this.alarm) setDotAlarm(name, this.alarm, 8);
    else clearDotAlarm(name);
    for (const button of this.element.querySelectorAll<HTMLElement>('[data-hp-key], [data-hp-ceil], [data-hp-src], [data-hp-clear]')) {
      const key = button.dataset.hpKey ?? (button.dataset.hpClear !== undefined ? 'clear' : button.dataset.hpCeil !== undefined ? `ceil:${button.dataset.hpCeil}` : `src:${button.dataset.hpSrc}`);
      const wait = this.waiting.has(key);
      button.classList.toggle('wr-hp-wait', wait);
      if (wait) button.setAttribute('aria-busy', 'true'); else button.removeAttribute('aria-busy');
    }
    if (!status) {
      // The Tap is away: nothing that it does is lit ("if it glows it goes").
      this.element.querySelectorAll('[data-hp-key], [data-hp-ceil]').forEach((button) => button.classList.remove('active'));
      this.element.querySelectorAll('[data-hp-key]').forEach((button) => button.setAttribute('aria-pressed', 'false'));
      this.paintListen(); // no TAP: nothing says PFL or AFL
      this.paintSolo();
      // The name screen says why, in the house words (product review S17, XTM#54). An alarm still wins.
      if (!this.alarm) setDotName(name, 'NO TAP', 8, 'yellow');
      return;
    }
    // The output's name is a label, so yellow dot matrix, 8 characters (user, 2026-12-05: "should be dot matrix yellow
    // label"). Set it each time no alarm shows, also an empty name, so that NO TAP does not stay when the Tap is back.
    if (!this.alarm) setDotName(name, status.name ?? '', 8, 'yellow');
    if (this.link) {
      if (this.link.muted) {
        status.mute = this.link.muted() && this.tapMute;
        if (this.link.level && !this.inControlRoom && Date.now() - this.turnedAt > 1500) status.level = this.link.level();
      }
    }
    // INPUT: one row for each input. The one that plays is green (user, 2026-12-04: "it should go from red to green").
    const inputs = this.element.querySelector<HTMLElement>('.wr-hp-inputs');
    const current = this.link ? String(this.link.selected()) : status.source ?? '';
    // The Off of an output is its own row, last and never lit ("if it glows it goes"). A lit row pressed again stays.
    // Cue/HP always listens (MUTE silences it).
    const all = this.inputOptions();
    const options = [...all.filter(([value]) => value !== '-1' && value !== ''), ...(this.sink ? all.filter(([value]) => value === '-1' || value === '') : [])];
    const signature = JSON.stringify([options.map(([value, label]) => [value, label]), current]);
    if (inputs && inputs.dataset.sig !== signature) {
      inputs.dataset.sig = signature;
      inputs.innerHTML = options.map(([value, label, title]) => {
        const on = value === current && value !== '-1' && value !== '';
        const attributes = Object.entries(this.inputAttributes(value)).map(([attribute, value]) => ` data-${attribute}="${escapeMarkup(value)}"`).join('');
        return `<button type="button" class="wr-hp-irow${on ? ' active' : ''}"${attributes} role="radio" aria-checked="${on}" title="${escapeMarkup(title ?? label)}">${dotName(label.toUpperCase(), 10, '', on ? 'green' : 'red')}</button>`;
      }).join('');
    }
    // the -6 key reads 0 and stays lit while the ceiling is 0 dBFS (its second push)
    this.element.querySelectorAll<HTMLElement>('[data-hp-ceil]').forEach((button) => {
      const value = +button.dataset.hpCeil!, zero = value === -6 && status.ceiling_db === 0;
      button.classList.toggle('active', value === status.ceiling_db || zero);
      if (value === -6) {
        const text = zero ? '0' : '-6';
        if (button.textContent !== text) button.textContent = text;
        button.title = zero ? 'Never louder than 0 dBFS peak: push for -6' : 'Never louder than -6 dBFS peak; push again while lit for 0';
      }
    });
    for (const [key, on] of [['mute', status.mute], ['mono', status.mono], ['dim', !!status.dim]] as const) {
      const button = this.element.querySelector(`[data-hp-key="${key}"]`);
      button?.classList.toggle('active', on);
      button?.setAttribute('aria-pressed', String(on));
    }
    this.paintDepth(status);
    if (Date.now() - this.turnedAt > 1500 && status.level !== this.level) {
      // Turned from another place: the wheel turns by the same number of turns.
      if (this.level >= 0) this.spin += (status.level - this.level) * TURNS * 360;
      this.paintKnob(status.level);
    }
    this.paintChannels(status.source_db ?? []);
    this.paintListen();
    this.paintSolo();
    const list = this.element.querySelector<HTMLElement>('.wr-hp-list');
    if (!list) return;
    const key = JSON.stringify(status.headphones);
    if (list.dataset.key !== key) {
      list.dataset.key = key;
      // Lit = the Tap feeds them ("if it glows it goes"). None = Cue/HP is silent.
      list.innerHTML = status.headphones.length
        ? status.headphones.map((phones) => `<div class="wbs-sel wr-hp-phone${phones.feeding ? ' active' : ''}${phones.ramping ? ' wr-hp-ramp' : ''}" title="${escapeMarkup(phones.label)} (${phones.kind})${phones.ramping ? ': fading in' : ''}">${ICON(phones.kind)}<span>${escapeMarkup(phones.label)}</span></div>`).join('')
        : '<div class="wr-hp-none">none connected</div>';
    }
  }
}
