/** Contract every action module implements (see Phase 2). */
export interface Action {
  id: string;
  label: string;
  icon: string;
  run(): Promise<void>;
  isAvailable(): Promise<boolean>;
}
