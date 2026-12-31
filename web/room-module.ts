/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The control room module in the MONITORING rack: four sources ready to hear, two pairs of loudspeakers, and the
 * listening checks (XTM (Ward-Beck XTM console) issue 436).
 *
 * Why: the M475A has INPUT, DIM, MUTE, MONO and CEILING. A monitor section also needs sources one press away, a
 * second pair of loudspeakers at the same level, single loudspeaker cuts, the polarity of the right side, and one
 * key that brings each check back to normal. The Tap does the work (Monitor rust/headphones: control_room.rs,
 * preselect.rs, checks.rs); this file draws the module and sends its keys to POST /api/headphones.
 *
 * - LS · HP: the target of HEAR and of the checks: the loudspeakers of the control room, or the Cue/HP headphones.
 * - HEAR 1 to 4: a window with the flow (a push opens the list of flows) and a key. The lit key again: the input.
 *   A lit key whose flow stopped shows GONE.
 * - LS A, LS B: a window with the output (a push opens the list), a window with the trim, and the key that plays it.
 * - MONO, CUT L, CUT R, Ø R, and NORMAL, which is lit while one of them is on and clears them.
 *
 * A key lights only from the Tap's answer. A refusal or no answer shows on the name screen as a dot alarm, with the
 * Tap's words. An older Tap (no `control_room` in its answer) shows OLDER TAP, and the M475As work as before.
 */
import { hpStatus, outputName, isSpeakers, type HardwareOutputState, type MonitorReply, type RouterLink } from './headphones-module';
import { CHECKS, joinLevels, monitorPost, trimChoices, type CheckState, type ControlRoomState } from './control-room';
import { shownEvery } from '../../src/modules/visible-loop';
import { racks } from '../../src/audio/engine/racks';
import { dotName, setDotName, setDotAlarm, clearDotAlarm } from '../../src/views/xtm/lib/dot-name';
import { openDotMenu, dotMenuOpenFrom, closeDotMenu, type DotChoice } from '../../src/views/xtm/lib/dot-select';
import { escapeMarkup } from '../../src/core/escape-markup';

/** The part of GET /api/headphones that the module reads: Cue/HP at the top, the outputs, the pre-selects and the room. */
type RoomReply = MonitorReply;

/** The target of the HEAR and check keys. */
type Target = 'room' | 'cue';

/** Gives the trim as the window shows it: 0, or the decibels down with at most one decimal. */
const trimText = (decibels: number): string => (decibels === 0 ? '0 dB' : `${Math.round(decibels * 10) / 10} dB`);

/** The control room module. Why: monitor-view.ts puts one in the bay, beside the M475As. */
export class RoomModule {
  private reply: RoomReply | null = null;
  private answered = false;
  private target: Target = 'room';
  private waiting = new Set<string>();
  private alarm = '';
  private alarmAt = 0;
  private signature = '';
  private stopTimer: () => void = () => {};

  /** Makes the module in `element`. `speakers`: the router's link of the Speakers, for the one joined level. */
  constructor(private element: HTMLElement, private daemonUrl: string, private speakers: RouterLink | null = null) {}

  /** Draws the module, connects its keys and starts its poll (while on screen). Why: the view calls it one time. */
  mount(): this {
    const checkKeys = CHECKS.map(([key, legend, , title]) => `<button type="button" class="wbs-key" data-room-check="${key}" aria-pressed="false" title="${escapeMarkup(title)}">${legend}</button>`).join('');
    const hearRows = [1, 2, 3, 4].map((number) => `<div class="wr-room-row"><button type="button" class="wr-room-window" data-room-flow="${number}" aria-haspopup="listbox" aria-label="HEAR ${number}: its source"></button>`
      + `<button type="button" class="wbs-key" data-room-hear="${number}" aria-pressed="false">${number}</button></div>`).join('');
    const loudspeakerRows = (['a', 'b'] as const).map((place) => `<div class="wr-room-row"><button type="button" class="wr-room-window" data-room-output="${place}" aria-haspopup="listbox" aria-label="Loudspeakers ${place.toUpperCase()}: the output"></button>`
      + `<button type="button" class="wr-room-window wr-room-trim" data-room-trim="${place}" aria-haspopup="listbox" aria-label="Loudspeakers ${place.toUpperCase()}: the trim"></button>`
      + `<button type="button" class="wbs-key" data-room-play="${place}" aria-pressed="false">${place.toUpperCase()}</button></div>`).join('');
    this.element.innerHTML = `
      <div class="wbs-mod-top"><span>WBS</span><i class="wbs-screw"></i><span></span></div><div class="wbs-mod-does">CONTROL ROOM</div>
      <div class="wbs-mod-label wr-hp-name wr-room-name"></div>
      <div class="wbs-mod-grp" data-title="KEYS ACT ON"><div class="wbs-keys" style="--wbs-keys:2" role="radiogroup" aria-label="The target of HEAR and of the checks">
        <button type="button" class="wbs-key" data-room-target="room" role="radio" aria-checked="true" title="HEAR and the checks act on the loudspeakers of the control room">LS</button>
        <button type="button" class="wbs-key" data-room-target="cue" role="radio" aria-checked="false" title="HEAR and the checks act on the Cue/HP headphones">HP</button></div></div>
      <div class="wbs-mod-grp wr-room-hear" data-title="HEAR">${hearRows}</div>
      <div class="wbs-mod-grp wr-room-loudspeakers" data-title="LOUDSPEAKERS">${loudspeakerRows}</div>
      <div class="wbs-mod-grp wr-room-checks" data-title="CHECK"><div class="wbs-keys" style="--wbs-keys:2">${checkKeys}</div>
        <div class="wbs-keys" style="--wbs-keys:1"><button type="button" class="wbs-key wr-room-normal" data-room-normal aria-pressed="false" title="NORMAL: clears MONO and each check. Lit while one is on.">NORMAL</button></div></div>`;
    this.element.addEventListener('click', (clickEvent) => this.click(clickEvent));
    racks.watch(this.element); // the flows for the HEAR lists, only while the module shows
    this.stopTimer();
    this.stopTimer = shownEvery(this.element, 1000, () => void this.poll());
    this.paint();
    return this;
  }

  /** Reads the Tap's state and paints. */
  private async poll(): Promise<void> {
    this.reply = await hpStatus(this.daemonUrl);
    this.answered = true;
    if (this.alarm && this.reply && Date.now() - this.alarmAt > 5000) this.alarm = '';
    this.paint();
  }

  /** Gives the control room of the Tap's answer, or undefined (no Tap, or an older Tap). */
  private get room(): ControlRoomState | undefined { return this.reply?.control_room; }

  /** Gives the state of the target of the HEAR and check keys. */
  private get targetState(): CheckState | undefined { return this.target === 'room' ? this.room : this.reply ?? undefined; }

  /** Handles a push on a key or a window of the module. */
  private click(clickEvent: Event): void {
    const button = (clickEvent.target as HTMLElement).closest<HTMLElement>('button');
    if (!button || !this.element.contains(button)) return;
    const data = button.dataset;
    if (data.roomTarget) { this.target = data.roomTarget as Target; this.paint(); return; }
    const state = this.targetState;
    if (data.roomHear) {
      const number = +data.roomHear;
      const back = state?.preselect === number;
      this.press(this.forTarget({ preselect: back ? 0 : number }), `hear:${number}`, back ? `STILL HEAR ${number}` : `NOT HEAR ${number}`);
    } else if (data.roomCheck) {
      const key = data.roomCheck as (typeof CHECKS)[number][0];
      const legend = CHECKS.find(([check]) => check === key)![1];
      this.press(this.forTarget({ [key]: !state?.[key] }), `check:${key}`, state?.[key] ? `STILL ${legend}` : `NOT ${legend}`);
    } else if (data.roomNormal !== undefined) {
      this.press({ normal: this.target === 'room' ? 'control_room' : 'cue' }, 'normal', 'NOT NORMAL');
    } else if (data.roomPlay) {
      if (this.room?.playing !== data.roomPlay) this.press({ control_room: { playing: data.roomPlay } }, `play:${data.roomPlay}`, `NOT ON ${data.roomPlay.toUpperCase()}`);
    } else if (data.roomFlow) this.pickFlow(button, +data.roomFlow);
    else if (data.roomOutput) this.pickOutput(button, data.roomOutput as 'a' | 'b');
    else if (data.roomTrim) this.pickTrim(button, data.roomTrim as 'a' | 'b');
  }

  /** Gives the POST body of a control of the target: in `control_room` for the loudspeakers, plain for Cue/HP. */
  private forTarget(controls: Record<string, unknown>): Record<string, unknown> {
    return this.target === 'room' ? { control_room: controls } : controls;
  }

  /** Opens the list of the Tap's flows for HEAR `number`. The first line takes the source away. */
  private pickFlow(anchor: HTMLElement, number: number): void {
    if (dotMenuOpenFrom(anchor)) { closeDotMenu(); return; }
    const current = this.reply?.preselects?.[number - 1]?.flow ?? '';
    const choices: DotChoice[] = [{ value: '', label: 'NONE', title: `HEAR ${number} has no source` },
      ...racks.flows.map((flow) => ({ value: flow.id, label: `${(flow.label || flow.id).toUpperCase()}${flow.channels ? ` (${flow.channels})` : ''}`, title: flow.id }))];
    if (current && !choices.some((choice) => choice.value === current)) choices.push({ value: current, label: `${current.toUpperCase()} (GONE)` });
    openDotMenu(anchor, choices, current, (flow) => this.press({ preselect_flow: { number, flow } }, `flow:${number}`, `HEAR ${number} NOT SET`), this.element, `HEAR ${number}`);
  }

  /**
   * Opens the list of the Tap's hardware outputs for a pair of loudspeakers. When the Speakers (the output that the
   * page's own wheel sets) become pair A, the page's level joins the Tap's one time, and the page's wheel goes to full.
   */
  private pickOutput(anchor: HTMLElement, place: 'a' | 'b'): void {
    if (dotMenuOpenFrom(anchor)) { closeDotMenu(); return; }
    const room = this.room;
    if (!room) return;
    const other = place === 'a' ? room.b : room.a;
    const outputs = this.reply?.outputs ?? [];
    const choices: DotChoice[] = [{ value: '', label: 'NONE', title: `No loudspeakers ${place.toUpperCase()}` },
      ...outputs.filter((output) => output.sink !== other).map((output) => ({ value: output.sink, label: this.outputLabel(output), title: `${output.label} (${output.sink})` }))];
    const current = room[place];
    if (current && !choices.some((choice) => choice.value === current)) choices.push({ value: current, label: `${current.toUpperCase()} (UNPLUGGED)` });
    openDotMenu(anchor, choices, current, (sink) => {
      const output = outputs.find((candidate) => candidate.sink === sink);
      const link = place === 'a' && output && isSpeakers(output) ? this.speakers : null;
      const joined = link?.level && link.setLevel ? { level: joinLevels(output!.level, link.level()) } : {};
      // Pair A taken away: pair B goes with it (the Tap needs A first).
      const body = place === 'a' && !sink ? { a: '', b: '' } : { [place]: sink, ...joined };
      this.press({ control_room: body }, `output:${place}`, `LS ${place.toUpperCase()} NOT SET`, () => { if ('level' in joined) link?.setLevel?.(1); });
    }, this.element, `Loudspeakers ${place.toUpperCase()}`);
  }

  /** Gives the name of an output for a window and a list, never the room's own name for it (LS A). */
  private outputLabel(output: HardwareOutputState): string {
    return (isSpeakers(output) ? 'Speakers' : outputName({ ...output, control_room: null })).toUpperCase();
  }

  /** Opens the list of trims for a pair of loudspeakers: 0 down to the lowest trim. Turn the louder pair down. */
  private pickTrim(anchor: HTMLElement, place: 'a' | 'b'): void {
    if (dotMenuOpenFrom(anchor)) { closeDotMenu(); return; }
    const room = this.room;
    if (!room) return;
    const current = place === 'a' ? room.trim_a_db : room.trim_b_db;
    const choices: DotChoice[] = trimChoices(current, room.trim_range?.[0] ?? -20).map((decibels) => ({ value: String(decibels), label: trimText(decibels) }));
    openDotMenu(anchor, choices, String(current), (decibels) => this.press({ control_room: { [`trim_${place}_db`]: +decibels } }, `trim:${place}`, 'TRIM NOT SET'), this.element, `Trim of loudspeakers ${place.toUpperCase()}`);
  }

  /**
   * Sends an on-air key. The key waits for the Tap and lights only from its answer. No answer in 3 seconds, or a
   * refusal: nothing changes, and the name screen shows a dot alarm with the reason.
   */
  private press(body: Record<string, unknown>, key: string, what: string, then: () => void = () => {}): void {
    this.waiting.add(key);
    this.paint();
    monitorPost<RoomReply>(this.daemonUrl, body)
      .then((reply) => { this.reply = reply; this.alarm = ''; then(); })
      .catch((error: Error) => { this.alarm = `${what}: ${error.message}`; this.alarmAt = Date.now(); })
      .finally(() => { this.waiting.delete(key); this.paint(); });
  }

  /** Paints the module from the Tap's state. Each window is drawn again only when its words change. */
  private paint(): void {
    const room = this.room;
    const name = this.element.querySelector<HTMLElement>('.wr-room-name');
    this.element.classList.toggle('wr-hp-off', !room);
    if (this.alarm) setDotAlarm(name, this.alarm, 8); else clearDotAlarm(name);
    if (!this.alarm) {
      // NO TAP until a Tap answers; a Tap from before the control room: OLDER TAP, and the M475As work as before.
      const words = !this.reply ? 'NO TAP' : !room ? 'OLDER TAP' : !room.set ? 'NO LS' : room.playing_now ? `LS ${room.playing_now.toUpperCase()}` : 'LS GONE';
      setDotName(name, words, 9, 'yellow');
    }
    const state = this.targetState;
    const lit = (selector: string, on: boolean, waitKey?: string): void => {
      const key = this.element.querySelector<HTMLElement>(selector);
      if (!key) return;
      key.classList.toggle('active', on);
      key.setAttribute(key.getAttribute('role') === 'radio' ? 'aria-checked' : 'aria-pressed', String(on));
      const wait = !!waitKey && this.waiting.has(waitKey);
      key.classList.toggle('wr-hp-wait', wait);
      if (wait) key.setAttribute('aria-busy', 'true'); else key.removeAttribute('aria-busy');
    };
    lit('[data-room-target="room"]', this.target === 'room');
    lit('[data-room-target="cue"]', this.target === 'cue');
    for (const [key] of CHECKS) lit(`[data-room-check="${key}"]`, !!room && !!state?.[key], `check:${key}`);
    lit('[data-room-normal]', !!room && !!state?.checks, 'normal');
    for (const number of [1, 2, 3, 4]) lit(`[data-room-hear="${number}"]`, !!room && state?.preselect === number, `hear:${number}`);
    for (const place of ['a', 'b'] as const) lit(`[data-room-play="${place}"]`, !!room?.set && room.playing_now === place, `play:${place}`);
    this.paintWindows(room, state);
  }

  /** Draws the windows: the source of each HEAR key, and the output and the trim of each pair of loudspeakers. */
  private paintWindows(room: ControlRoomState | undefined, state: CheckState | undefined): void {
    const preselects = this.reply?.preselects ?? [];
    const outputs = this.reply?.outputs ?? [];
    const hear = [1, 2, 3, 4].map((number) => {
      const preselect = preselects[number - 1];
      const on = !!room && state?.preselect === number;
      const words = !preselect?.flow ? '-' : on && !preselect.there ? 'GONE' : (preselect.label || preselect.flow.replace(/^wbs-(flow-)?/, '')).toUpperCase();
      return [words, on, preselect?.flow ? `${preselect.label || preselect.flow}${preselect.there ? '' : ': not there now'}` : `HEAR ${number} has no source: push for the list`] as const;
    });
    const loudspeakers = (['a', 'b'] as const).map((place) => {
      const sink = room?.[place] ?? '';
      const output = outputs.find((candidate) => candidate.sink === sink);
      const words = !sink ? '-' : !room?.there[place] ? 'UNPLUGGED' : output ? this.outputLabel(output) : sink.toUpperCase();
      return [words, !!room?.set && room.playing_now === place, trimText(place === 'a' ? room?.trim_a_db ?? 0 : room?.trim_b_db ?? 0), sink] as const;
    });
    const signature = JSON.stringify([hear, loudspeakers, this.answered]);
    if (signature === this.signature) return;
    this.signature = signature;
    hear.forEach(([words, on, title], index) => {
      const pane = this.element.querySelector<HTMLElement>(`[data-room-flow="${index + 1}"]`);
      if (!pane) return;
      pane.innerHTML = dotName(words, 8, '', on ? 'green' : 'red');
      pane.title = title;
    });
    loudspeakers.forEach(([words, on, trim, sink], index) => {
      const place = index === 0 ? 'a' : 'b';
      const pane = this.element.querySelector<HTMLElement>(`[data-room-output="${place}"]`);
      const trimPane = this.element.querySelector<HTMLElement>(`[data-room-trim="${place}"]`);
      if (pane) { pane.innerHTML = dotName(words, 6, '', on ? 'green' : 'red'); pane.title = sink ? `Loudspeakers ${place.toUpperCase()}: ${sink}` : `Loudspeakers ${place.toUpperCase()}: push for the list of outputs`; }
      if (trimPane) { trimPane.innerHTML = dotName(trim.replace(' dB', ''), 3, '', 'red'); trimPane.title = `Trim of loudspeakers ${place.toUpperCase()}: ${trim}. Turn the louder pair down.`; }
    });
  }
}
