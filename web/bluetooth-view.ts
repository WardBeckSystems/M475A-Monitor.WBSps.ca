/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * Bluetooth, in the MONITORING rack after the M475As: the Tap's Bluetooth discovery (GET / POST /api/bluetooth), on
 * M498 modules.
 *
 * Why: the user connects Bluetooth headphones from the rack. monitor-view.ts uses it.
 *
 * - DEVICES: one strip for each named device (name, then kind · signal · battery) beside its square key. The key is
 *   green while the device is connected. Push it to connect (it trusts and pairs first) or to disconnect. Click the
 *   strip to select the device (yellow).
 * - BT: the keys of the radio. SCAN (lit while it scans, stops after 60 seconds), RADIO (power), and PAIR, TRUST, FORGET
 *   for the selected device.
 *
 * Devices with no name (BLE (Bluetooth Low Energy) beacons heard only as an address) are not shown.
 */

import { dotName } from '../../src/views/xtm/lib/dot-name';
import { registerApiHover, type ApiTarget } from '../../src/app/api-hover';
import { shownEvery } from '../../src/modules/visible-loop';
import { tapBase } from '../../src/core/tap-base';

/** The Tap's address. */
const DAEMON = tapBase();
/** The poll interval, in milliseconds. */
const POLL_MILLISECONDS = 1500;

/** Escapes text for HTML (HyperText Markup Language). Why: device names come from the air and go into innerHTML. */
const escapeHtml = (value: unknown) =>
  String(value ?? '').replace(/[&<>"]/g, (character) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[character]!));
/** Gives a hue (0 … 359) from a text. Why: each device gets its own colour. */
const hueOf = (text: string) => { let hue = 0; for (const character of text) hue = (hue * 31 + character.charCodeAt(0)) % 360; return hue; };

/** The BlueZ icons: a symbol and a word for each. */
const KIND: Record<string, [string, string]> = {
  'audio-headset': ['🎧', 'headset'], 'audio-headphones': ['🎧', 'headphones'], 'audio-card': ['🔊', 'speaker'],
  'audio-speakers': ['🔊', 'speaker'], 'input-keyboard': ['⌨', 'keyboard'], 'input-mouse': ['🖱', 'mouse'],
  'input-gaming': ['🎮', 'game pad'], 'input-tablet': ['✎', 'tablet'], phone: ['📱', 'phone'], computer: ['💻', 'computer'],
  'camera-video': ['📷', 'camera'], printer: ['🖨', 'printer'], 'network-wireless': ['📶', 'network'],
};
/** Gives the symbol and the word of a device's kind. */
const kind = (device: any): [string, string] => KIND[device.icon] ?? (device.audio ? ['🔊', 'audio'] : ['ᛒ', device.icon ? String(device.icon).replace(/-/g, ' ') : 'device']);

/** The Bluetooth modules in a bay. Why: monitor-view.ts builds one after the M475As. */
export class BluetoothView {
  private stopTimer: (() => void) | null = null;
  private status: any = null;
  private online: boolean | null = null;
  private selected = '';
  private key = '';
  private busy = new Set<string>();

  constructor(private element: HTMLElement) {}

  /** Each Bluetooth view on the page, for the one API (Application Programming Interface) card resolver (src/app/api-hover.ts). */
  private static live = new Set<BluetoothView>();
  private static hovering = false;

  /** Gives the Audio Tap call of a Bluetooth key, for the card that a resting pointer opens. */
  private apiOf(element: Element): ApiTarget | null {
    if (!element.closest('#btTools, #btDevices') || !this.element.contains(element)) return null;
    const hovered = element as HTMLElement;
    const status = this.status;
    const module = 'M498 Bluetooth';
    const does = 'The TAP\'s Bluetooth (bluetoothctl): the radio, a scan for devices around it, and each device connected, paired, trusted or forgotten';
    const yes = (value: unknown) => (value ? 'yes' : 'no');
    const post = (control: string, value: string, range: string, body: Record<string, unknown>, readPath: string): ApiTarget =>
      ({ module, does, control, value, range, method: 'POST', path: '/api/bluetooth', body, read: `/api/bluetooth → ${readPath}` });
    // The strip of a radio row shows the call of its key.
    const tool = hovered.matches('[data-bt]') ? hovered.dataset.bt : hovered.matches('#btTools .dv-row') ? hovered.querySelector<HTMLElement>('[data-bt]')?.dataset.bt : undefined;
    if (tool) {
      if (tool === 'scan') return post('SCAN', status?.scanning ? 'scanning' : 'off', 'true | false (a scan stops itself after 60 s)', { scan: !status?.scanning }, 'scanning');
      if (tool === 'power') return post('RADIO', status?.controller?.powered ? 'on' : 'off', 'true | false', { power: !status?.controller?.powered }, 'controller.powered');
      const chosen = this.deviceAt(this.selected);
      const address = this.selected || 'AA:BB:CC:DD:EE:FF';
      const name = chosen ? `${tool.toUpperCase()} ${chosen.name}` : tool.toUpperCase();
      const at = `devices[address="${address}"]`;
      if (tool === 'pair') return post(name, chosen ? yes(chosen.paired) : 'no device chosen', 'action: pair (trusts it first)', { address, action: 'pair' }, `${at}.paired`);
      if (tool === 'trust') return post(name, chosen ? yes(chosen.trusted) : 'no device chosen', 'action: trust | untrust', { address, action: chosen?.trusted ? 'untrust' : 'trust' }, `${at}.trusted`);
      if (tool === 'forget') return post(name, chosen ? `paired ${yes(chosen.paired)}, trusted ${yes(chosen.trusted)}` : 'no device chosen', 'action: forget (bluetoothctl remove)', { address, action: 'forget' }, at);
      return null;
    }
    const key = hovered.matches('#btDevices [data-key]') ? hovered.dataset.key : undefined;
    if (key) {
      const device = this.deviceAt(key);
      return post(device?.name ?? key, device?.connected ? 'connected' : 'not connected', 'action: connect (trusts and pairs first) | disconnect',
        { address: key, action: device?.connected ? 'disconnect' : 'connect' }, `devices[address="${key}"].connected`);
    }
    const row = hovered.matches('#btDevices [data-row]') ? hovered.dataset.row : undefined;
    if (row) {
      const device = this.deviceAt(row);
      return { module, does, control: device?.name ?? row, value: this.selected === row ? 'chosen' : 'not chosen', range: `${row}${device?.paired ? ' · paired' : ''}${device?.trusted ? ' · trusted' : ''}`,
        method: 'LOCAL', path: 'chooses the device PAIR, TRUST and FORGET act on' };
    }
    return null;
  }

  /** Puts its modules in `this.el`, a bay (in the MONITORING rack, after the M475As), and starts the poll. */
  build(): this {
    BluetoothView.live.add(this);
    if (!BluetoothView.hovering) {
      BluetoothView.hovering = true;
      registerApiHover((element) => {
        for (const view of BluetoothView.live) {
          if (!view.element.isConnected) continue;
          const target = view.apiOf(element);
          if (target) return target;
        }
        return null;
      });
    }
    this.element.classList.add('dv-cols', 'bt-bay');
    this.element.insertAdjacentHTML('beforeend', `
        <i class="wbs-spacer" aria-hidden="true"></i>
        <section class="dv-m498 bt-tools" aria-label="Bluetooth radio" id="btTools"></section>
        <section class="dv-rack" aria-label="More Bluetooth devices" id="btDevices"></section>`);
    this.element.addEventListener('click', (clickEvent) => this.click(clickEvent));
    this.stopTimer?.();
    this.stopTimer = shownEvery(this.element, POLL_MILLISECONDS, () => this.poll()); // Lazy: only while on screen.
    return this;
  }

  /** Stops the poll and removes the view from the API card list. */
  destroy(): void {
    BluetoothView.live.delete(this);
    this.stopTimer?.();
    this.stopTimer = null;
  }

  /** Reads GET /api/bluetooth and draws again. */
  private poll(): void {
    fetch(`${DAEMON}/api/bluetooth`, { cache: 'no-store' })
      .then((response) => (response.ok ? response.json() : Promise.reject(response.status)))
      .then((status) => { this.online = true; this.status = status; this.render(); })
      .catch(() => { this.online = false; this.status = null; this.render(); });
  }

  /** Sends a POST /api/bluetooth. `busy`: the key that stays dashed until the state comes back. */
  private post(body: unknown, busy = ''): void {
    if (busy) { this.busy.add(busy); this.key = ''; this.render(); }
    fetch(`${DAEMON}/api/bluetooth`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) })
      .then((response) => response.json())
      .then((status) => { if (!status?.error) this.status = status; else console.warn('[Bluetooth]', status.error); })
      .catch((error) => console.warn('[Bluetooth]', error))
      .finally(() => {
        // Pair and connect take seconds: the key stays dashed until the state comes back.
        window.setTimeout(() => { this.busy.delete(busy); this.key = ''; this.poll(); }, busy ? 9000 : 0);
        this.key = '';
        this.render();
      });
  }

  /** Handles a click: a device key, a strip (select), or a radio key. */
  private click(clickEvent: Event): void {
    const target = clickEvent.target as HTMLElement;
    const tool = target.closest<HTMLElement>('[data-bt]')?.dataset.bt;
    const status = this.status;
    if (tool && status) {
      if (tool === 'scan') this.post({ scan: !status.scanning });
      else if (tool === 'power') this.post({ power: !status.controller?.powered });
      else if (this.selected) this.post({ address: this.selected, action: tool === 'trust' && this.deviceAt(this.selected)?.trusted ? 'untrust' : tool }, this.selected);
      if (tool === 'forget') this.selected = '';
      return;
    }
    const key = target.closest<HTMLElement>('#btDevices [data-key]')?.dataset.key;
    if (key) {
      const device = this.deviceAt(key);
      if (device) this.post({ address: key, action: device.connected ? 'disconnect' : 'connect' }, key);
      return;
    }
    const row = target.closest<HTMLElement>('[data-row]')?.dataset.row;
    if (row) { this.selected = this.selected === row ? '' : row; this.key = ''; this.render(); }
  }

  /** Gives the device at address `a` from the last status. */
  private deviceAt(address: string): any {
    return (this.status?.devices ?? []).find((device: any) => device.address === address);
  }

  /** Draws the radio and the device strips on M498 modules (8 devices for each module). */
  private render(): void {
    const status = this.status;
    const key = JSON.stringify([this.online, status?.available, status?.reason, status?.scanning, status?.controller, status?.devices, this.selected, [...this.busy]]);
    if (key === this.key) return;
    this.key = key;
    const devices: any[] = (status?.devices ?? []).filter((device: any) => device.named);
    if (this.selected && !devices.some((device) => device.address === this.selected)) this.selected = '';
    // The Tap is away: the radio's screen says NO TAP (the M475A's words, XTM (Ward-Beck XTM console) #54). The sentence is only its tooltip.
    const away = this.online === false;
    const empty = away ? ''
      : status && !status.available ? escapeHtml(status.reason ?? 'No Bluetooth') : status?.scanning ? 'Scanning…' : 'Press SCAN';

    // One M498 for each 8 devices. More devices give more modules.
    const rows = devices.map((device) => {
      const [symbol, word] = kind(device);
      const sub = [word, device.rssi != null ? `${device.rssi} dBm` : '', device.battery != null ? `${device.battery}%` : ''].filter(Boolean).join(' · ');
      const classes = `${device.connected ? ' dv-live' : ''}${this.selected === device.address ? ' dv-open' : ''}${this.busy.has(device.address) ? ' bt-busy' : ''}`;
      return `<div class="dv-row${classes}" data-row="${escapeHtml(device.address)}"><span class="dv-strip bt-dm-strip" style="--dv-name-hue:${hueOf(String(device.name).slice(0, 10).toLowerCase())}${device.paired ? ';--dv-ch-hue:210' : ''}" title="${escapeHtml(device.name)} · ${escapeHtml(sub)} · ${escapeHtml(device.address)}${device.paired ? ' · paired' : ''}${device.trusted ? ' · trusted' : ''}">
          ${dotName(String(device.name), 10, 'bt-dm', 'blue')}<span class="bt-sym" hidden>${symbol}</span>
        </span><button type="button" class="dv-sq" data-key="${escapeHtml(device.address)}" aria-pressed="${!!device.connected}" aria-label="${device.connected ? 'Disconnect' : 'Connect'} ${escapeHtml(device.name)}"></button></div>`;
    });
    // One module (user, 2026-12-05: "the blue tooth should be a top and bottom half of one module"): the radio on the
    // top half, the first HALF devices on the bottom. For each 8 more devices, one more M498 of 8.
    const HALF = 5;
    const first = rows.slice(0, HALF);
    const chunks: string[][] = [];
    for (let rowIndex = HALF; rowIndex < rows.length; rowIndex += 8) chunks.push(rows.slice(rowIndex, rowIndex + 8));
    this.element.querySelector('#btDevices')!.innerHTML = chunks.map((chunk, chunkIndex) => `<div class="dv-m498">
        <div class="dv-m498-top"><span>WBS</span><i class="dv-screw"></i><span>M498</span></div><div class="wbs-mod-does">BLUETOOTH ${chunkIndex + 2}</div>
        <div class="dv-m498-body">${chunk.join('')}</div>
        <i class="dv-screw dv-screw-bottom"></i>
      </div>`).join('');

    // The radio: M451 rows, a scribble strip (symbol + full word) beside its latching key.
    const chosen = this.deviceAt(this.selected);
    const on = !!status?.available;
    const tool = (id: string, symbol: string, word: string, lit: boolean, enabled: boolean, screen = word, tip = word) =>
      `<div class="dv-row${lit ? ' dv-live' : ''}${enabled ? '' : ' bt-off'}"><span class="dv-strip bt-dm-strip" title="${tip}">${dotName(screen, 8, 'bt-dm', 'blue')}<span class="bt-sym" hidden>${symbol}</span></span><button type="button" class="dv-sq" data-bt="${id}" aria-pressed="${lit}" ${enabled ? '' : 'disabled'} aria-label="${word}"></button></div>`;
    this.element.querySelector('#btTools')!.innerHTML = `
      <div class="dv-m498-top"><span>WBS</span><i class="dv-screw"></i><span>M498</span></div><div class="wbs-mod-does">BLUETOOTH</div>
      <div class="bt-half"><div class="dv-m498-body">
        ${tool('scan', '🔍', 'Scan', !!status?.scanning, on && !!status?.controller?.powered)}
        ${away ? tool('power', '⏻', 'Radio', false, false, 'NO TAP', 'The TAP is not running on this machine') : tool('power', '⏻', 'Radio', !!status?.controller?.powered, on)}
        ${tool('pair', '🔗', 'Pair', !!chosen?.paired, on && !!chosen)}
        ${tool('trust', '✔', 'Trust', !!chosen?.trusted, on && !!chosen)}
        ${tool('forget', '✖', 'Forget', false, on && !!chosen && (chosen.paired || chosen.trusted))}
      </div></div>
      <div class="bt-half bt-devs"><div class="dv-m498-body">${first.length ? first.join('') : empty ? `<div class="dv-empty">${empty}</div>` : ''}</div></div>
      <i class="dv-screw dv-screw-bottom"></i>`;
  }
}
