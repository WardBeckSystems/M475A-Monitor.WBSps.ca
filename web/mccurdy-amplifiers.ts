/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The McCurdy monitor amplifiers in the MONITORING rack, after photos of the units (plan sections 7 and 8; the AMP-400
 * checked against the sixteen photos of a unit sold in December 2026):
 *
 *   M431  McCURDY AMP-400   the light-grey front with McCurdy / AMP-400 at one end, the red POWER lamp at the other and
 *                           a printed panel for each of its four channels between: CHANNEL n, the speaker grille of
 *                           round holes, beside it the black pointer knob on its tick scale over the ¼ inch jack.
 *   M432  McCURDY AMP-100M  the stereo monitor: grilles, the LEFT / RIGHT bars of ten LEDs (Light-Emitting Diodes)
 *                           (+3 +2 +1 red, 0 −1 −3 −5 −7 −10 −20 green, the scale printed between them), the PHASE bar
 *                           of red LEDs from 0° to 180°, the black knob, L ⊙ R under it, the red POWER lamp.
 *
 * Each 1 RU (rack unit) front stands in the rack as a module, as the SKOTEL and the DTD-5200 do (the AMP-400's four
 * channel panels are stacked, each the way up it is on the unit); the McCurdy model is printed on it as homage (data-homage), the Ward-Beck model number in its top.
 *
 * How they work: each plays a flow of the Audio Tap on this computer, by the M470W's listening path (the XTM (Ward-Beck XTM console) web browser headphone monitor,
 * Browser.WBSps.ca web/monitor.ts: the WebSocket /api/egress/<flow>, a jitter buffer in an AudioWorklet, a gain).
 *   AMP-400   each channel picks its flow (a click on CHANNEL n); the knob is its level (fully left: off, the socket
 *             shut); the grille glows faintly with what it plays; a click on the jack plugs the headphones in: the
 *             channel plays on the output the M470W picked for its headphones in place of this computer's speakers.
 *   AMP-100M  one stereo flow (a click on the McCurdy wordmark picks it); POWER (the red lamp) turns it on and off;
 *             the knob is the volume; the bars show the flow's level, VU (Volume Unit) style, 0 = −18 dBFS (decibels
 *             relative to full scale) as the console is lined up; the PHASE bar shows the left / right correlation
 *             (0° in phase … 180° out of phase), by the console's own correlation meter (Phase.WBSps.ca web/dsp).
 *
 * Nothing plays after a reload until the user touches a knob or POWER (the browser's rule for sound, and the M470W's).
 * The picks, levels and jacks stay in this browser.
 *
 * Why a separate file: the McCurdy faces load only when the MONITORING rack shows them (import() from
 * monitor-view.ts), so they stay out of the launch JavaScript. Used by: monitor-view.ts.
 */

import { FlowPlayer, headphoneOutput, LEVEL_MINIMUM, LEVEL_MAXIMUM } from '../../src/audio/flow-player';
import { racks } from '../../src/audio/engine/racks';
import { openDotMenu, dotMenuOpenFrom, closeDotMenu, type DotChoice } from '../../src/views/xtm/lib/dot-select';
import { shownFrames } from '../../src/modules/visible-loop';
import { wordmarkBox, holeGrille, tickRing, knobDefinitions, pointerKnob, setKnob, quarterInchJack, setJack, bindKnobs } from '../../src/views/xtm/controls/mccurdy-panel-parts';
import './mccurdy-amplifiers.css';
import { escapeMarkup } from '../../src/core/escape-markup';

/** The flow every channel starts on: the master. */
const MASTER = 'wbs-flow-master-stereo';
/** The offset from dBFS to the meters' 0: −18 dBFS reads 0 (EBU (European Broadcasting Union) alignment, as the console). */
const ZERO_AT_DBFS = -18;
/** The marks of the AMP-100M's bars, top to bottom, as printed. */
const BAR_MARKS = [3, 2, 1, 0, -1, -3, -5, -7, -10, -20];
/** The number of LEDs on the PHASE bar (0° … 180°). */
const PHASE_LEDS = 10;
/** The time constant of the bars, in seconds: a mean square that rises and falls about as a VU meter does. */
const BAR_SECONDS = 0.1;
/** Below this mean square there is no signal (−70 dBFS): the bars and the PHASE bar go dark. */
const SIGNAL_FLOOR = 1e-7;

/** Gives a flow's short name for a legend: the Tap's label, else the id less its wbs-flow- start. */
const flowName = (flowId: string): string => {
  const flow = racks.flows.find((candidate) => candidate.id === flowId);
  return (flow?.label || flowId.replace(/^wbs-flow-/, '') || 'NO FLOW').toUpperCase();
};

/** Opens the red list of the Tap's flows below `anchor`; a pick goes to `pick`. Why: each channel and the AMP-100M pick a flow. */
function pickFlow(anchor: HTMLElement, current: string, pick: (flowId: string) => void, label: string): void {
  if (dotMenuOpenFrom(anchor)) { closeDotMenu(); return; }
  const flowList = racks.flows;
  const choices: DotChoice[] = flowList.map((flow) => ({ value: flow.id, label: `${(flow.label || flow.id).toUpperCase()}${flow.channels ? ` (${flow.channels})` : ''}`, title: `${flow.id} · ${flow.rate / 1000} kHz` }));
  if (!flowList.some((flow) => flow.id === MASTER)) choices.unshift({ value: MASTER, label: 'MASTER', title: MASTER });
  if (current && !choices.some((choice) => choice.value === current)) choices.push({ value: current, label: `${current.toUpperCase()} (NOT HEARD)` });
  openDotMenu(anchor, choices, current, pick, undefined, label);
}

/** Gives the place of a level on a knob (0 … 1). */
const levelTravel = (decibels: number) => (decibels - LEVEL_MINIMUM) / (LEVEL_MAXIMUM - LEVEL_MINIMUM);
/** Gives the level at a place of a knob. */
const travelLevel = (travel: number) => LEVEL_MINIMUM + travel * (LEVEL_MAXIMUM - LEVEL_MINIMUM);
/** Gives a level as the knob's reading. */
const levelReading = (decibels: number) => (decibels <= LEVEL_MINIMUM ? 'OFF' : `${decibels > 0 ? '+' : ''}${Math.round(decibels)} dB`);

/** Reads a kept true / false. */
const keptFlag = (key: string): boolean => { try { return localStorage.getItem(key) === '1'; } catch { return false; } };
/** Keeps a true / false. */
const keepFlag = (key: string, value: boolean): void => { try { localStorage.setItem(key, value ? '1' : '0'); } catch { /* a private window */ } };

/** Gives the output a plugged jack plays on: the output the M470W picked for its headphones ('' = this computer's default). */

// ───────────────────────────── AMP-400 ─────────────────────────────

/** The channels of the AMP-400. */
const AMP400_CHANNELS = 4;
/** The width of the AMP-400's face and its height, in its SVG units. */
const AMP400_WIDTH = 330, FACE_HEIGHT = 520;

/** One channel of the AMP-400: its player and its jack. */
class Amplifier400Channel {
  readonly monitor: FlowPlayer;
  phones: boolean;
  constructor(readonly number: number) {
    this.monitor = new FlowPlayer(`xtm.mccurdy.m431.${number}`, { flow: MASTER, level: LEVEL_MINIMUM });
    this.phones = keptFlag(`xtm.mccurdy.m431.${number}.phones`);
  }
  /** Turns the knob: the level; fully left shuts the channel, any other place plays it. */
  turn(travel: number): void {
    const level = travelLevel(travel);
    this.monitor.setLevel(level);
    if (this.monitor.saved.level <= LEVEL_MINIMUM) { this.monitor.set(false); return; }
    if (!this.monitor.on) { this.monitor.setSink(this.phones ? headphoneOutput() : ''); this.monitor.set(true); }
  }
  /** Plugs the headphones in or out: the headphones' output or this computer's speakers. */
  plug(phones: boolean): void {
    this.phones = phones;
    keepFlag(`xtm.mccurdy.m431.${this.number}.phones`, phones);
    this.monitor.setSink(phones ? headphoneOutput() : '');
  }
}

/** Gives the SVG (Scalable Vector Graphics) of the AMP-400's face: the wordmark and AMP-400, a printed panel for each channel, the POWER lamp. */
function amplifier400Face(): string {
  const panelLeft = 8, panelWidth = AMP400_WIDTH - 16, panelTop = 54, panelHeight = 108, panelGap = 4;
  const panels = Array.from({ length: AMP400_CHANNELS }, (_, channelIndex) => {
    const top = panelTop + channelIndex * (panelHeight + panelGap), number = channelIndex + 1;
    const grilleLeft = panelLeft + 14, grilleWidth = 209, legendCentre = grilleLeft + grilleWidth / 2, controlCentre = 276;
    return `<g class="mc-amp-channel" data-mc-channel="${number}">
      <rect x="${panelLeft}" y="${top}" width="${panelWidth}" height="${panelHeight}" rx="7" fill="url(#mc431-recess)" stroke="#8f8d86" stroke-width="1.4"/>
      <g class="mc-flow-pick" data-mc-flow="${number}" role="button" tabindex="0" aria-label="CHANNEL ${number}: pick its flow" style="cursor:pointer">
        <rect x="${grilleLeft}" y="${top + 4}" width="${grilleWidth}" height="30" fill="transparent"/>
        <text x="${legendCentre}" y="${top + 18}" text-anchor="middle" class="mc-legend" font-size="14" letter-spacing="0.6">CHANNEL ${number}</text>
        <text x="${legendCentre}" y="${top + 30}" text-anchor="middle" class="mc-flow-name" font-size="7.5" data-mc-flow-name="${number}"></text>
      </g>
      ${holeGrille(`mc431-holes-${number}`, grilleLeft, top + 36, grilleWidth, 66, 11, 3.5, `mc431-glow-${number}`)}
      ${tickRing(controlCentre, top + 37, 22, 30, 11)}
      ${pointerKnob('mc431', `level${number}`, `CHANNEL ${number} LEVEL`, controlCentre, top + 37, 18)}
      ${quarterInchJack('mc431', `phones${number}`, `CHANNEL ${number} HEADPHONES: plug in or out`, controlCentre, top + 85, 14)}
    </g>`;
  }).join('');
  return `<svg class="mc-amp-face" viewBox="0 0 ${AMP400_WIDTH} ${FACE_HEIGHT}" preserveAspectRatio="xMidYMid meet" role="group" aria-label="McCurdy AMP-400 front">
    ${knobDefinitions('mc431')}
    <defs><linearGradient id="mc431-recess" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#cfcdc6"/><stop offset="1" stop-color="#dbd9d2"/></linearGradient></defs>
    ${wordmarkBox(AMP400_WIDTH / 2, 4, 'AMP-400', 1.35)}
    ${panels}
    <circle cx="140" cy="510" r="6" fill="#ff2e22" stroke="#6b241f" stroke-width="1.5"/>
    <text x="152" y="514" class="mc-legend" font-size="12" letter-spacing="0.6">POWER</text>
  </svg>`;
}

/** The AMP-400 module: its face, its two channels and their paint. */
function amplifier400(section: HTMLElement): void {
  const channels = Array.from({ length: AMP400_CHANNELS }, (_, channelIndex) => new Amplifier400Channel(channelIndex + 1));
  const channelOf = (key: string) => channels[+key.replace(/\D/g, '') - 1];
  const paint = () => {
    channels.forEach((channel) => {
      setKnob(section, `level${channel.number}`, levelTravel(channel.monitor.saved.level), `${levelReading(channel.monitor.saved.level)}${channel.monitor.on ? '' : ' (silent)'}`);
      setJack(section, `phones${channel.number}`, channel.phones);
      const name = section.querySelector(`[data-mc-flow-name="${channel.number}"]`);
      const text = flowName(channel.monitor.saved.flow);
      if (name && name.textContent !== text) name.textContent = text;
    });
  };
  bindKnobs(section, (key) => {
    const channel = channelOf(key);
    return channel && { now: () => levelTravel(channel.monitor.saved.level), turn: (travel) => { channel.turn(travel); paint(); } };
  });
  section.addEventListener('click', (clickEvent) => {
    const target = clickEvent.target as Element;
    const jack = target.closest<SVGGElement>('[data-mc-jack]');
    if (jack) { const channel = channelOf(jack.dataset.mcJack!); channel?.plug(!channel.phones); paint(); return; }
    const flowPick = target.closest<SVGGElement>('[data-mc-flow]');
    if (flowPick) {
      const channel = channels[+flowPick.dataset.mcFlow! - 1]!;
      pickFlow(flowPick as unknown as HTMLElement, channel.monitor.saved.flow, (flowId) => { channel.monitor.setFlow(flowId); paint(); }, `AMP-400 CHANNEL ${channel.number}`);
    }
  });
  section.addEventListener('keydown', (keyEvent) => {
    if (keyEvent.key !== 'Enter' && keyEvent.key !== ' ') return;
    const target = keyEvent.target as Element;
    if (target.closest('[data-mc-jack], [data-mc-flow]')) { keyEvent.preventDefault(); (target as HTMLElement).dispatchEvent(new MouseEvent('click', { bubbles: true })); }
  });
  channels.forEach((channel) => channel.monitor.onChange(paint));
  paint();
  // The grilles glow with what each channel plays, only while the rack shows.
  const glows = channels.map((channel) => section.querySelector<SVGRectElement>(`[data-mc-glow="mc431-glow-${channel.number}"]`));
  shownFrames(section, () => {
    channels.forEach((channel, channelIndex) => {
      const glow = glows[channelIndex];
      if (!glow) return;
      const opacity = (Math.max(0, Math.min(1, (channel.monitor.peakDecibels() + 60) / 60)) * 0.6).toFixed(2);
      if (glow.getAttribute('opacity') !== opacity) glow.setAttribute('opacity', opacity);
    });
  });
}

// ───────────────────────────── AMP-100M ─────────────────────────────

/** The width of the AMP-100M's face. */
const AMP100_WIDTH = 160;
/** The top of the LED bars and the height of one segment with its gap. */
const BAR_TOP = 150, SEGMENT_PITCH = 13.5, SEGMENT_HEIGHT = 10.5;

/** Gives the SVG of the AMP-100M's face. */
function amplifier100Face(): string {
  const bar = (side: 'left' | 'right', left: number) => BAR_MARKS.map((mark, markIndex) =>
    `<rect class="mc-led ${mark > 0 ? 'mc-led-red' : 'mc-led-green'}" data-mc-bar="${side}" data-mark="${mark}" x="${left}" y="${BAR_TOP + markIndex * SEGMENT_PITCH}" width="20" height="${SEGMENT_HEIGHT}" rx="1"/>`).join('');
  const scale = BAR_MARKS.map((mark, markIndex) => `<text x="80" y="${BAR_TOP + markIndex * SEGMENT_PITCH + 8.5}" text-anchor="middle" font-size="8.5" class="mc-legend">${mark > 0 ? `+${mark}` : mark < 0 ? `\u2212${-mark}` : '0'}</text>`).join('');
  const phase = Array.from({ length: PHASE_LEDS }, (_, ledIndex) => `<rect class="mc-led mc-led-red" data-mc-phase="${ledIndex}" x="${27 + ledIndex * 10.8}" y="364" width="9.4" height="10" rx="0.8"/>`).join('');
  return `<svg class="mc-amp-face" viewBox="0 0 ${AMP100_WIDTH} ${FACE_HEIGHT}" preserveAspectRatio="xMidYMid meet" role="group" aria-label="McCurdy AMP-100M front">
    ${knobDefinitions('mc432')}
    <g class="mc-flow-pick" data-mc-flow="1" role="button" tabindex="0" aria-label="AMP-100M: pick its flow" style="cursor:pointer">
      <rect x="20" y="4" width="120" height="52" fill="transparent"/>
      ${wordmarkBox(80, 8, 'AMP-100M', 1.15)}
      <text x="80" y="54" text-anchor="middle" class="mc-flow-name" font-size="7" data-mc-flow-name="1"></text>
    </g>
    ${holeGrille('mc432-holes-top', 12, 62, 136, 62, 9.5, 3)}
    <text x="34" y="144" text-anchor="middle" font-size="10" class="mc-legend">LEFT</text>
    <text x="126" y="144" text-anchor="middle" font-size="10" class="mc-legend">RIGHT</text>
    ${bar('left', 44)}${scale}${bar('right', 96)}
    ${holeGrille('mc432-holes-middle', 12, 292, 136, 44, 9.5, 3)}
    <text x="80" y="356" text-anchor="middle" font-size="10" class="mc-legend">PHASE</text>
    <text x="22" y="372" text-anchor="end" font-size="6.5" class="mc-legend">0\u00b0</text>
    <text x="137" y="372" font-size="6.5" class="mc-legend">180\u00b0</text>
    ${phase}
    ${tickRing(80, 414, 26, 33, 11)}
    ${pointerKnob('mc432', 'volume', 'AMP-100M VOLUME', 80, 414, 20)}
    <text x="62" y="463" text-anchor="middle" font-size="8" class="mc-legend">L</text>
    <circle cx="80" cy="460" r="5" fill="none" stroke="#1b1b1b" stroke-width="1.2"/><circle cx="80" cy="460" r="1.6" fill="#1b1b1b"/>
    <path d="M85 460H93" stroke="#1b1b1b" stroke-width="1"/>
    <text x="99" y="463" text-anchor="middle" font-size="8" font-style="italic" class="mc-legend">R</text>
    ${holeGrille('mc432-holes-bottom', 12, 476, 92, 36, 9.5, 3)}
    <g class="mc-power" data-mc-power role="switch" tabindex="0" aria-label="AMP-100M POWER" aria-checked="false" style="cursor:pointer">
      <rect x="112" y="470" width="44" height="44" fill="transparent"/>
      <circle cx="134" cy="486" r="7" fill="#7a1410" stroke="#3a0a08" stroke-width="1.4" class="mc-power-lamp"/>
      <text x="134" y="507" text-anchor="middle" font-size="8.5" class="mc-legend">POWER</text>
    </g>
  </svg>`;
}

/** The meters of the AMP-100M: the mean square of each side and the phase correlation's sums. */
class Amplifier100Meters {
  leftSquare = 0;
  rightSquare = 0;
  /** The smoothed products of the correlation: left squared, right squared, left times right. */
  leftPower = 0;
  rightPower = 0;
  crossPower = 0;
  /** The rate of the flow (from the Tap's hello), for the time constants. */
  rate = 48000;
  /** Takes one message of interleaved stereo samples. */
  take(samples: Float32Array): void {
    const barAlpha = 1 - Math.exp(-1 / (BAR_SECONDS * this.rate));
    const phaseAlpha = 1 - Math.exp(-1 / (0.3 * this.rate));
    for (let sampleIndex = 0; sampleIndex + 1 < samples.length; sampleIndex += 2) {
      const left = samples[sampleIndex]!, right = samples[sampleIndex + 1]!;
      this.leftSquare += barAlpha * (left * left - this.leftSquare);
      this.rightSquare += barAlpha * (right * right - this.rightSquare);
      this.leftPower += phaseAlpha * (left * left - this.leftPower);
      this.rightPower += phaseAlpha * (right * right - this.rightPower);
      this.crossPower += phaseAlpha * (left * right - this.crossPower);
    }
  }
  /** Clears the meters. Why: POWER off, or a new flow. */
  clear(): void { this.leftSquare = this.rightSquare = this.leftPower = this.rightPower = this.crossPower = 0; }
  /**
   * Gives the correlation, −1 … +1 (Pearson product-moment, 300 milliseconds), or +1 with no signal: the same law as
   * the console's PHASE meter (Phase.WBSps.ca web/dsp/phase-correlation.ts, which a module may not import).
   */
  correlation(hasSignal: boolean): number {
    return hasSignal ? Math.max(-1, Math.min(1, this.crossPower / (Math.sqrt(this.leftPower * this.rightPower) + 1e-9))) : 1;
  }
  /** Gives the reading of a side against the printed marks (0 = −18 dBFS), from its mean square (a sine's peak level). */
  static reading(meanSquare: number): number { return meanSquare > SIGNAL_FLOOR ? 10 * Math.log10(2 * meanSquare) - ZERO_AT_DBFS : -99; }
}

/** The AMP-100M module: its face, its player, POWER, the knob and the meters. */
function amplifier100(section: HTMLElement): void {
  const monitor = new FlowPlayer('xtm.mccurdy.m432', { flow: MASTER, level: -12 });
  const meters = new Amplifier100Meters();
  let power = false;
  monitor.onSamples = (samples) => { meters.rate = monitor.hello?.rate ?? 48000; meters.take(samples); };
  const paint = () => {
    setKnob(section, 'volume', levelTravel(monitor.saved.level), levelReading(monitor.saved.level));
    const name = section.querySelector('[data-mc-flow-name="1"]');
    const text = flowName(monitor.saved.flow);
    if (name && name.textContent !== text) name.textContent = text;
    const powerKey = section.querySelector('[data-mc-power]');
    powerKey?.setAttribute('aria-checked', String(power));
    powerKey?.classList.toggle('mc-lit', power);
  };
  const setPower = (on: boolean) => {
    power = on;
    meters.clear();
    monitor.set(on);
    paint();
  };
  bindKnobs(section, (key) => (key === 'volume' ? { now: () => levelTravel(monitor.saved.level), turn: (travel) => { monitor.setLevel(travelLevel(travel)); paint(); } } : undefined));
  section.addEventListener('click', (clickEvent) => {
    const target = clickEvent.target as Element;
    if (target.closest('[data-mc-power]')) { setPower(!power); return; }
    const flowPick = target.closest<SVGGElement>('[data-mc-flow]');
    if (flowPick) pickFlow(flowPick as unknown as HTMLElement, monitor.saved.flow, (flowId) => { meters.clear(); monitor.setFlow(flowId); paint(); }, 'AMP-100M');
  });
  section.addEventListener('keydown', (keyEvent) => {
    if (keyEvent.key !== 'Enter' && keyEvent.key !== ' ') return;
    const target = keyEvent.target as Element;
    if (target.closest('[data-mc-power], [data-mc-flow]')) { keyEvent.preventDefault(); (target as HTMLElement).dispatchEvent(new MouseEvent('click', { bubbles: true })); }
  });
  monitor.onChange(paint);
  paint();
  const segments = { left: [...section.querySelectorAll<SVGRectElement>('[data-mc-bar="left"]')], right: [...section.querySelectorAll<SVGRectElement>('[data-mc-bar="right"]')] };
  const phaseLeds = [...section.querySelectorAll<SVGRectElement>('[data-mc-phase]')];
  const light = (element: SVGRectElement, lit: boolean) => { if (element.classList.contains('mc-lit') !== lit) element.classList.toggle('mc-lit', lit); };
  shownFrames(section, () => {
    const playing = power && monitor.linked;
    const leftReading = playing ? Amplifier100Meters.reading(meters.leftSquare) : -99, rightReading = playing ? Amplifier100Meters.reading(meters.rightSquare) : -99;
    segments.left.forEach((segment) => light(segment, leftReading >= +segment.dataset.mark!));
    segments.right.forEach((segment) => light(segment, rightReading >= +segment.dataset.mark!));
    const hasSignal = playing && (meters.leftSquare > SIGNAL_FLOOR || meters.rightSquare > SIGNAL_FLOOR);
    const correlation = meters.correlation(hasSignal);
    const ledLit = hasSignal ? Math.round((Math.acos(Math.max(-1, Math.min(1, correlation))) / Math.PI) * (PHASE_LEDS - 1)) : -1;
    phaseLeds.forEach((led, ledIndex) => light(led, ledIndex === ledLit));
  });
}

// ───────────────────────────── the modules ─────────────────────────────

/** Gives the HTML (HyperText Markup Language) of one McCurdy amplifier module: the Ward-Beck top, the face, the foot. */
const moduleHtml = (model: string, homage: string, units: number, face: string, title: string, does: string) =>
  `<section class="wbs-mod mc-amp mc-${model.toLowerCase()}" data-rack-units="${units}" style="--rack-units:${units}" data-mc-model="${model}" aria-label="${model} McCURDY ${homage}" title="${escapeMarkup(title)}">
    <div class="wbs-mod-top"><span>WBS</span><i class="wbs-screw"></i><span data-homage="${homage}">${model}</span></div>
    <div class="mc-amp-well">${face}</div>
    <div class="wbs-mod-does">${does}</div>
  </section>`;

/**
 * Puts the M431 (AMP-400) and the M432 (AMP-100M) at the end of the MONITORING bay and starts them. Why:
 * monitor-view.ts calls it once, the first time the rack shows.
 */
export function mountMcCurdyAmplifiers(bay: HTMLElement): void {
  bay.insertAdjacentHTML('beforeend', moduleHtml('M431', 'AMP-400', 2, amplifier400Face(), 'M431 McCURDY AMP-400: four monitor channels; CHANNEL n picks its flow, the knob is its level (fully left: off), the jack sends it to the headphones', 'McCURDY AMP-400')
    + moduleHtml('M432', 'AMP-100M', 1, amplifier100Face(), 'M432 McCURDY AMP-100M: a stereo monitor; the wordmark picks its flow, POWER plays it, the knob is the volume; the bars show its level (0 = −18 dBFS), PHASE its correlation', 'McCURDY AMP-100M'));
  const sections = bay.querySelectorAll<HTMLElement>('section[data-mc-model]');
  racks.watch(sections[0]!); // the flows for the pickers, only while the rack shows
  amplifier400(sections[0]!);
  amplifier100(sections[1]!);
}
