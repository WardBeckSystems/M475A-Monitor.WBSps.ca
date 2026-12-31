/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * What the control room faces share: the shape of the Tap's answer, the POST, and the small sums.
 *
 * Why: the room module (room-module.ts) and the row of HEAR and loudspeaker keys (preselect-row.ts) send the same
 * bodies to POST /api/headphones and read the same keys of GET /api/headphones (Monitor rust/headphones:
 * control_room.rs, preselect.rs, checks.rs; XTM (Ward-Beck XTM console) issue 436).
 */

/** One HEAR key of the Tap: its flow, the label of the flow and whether the flow is there now. */
export interface PreselectState { flow: string; label: string; there: boolean }

/** The control room of the Tap (`control_room` in GET /api/headphones): two pairs of loudspeakers and the controls of pair A. */
export interface ControlRoomState {
  /** Loudspeaker A is picked. */
  set: boolean;
  /** The hardware output (sink) of each pair; "": not picked. */
  a: string; b: string;
  /** The pair that the operator chose, and the pair that plays now (the other one when the chosen pair is unplugged). */
  playing: 'a' | 'b'; playing_now: 'a' | 'b' | null;
  there: { a: boolean; b: boolean };
  trim_a_db: number; trim_b_db: number; trim_range?: [number, number];
  level: number; source: string; preselect: number; mute: boolean; dim: boolean; mono: boolean;
  cut_left: boolean; cut_right: boolean; invert_right: boolean; checks: boolean;
}

/** The keys of one target of the check and HEAR keys: the control room or the Cue/HP headphones. */
export interface CheckState { preselect?: number; mono: boolean; cut_left?: boolean; cut_right?: boolean; invert_right?: boolean; checks?: boolean }

/** The four checks: the key of the Tap, the words on the key, the words of the footer mark, and what the key does. */
export const CHECKS: readonly (readonly [key: 'mono' | 'cut_left' | 'cut_right' | 'invert_right', legend: string, mark: string, title: string])[] = [
  ['mono', 'MONO', 'MONO', 'Left + right on both sides (with the polarity turned: the difference)'],
  ['cut_left', 'CUT L', 'CUT L', 'The left loudspeaker is silent'],
  ['cut_right', 'CUT R', 'CUT R', 'The right loudspeaker is silent'],
  ['invert_right', 'Ø R', 'Ø R', 'The polarity of the right side is turned'],
];

/** Gives the words of the checks that are on, for a mark such as CHECK: CUT L. None on: an empty list. */
export const checkWords = (state: CheckState | null | undefined): string[] => (state ? CHECKS.filter(([key]) => !!state[key]).map(([, , mark]) => mark) : []);

/**
 * Sends a change to POST /api/headphones and gives the Tap's new state. It throws with the reason in words: the Tap
 * did not answer in 3 seconds, or the Tap refused ("the TAP said HEAR 2 has no source").
 *
 * Why: an on-air key lights only from the Tap's answer, and a refusal must be shown with the Tap's own words.
 */
export async function monitorPost<Reply>(daemonUrl: string, body: Record<string, unknown>): Promise<Reply> {
  const response = await fetch(`${daemonUrl}/api/headphones`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body), signal: AbortSignal.timeout(3000) })
    .catch(() => { throw new Error('TAP did not answer'); });
  const reply = await response.json().catch(() => null);
  if (!response.ok || !reply || reply.error) throw new Error(reply?.error ? `the TAP said ${reply.error}` : `the TAP answered ${response.status}`);
  return reply as Reply;
}

/**
 * Gives the one level that two wheels in a row make: the Tap's wheel and the page's wheel (each 0 … 1, 60 decibels
 * of travel, the bottom off). The decibels of the two add.
 *
 * Why: when the Speakers become loudspeaker A, the page's level joins the Tap's one time, so nothing jumps and from
 * then on one wheel sets the level.
 */
export function joinLevels(tapLevel: number, pageLevel: number): number {
  if (tapLevel <= 0.001 || pageLevel <= 0.001) return 0;
  return Math.max(0, Math.min(1, Math.round((tapLevel + pageLevel - 1) * 1000) / 1000));
}

/** Gives the trims that the list offers, in decibels: 0 down to the lowest trim in whole steps, and the trim now. */
export function trimChoices(current: number, lowest = -20): number[] {
  const steps = Array.from({ length: Math.abs(lowest) + 1 }, (_, step) => (step === 0 ? 0 : -step));
  return steps.includes(current) ? steps : [...steps, current].sort((first, second) => second - first);
}
