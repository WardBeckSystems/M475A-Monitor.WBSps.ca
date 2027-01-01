/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The words of the solo inputs of a monitor module (XTM (Ward-Beck XTM console) issue 452): what the Tap says about
 * SOLO ASSIGN and the two solo inputs, PFL (pre-fader listen) and AFL (after-fader listen), and the lines that the
 * face shows for it. The rule itself is in the Tap; this file only reads its answer.
 *
 * Why a separate file: nothing here needs a page, so the check (tools/check-listen-clear.mjs of the XTM) runs it alone.
 * Used by: solo-assign.ts (the circuit board) and headphones-module.ts (the front).
 */

/** The two solo inputs, by their names in GET /api/headphones. */
export type SoloBusName = 'pfl' | 'afl';

/**
 * "solo" of GET /api/headphones, for Cue/HP and in each output. It also has one key for each solo input, by its
 * name: the trigger of the console (a key holds that bus active).
 */
export type SoloState = Record<SoloBusName, boolean> & {
  /** What a LOGIC program asked: "off", "pfl" or "afl" (null: no request). */
  control: string | null;
  /** The bus that the module plays now (null: its own source). */
  heard: string | null;
  /** Who decided: "off", "direct", "logic" or "fallback". */
  by: string;
  /** The program asks for DIM and MUTE now. They are joined with the keys of the operator. */
  dim: boolean;
  mute: boolean;
};

/** What this file reads of one M475A in GET /api/headphones. An older Tap has neither key. */
export interface SoloAssigned { solo_assign?: string; solo?: SoloState; source?: string }

/** The three places of SOLO ASSIGN: wire name, printed name and what it does. */
export const SOLO_ASSIGNS: readonly [string, string, string][] = [
  ['off', 'OFF', 'This module never changes for a solo'],
  ['direct', 'DIRECT', 'This module follows the solo inputs by itself: PFL, else AFL'],
  ['logic', 'LOGIC', 'An ARMED program of LOGIC says what this module plays; with no program it acts as DIRECT'],
];

/**
 * Gives the line that the front of the module shows about its solo inputs, or '' when there is nothing to say.
 * `isOutput`: the M475A of a hardware output, which can have no INPUT.
 */
export function soloLine(status: SoloAssigned | null, isOutput: boolean): string {
  const solo = status?.solo;
  if (!status || !solo || !status.solo_assign || status.solo_assign === 'off') return '';
  if (isOutput && !status.source && (solo.pfl || solo.afl)) return 'NO INPUT: SOLO NOT HEARD';
  if (solo.by === 'fallback') return 'DIRECT: NO PROGRAM';
  if (solo.by !== 'logic') return '';
  const asked = [solo.mute && 'MUTE', solo.dim && 'DIM'].filter(Boolean).join(' + ');
  return asked ? `LOGIC: ${asked}` : '';
}

/** Gives the tooltip of the lamp of solo input `bus` ("pfl" or "afl"). */
export function busTitle(bus: string, status: SoloAssigned | null): string {
  const name = bus.toUpperCase(), solo = status?.solo;
  if (solo?.heard === bus) return `This module plays the console's ${name}`;
  const trigger = solo ? (solo[bus as SoloBusName] ? `${name} is active` : `${name} is not active`) : `The console's ${name} input`;
  return status?.solo_assign === 'off' ? `${trigger}: SOLO ASSIGN is OFF` : trigger;
}

/** Gives the M475A of `sink` ('' : Cue/HP) from a GET /api/headphones reply, or null. */
export function moduleOf(reply: (SoloAssigned & { outputs?: (SoloAssigned & { sink: string })[] }) | null, sink: string): SoloAssigned | null {
  if (!reply) return null;
  return sink ? reply.outputs?.find((output) => output.sink === sink) ?? null : reply;
}
