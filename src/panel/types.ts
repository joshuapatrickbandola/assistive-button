/** Mirrors `Snapshot` in `media/mod.rs`. */
export interface Snapshot {
  track: null | {
    player: string;
    title: string;
    artist: string;
    playing: boolean;
    canToggle: boolean;
    canNext: boolean;
    canPrevious: boolean;
    position: number;
    duration: number;
    art: string | null;
  };
  volume: null | { level: number; muted: boolean };
}
