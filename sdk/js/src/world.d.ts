import type { WorldState } from "./api.js";

/** What the robot says of a thing it can't tell: never the quiet answer, so 0 people means it looked and saw nobody. */
export type Unknown = "unknown";
export declare const UNKNOWN: Unknown;

type Group = Record<string, unknown>;

/** `world/state`, each field "unknown" when the robot can't tell; null means that there is none. */
export type WorldNow = { [Field in keyof WorldState]-?: Exclude<WorldState[Field], undefined> | Unknown } & {
  here: Group | null | Unknown; turn: Group | null | Unknown; touch: Group | null | Unknown; heard: Group | null | Unknown;
  seen: Group | null | Unknown; air: Group | null | Unknown; focus: Group | null | Unknown; self: Group | null | Unknown;
  people: Group[] | Unknown; hold: Group[] | Unknown;
  news: string | null | Unknown; zone: string | null | Unknown; air_unavailable: string | null | Unknown;
  /** For how many seconds the eyes have looked without a stop; "unknown" while they don't look. */
  watching_s: number | Unknown;
  /** The names of what this robot can't tell just now; "unknown" on one that doesn't say. */
  unknown: string[] | Unknown;
};
export type WorldMe = {
  name: Unknown; character: Unknown; has: Unknown;
  language: string | null | Unknown; zone: string | null | Unknown; voice: string | null | Unknown;
};
export type InstalledApp = { app: string; title: string | null; summary: string | null; tools: Group[] | Unknown };
export type WorldCan = { apps: InstalledApp[] | Unknown; skills: Unknown };
/** An app's own words, not the robot's, and how long they still last. */
export type AppLine = { title: string; line: string; for_ms: number };
export type WorldParts = {
  me: WorldMe; can: WorldCan; known: Unknown; today: Unknown; happened: Unknown;
  apps: Record<string, AppLine> | Unknown; now: WorldNow;
};

export interface World {
  /** The moment. All "unknown" once the robot has said nothing for 3 s. */
  now(options?: { timeout?: number }): Promise<WorldNow>;
  /** Each new now(), the newest only, and one that is all "unknown" when the robot falls silent. */
  listen(options?: { seconds?: number }): AsyncGenerator<WorldNow, void, void>;
  me(): Promise<WorldMe>;
  can(): Promise<WorldCan>;
  /** What apps tell now, by app; "unknown" until a line has come, or 10 minutes have shown that there is none, and always on a robot that doesn't tell them. */
  apps(): Promise<Record<string, AppLine> | Unknown>;
  known(): Promise<Unknown>;
  today(): Promise<Unknown>;
  happened(): Promise<Unknown>;
  get(): Promise<WorldParts>;
}
