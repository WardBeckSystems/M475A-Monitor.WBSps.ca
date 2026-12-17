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
 * - BT: the keys of the radio. SCAN (lit while it scans, stops after 60 s), RADIO (power), and PAIR, TRUST, FORGET
 *   for the selected device.
 *
 * Devices with no name (BLE beacons heard only as an address) are not shown.
 */

import { dotName } from '../../src/views/xtm/lib/dot-name';
import { registerApiHover, type ApiTarget } from '../../src/app/api-hover';
import { shownEvery } from '../../src/modules/visible-loop';
import { tapBase } from '../../src/core/tap-base';

/** The Tap's address. */
const DAEMON = tapBase();
/** The poll interval, in ms. */
const POLL_MS = 1500;

/** Escapes text for HTML. Why: device names come from the air and go into innerHTML. */
const esc = (v: unknown) =>
  String(v ?? '').replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]!));
/** Gives a hue (0 … 359) from a text. Why: each device gets its own colour. */
const hueOf = (t: string) => { let h = 0; for (const c of t) h = (h * 31 + c.charCodeAt(0)) % 360; return h; };

/** The BlueZ icons: a symbol and a word for each. */
const KIND: Record<string, [string, string]> = {
  'audio-headset': ['🎧', 'headset'], 'audio-headphones': ['🎧', 'headphones'], 'audio-card': ['🔊', 'speaker'],
  'audio-speakers': ['🔊', 'speaker'], 'input-keyboard': ['⌨', 'keyboard'], 'input-mouse': ['🖱', 'mouse'],
  'input-gaming': ['🎮', 'game pad'], 'input-tablet': ['✎', 'tablet'], phone: ['📱', 'phone'], computer: ['💻', 'computer'],
  'camera-video': ['📷', 'camera'], printer: ['🖨', 'printer'], 'network-wireless': ['📶', 'network'],
};
/** Gives the symbol and the word of a device's kind. */
const kind = (d: any): [string, string] => KIND[d.icon] ?? (d.audio ? ['🔊', 'audio'] : ['ᛒ', d.icon ? String(d.icon).replace(/-/g, ' ') : 'device']);

/** The Bluetooth modules in a bay. Why: monitor-view.ts builds one after the M475As. */
export class BluetoothView {
  private stopTimer: (() => void) | null = null;
  private d: any = null;
  private online: boolean | null = null;
  private sel = '';
  private key = '';
  private busy = new Set<string>();

  constructor(private el: HTMLElement) {}

  /** Each Bluetooth view on the page, for the one API card resolver (src/app/api-hover.ts). */
  private static live = new Set<BluetoothView>();
  private static hovering = false;

  /** Gives the Audio Tap call of a Bluetooth key, for the card that a resting pointer opens. */
  private apiOf(el: Element): ApiTarget | null {
    if (!el.closest('#btTools, #btDevices') || !this.el.contains(el)) return null;
    const h = el as HTMLElement;
    const d = this.d;
    const module = 'M498 Bluetooth';
    const does = 'The TAP\'s Bluetooth (bluetoothctl): the radio, a scan for devices around it, and each device connected, paired, trusted or forgotten';
    const yes = (v: unknown) => (v ? 'yes' : 'no');
    const post = (control: string, value: string, range: string, body: Record<string, unknown>, f: string): ApiTarget =>
      ({ module, does, control, value, range, method: 'POST', path: '/api/bluetooth', body, read: `/api/bluetooth → ${f}` });
    // The strip of a radio row shows the call of its key.
    const tool = h.matches('[data-bt]') ? h.dataset.bt : h.matches('#btTools .dv-row') ? h.querySelector<HTMLElement>('[data-bt]')?.dataset.bt : undefined;
    if (tool) {
      if (tool === 'scan') return post('SCAN', d?.scanning ? 'scanning' : 'off', 'true | false (a scan stops itself after 60 s)', { scan: !d?.scanning }, 'scanning');
      if (tool === 'power') return post('RADIO', d?.controller?.powered ? 'on' : 'off', 'true | false', { power: !d?.controller?.powered }, 'controller.powered');
      const s = this.dev(this.sel);
      const address = this.sel || 'AA:BB:CC:DD:EE:FF';
      const name = s ? `${tool.toUpperCase()} ${s.name}` : tool.toUpperCase();
      const at = `devices[address="${address}"]`;
      if (tool === 'pair') return post(name, s ? yes(s.paired) : 'no device chosen', 'action: pair (trusts it first)', { address, action: 'pair' }, `${at}.paired`);
      if (tool === 'trust') return post(name, s ? yes(s.trusted) : 'no device chosen', 'action: trust | untrust', { address, action: s?.trusted ? 'untrust' : 'trust' }, `${at}.trusted`);
      if (tool === 'forget') return post(name, s ? `paired ${yes(s.paired)}, trusted ${yes(s.trusted)}` : 'no device chosen', 'action: forget (bluetoothctl remove)', { address, action: 'forget' }, at);
      return null;
    }
    const key = h.matches('#btDevices [data-key]') ? h.dataset.key : undefined;
    if (key) {
      const x = this.dev(key);
      return post(x?.name ?? key, x?.connected ? 'connected' : 'not connected', 'action: connect (trusts and pairs first) | disconnect',
        { address: key, action: x?.connected ? 'disconnect' : 'connect' }, `devices[address="${key}"].connected`);
    }
    const row = h.matches('#btDevices [data-row]') ? h.dataset.row : undefined;
    if (row) {
      const x = this.dev(row);
      return { module, does, control: x?.name ?? row, value: this.sel === row ? 'chosen' : 'not chosen', range: `${row}${x?.paired ? ' · paired' : ''}${x?.trusted ? ' · trusted' : ''}`,
        method: 'LOCAL', path: 'chooses the device PAIR, TRUST and FORGET act on' };
    }
    return null;
  }

  /** Puts its modules in `this.el`, a bay (in the MONITORING rack, after the M475As), and starts the poll. */
  build(): this {
    BluetoothView.live.add(this);
    if (!BluetoothView.hovering) {
      BluetoothView.hovering = true;
      registerApiHover((el) => {
        for (const v of BluetoothView.live) {
          if (!v.el.isConnected) continue;
          const t = v.apiOf(el);
          if (t) return t;
        }
        return null;
      });
    }
    this.el.classList.add('dv-cols', 'bt-bay');
    this.el.insertAdjacentHTML('beforeend', `
        <i class="wbs-spacer" aria-hidden="true"></i>
        <section class="dv-m498 bt-tools" aria-label="Bluetooth radio" id="btTools"></section>
        <section class="dv-rack" aria-label="More Bluetooth devices" id="btDevices"></section>`);
    this.el.addEventListener('click', (e) => this.click(e));
    this.stopTimer?.();
    this.stopTimer = shownEvery(this.el, POLL_MS, () => this.poll()); // Lazy: only while on screen.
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
      .then((r) => (r.ok ? r.json() : Promise.reject(r.status)))
      .then((d) => { this.online = true; this.d = d; this.render(); })
      .catch(() => { this.online = false; this.d = null; this.render(); });
  }

  /** Sends a POST /api/bluetooth. `busy`: the key that stays dashed until the state comes back. */
  private post(body: unknown, busy = ''): void {
    if (busy) { this.busy.add(busy); this.key = ''; this.render(); }
    fetch(`${DAEMON}/api/bluetooth`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) })
      .then((r) => r.json())
      .then((d) => { if (!d?.error) this.d = d; else console.warn('[Bluetooth]', d.error); })
      .catch((err) => console.warn('[Bluetooth]', err))
      .finally(() => {
        // Pair and connect take seconds: the key stays dashed until the state comes back.
        window.setTimeout(() => { this.busy.delete(busy); this.key = ''; this.poll(); }, busy ? 9000 : 0);
        this.key = '';
        this.render();
      });
  }

  /** Handles a click: a device key, a strip (select), or a radio key. */
  private click(e: Event): void {
    const t = e.target as HTMLElement;
    const tool = t.closest<HTMLElement>('[data-bt]')?.dataset.bt;
    const d = this.d;
    if (tool && d) {
      if (tool === 'scan') this.post({ scan: !d.scanning });
      else if (tool === 'power') this.post({ power: !d.controller?.powered });
      else if (this.sel) this.post({ address: this.sel, action: tool === 'trust' && this.dev(this.sel)?.trusted ? 'untrust' : tool }, this.sel);
      if (tool === 'forget') this.sel = '';
      return;
    }
    const key = t.closest<HTMLElement>('#btDevices [data-key]')?.dataset.key;
    if (key) {
      const dev = this.dev(key);
      if (dev) this.post({ address: key, action: dev.connected ? 'disconnect' : 'connect' }, key);
      return;
    }
    const row = t.closest<HTMLElement>('[data-row]')?.dataset.row;
    if (row) { this.sel = this.sel === row ? '' : row; this.key = ''; this.render(); }
  }

  /** Gives the device at address `a` from the last status. */
  private dev(a: string): any {
    return (this.d?.devices ?? []).find((x: any) => x.address === a);
  }

  /** Draws the radio and the device strips on M498 modules (8 devices for each module). */
  private render(): void {
    const d = this.d;
    const key = JSON.stringify([this.online, d?.available, d?.reason, d?.scanning, d?.controller, d?.devices, this.sel, [...this.busy]]);
    if (key === this.key) return;
    this.key = key;
    const devs: any[] = (d?.devices ?? []).filter((x: any) => x.named);
    if (this.sel && !devs.some((x) => x.address === this.sel)) this.sel = '';
    // The Tap is away: the radio's screen says NO TAP (the M475A's words, XTM#54). The sentence is only its tooltip.
    const away = this.online === false;
    const empty = away ? ''
      : d && !d.available ? esc(d.reason ?? 'No Bluetooth') : d?.scanning ? 'Scanning…' : 'Press SCAN';

    // One M498 for each 8 devices. More devices give more modules.
    const rows = devs.map((x) => {
      const [sym, word] = kind(x);
      const sub = [word, x.rssi != null ? `${x.rssi} dBm` : '', x.battery != null ? `${x.battery}%` : ''].filter(Boolean).join(' · ');
      const cls = `${x.connected ? ' dv-live' : ''}${this.sel === x.address ? ' dv-open' : ''}${this.busy.has(x.address) ? ' bt-busy' : ''}`;
      return `<div class="dv-row${cls}" data-row="${esc(x.address)}"><span class="dv-strip bt-dm-strip" style="--dv-name-hue:${hueOf(String(x.name).slice(0, 10).toLowerCase())}${x.paired ? ';--dv-ch-hue:210' : ''}" title="${esc(x.name)} · ${esc(x.address)}${x.paired ? ' · paired' : ''}${x.trusted ? ' · trusted' : ''}">
          ${dotName(`${String(x.name)}`, 14, 'bt-dm', 'blue')}${dotName(sub, 20, 'bt-dm bt-dm-sub', 'blue')}<span class="bt-sym" hidden>${sym}</span>
        </span><button type="button" class="dv-sq" data-key="${esc(x.address)}" aria-pressed="${!!x.connected}" aria-label="${x.connected ? 'Disconnect' : 'Connect'} ${esc(x.name)}"></button></div>`;
    });
    // One module (user, 2026-12-05: "the blue tooth should be a top and bottom half of one module"): the radio on the
    // top half, the first HALF devices on the bottom. For each 8 more devices, one more M498 of 8.
    const HALF = 5;
    const first = rows.slice(0, HALF);
    const chunks: string[][] = [];
    for (let i = HALF; i < rows.length; i += 8) chunks.push(rows.slice(i, i + 8));
    this.el.querySelector('#btDevices')!.innerHTML = chunks.map((c, i) => `<div class="dv-m498">
        <div class="dv-m498-top"><span>WBS</span><i class="dv-screw"></i><span>M498</span></div><div class="wbs-mod-does">BLUETOOTH ${i + 2}</div>
        <div class="dv-m498-body">${c.join('')}</div>
        <i class="dv-screw dv-screw-bottom"></i>
      </div>`).join('');

    // The radio: M451 rows, a scribble strip (symbol + full word) beside its latching key.
    const s = this.dev(this.sel);
    const on = !!d?.available;
    const tool = (id: string, sym: string, word: string, lit: boolean, enabled: boolean, screen = word, tip = word) =>
      `<div class="dv-row${lit ? ' dv-live' : ''}${enabled ? '' : ' bt-off'}"><span class="dv-strip bt-dm-strip" title="${tip}">${dotName(screen, 8, 'bt-dm', 'blue')}<span class="bt-sym" hidden>${sym}</span></span><button type="button" class="dv-sq" data-bt="${id}" aria-pressed="${lit}" ${enabled ? '' : 'disabled'} aria-label="${word}"></button></div>`;
    this.el.querySelector('#btTools')!.innerHTML = `
      <div class="dv-m498-top"><span>WBS</span><i class="dv-screw"></i><span>M498</span></div><div class="wbs-mod-does">BLUETOOTH</div>
      <div class="bt-half"><div class="dv-m498-body">
        ${tool('scan', '🔍', 'Scan', !!d?.scanning, on && !!d?.controller?.powered)}
        ${away ? tool('power', '⏻', 'Radio', false, false, 'NO TAP', 'The TAP is not running on this machine') : tool('power', '⏻', 'Radio', !!d?.controller?.powered, on)}
        ${tool('pair', '🔗', 'Pair', !!s?.paired, on && !!s)}
        ${tool('trust', '✔', 'Trust', !!s?.trusted, on && !!s)}
        ${tool('forget', '✖', 'Forget', false, on && !!s && (s.paired || s.trusted))}
      </div></div>
      <div class="bt-half bt-devs"><div class="dv-m498-body">${first.length ? first.join('') : empty ? `<div class="dv-empty">${empty}</div>` : ''}</div></div>
      <i class="dv-screw dv-screw-bottom"></i>`;
  }
}
