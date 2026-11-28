/** The menu's groups, in the order they appear. An action joins one by naming it. */
export interface ActionGroup {
  id: string;
  label: string;
  /** Inner markup of a 24x24 SVG, drawn with strokes in the text colour. */
  icon: string;
  /** `ring` fans the actions out like the menu; `list` opens a panel with names. */
  style: "ring" | "list";
}

export const groups: ActionGroup[] = [
  {
    id: "capture",
    label: "Capture",
    icon: '<path d="M4 8a2 2 0 0 1 2-2h2l1.5-2h5L16 6h2a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2Z"/><circle cx="12" cy="12.5" r="3.5"/>',
    style: "ring",
  },
  {
    id: "tools",
    label: "Tools",
    icon: '<path d="M14.5 5.5a4 4 0 0 0 4.9 4.9l-8.9 8.9a2.1 2.1 0 0 1-3-3l8.9-8.9a4 4 0 0 0-1.9-1.9Z"/><path d="M14.5 5.5a4 4 0 0 1 4-1.5l-2.3 2.3 1.5 1.5L20 5.5a4 4 0 0 1-.6 4.9"/>',
    style: "ring",
  },
  {
    id: "system",
    label: "System",
    icon: '<path d="M4 7h10M18 7h2M4 17h4M12 17h8"/><circle cx="16" cy="7" r="2"/><circle cx="10" cy="17" r="2"/>',
    style: "ring",
  },
  {
    id: "launch",
    label: "Launch",
    icon: '<path d="M14 4h6v6M20 4l-8 8"/><path d="M18 14v4a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4"/>',
    style: "list",
  },
];
