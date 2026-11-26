/** Contract every action module implements. */
export interface Action {
  /** Unique and stable; settings will refer to actions by it. */
  id: string;
  /** Shown as the tooltip and read by screen readers. */
  label: string;
  /** Inner markup of a 24x24 SVG, drawn with strokes in the text colour. */
  icon: string;
  run(): Promise<void>;
  /** Unavailable actions are left out of the menu instead of failing. */
  isAvailable(): Promise<boolean>;
}
