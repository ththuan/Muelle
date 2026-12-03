import type { CSSProperties, ReactNode } from "react";
import type { Appearance, DockDensity, DockPosition, GenieSpeed, IslandStyle, MascotCharacter } from "./config";
import { MASCOT_PALETTE, MASCOT_SPRITES } from "./mascots";
import claudeLogo from "./assets/usage/claude.svg";
import codexLogo from "./assets/usage/codex.svg";
import downloadsIcon from "./assets/icons/downloads.webp";
import explorerIcon from "./assets/icons/file-explorer.webp";
import trashIcon from "./assets/icons/recycle-bin.webp";

const PATHS = {
  size: <><rect x="3" y="9" width="6" height="6" rx="1.5" /><rect x="13" y="5" width="9" height="14" rx="2" /></>,
  magnification: <><circle cx="10" cy="10" r="6" /><path d="m15 15 5 5M7 10h6m-3-3v6" /></>,
  hide: <><path d="M3 9V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v4M3 15v4a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-4M8 12h8m-3-3 3 3-3 3" /></>,
  bounce: <><rect x="8" y="9" width="8" height="8" rx="2" /><path d="m9 5 3-3 3 3M12 2v5M6 21h12" /></>,
  mascot: <><path d="M6 13a6 6 0 0 0 12 0v-2H6zM8 11V7m8 4V7M4 9l-2-3m18 3 2-3M6 13H3m15 0h3M6 16l-3 3m15-3 3 3" /><circle cx="8" cy="6" r="1" /><circle cx="16" cy="6" r="1" /></>,
  indicators: <><rect x="3" y="4" width="7" height="10" rx="2" /><rect x="14" y="4" width="7" height="10" rx="2" /><circle cx="6.5" cy="19" r="1" fill="currentColor" /><circle cx="17.5" cy="19" r="1" fill="currentColor" /></>,
  recents: <><path d="M4 10a8 8 0 1 1 1 8M4 4v6h6m2-3v5l3 2" /></>,
  jumpList: <><rect x="4" y="3" width="16" height="18" rx="2" /><path d="M8 7h5M8 11h8M8 14.5h8M8 18h8" /></>,
  folder: <path d="M3 7V5a2 2 0 0 1 2-2h5l2 3h7a2 2 0 0 1 2 2v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7Z" />,
  windows: <><rect x="3" y="3" width="13" height="11" rx="2" /><path d="M8 17v2a2 2 0 0 0 2 2h9a2 2 0 0 0 2-2v-9a2 2 0 0 0-2-2" /><path d="M6 7h7" /></>,
  genie: <><path d="M4 4h16v9c0 4-8 3-8 7M4 4v9c0 4 8 3 8 7M9 21h6M7 8h10" /></>,
  menu: <><rect x="3" y="4" width="18" height="16" rx="2" /><path d="M3 9h18m-5-3h2M6 6h1" /></>,
  music: <><path d="M9 17V5l12-2v12M9 9l12-2" /><ellipse cx="6" cy="18" rx="3" ry="2" /><ellipse cx="18" cy="16" rx="3" ry="2" /></>,
  ai: <><path d="m12 2 2.6 7.4L22 12l-7.4 2.6L12 22l-2.6-7.4L2 12l7.4-2.6z" /></>,
  headphones: <><path d="M4 14v-3a8 8 0 0 1 16 0v3" /><rect x="3" y="12" width="4" height="8" rx="2" /><rect x="17" y="12" width="4" height="8" rx="2" /></>,
  start: <><path d="M12 3v9M6 5a9 9 0 1 0 12 0" /></>,
  language: <><circle cx="12" cy="12" r="10" /><ellipse cx="12" cy="12" rx="4" ry="10" /><path d="M2 12h20" /></>,
  updates: <><path d="M20 8a8 8 0 0 0-14-3L3 8m0-5v5h5m-4 8a8 8 0 0 0 14 3l3-3m-5 0h5v5" /></>,
  reset: <><path d="M3 10a9 9 0 1 1 1 8M3 4v6h6" /></>,
  add: <><circle cx="12" cy="12" r="9" /><path d="M12 8v8m-4-4h8" /></>,
  clock: <><circle cx="12" cy="12" r="9" /><path d="M12 7v5l3 2" /></>,
  star: <path d="m12 3 2.8 5.7 6.2.9-4.5 4.4 1 6.2-5.5-2.9-5.5 2.9 1-6.2L3 9.6l6.2-.9z" />,
  external: <><path d="M14 3h7v7m0-7L10 14M10 3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-5" /></>,
} satisfies Record<string, ReactNode>;

export function SettingIcon({ name, size = 18 }: { name: keyof typeof PATHS; size?: number }) {
  return <svg viewBox="0 0 24 24" width={size} height={size} fill={name === "star" ? "#f5c344" : "none"} stroke={name === "star" ? "#d69b16" : "currentColor"} strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">{PATHS[name]}</svg>;
}

const MINI_ICONS = <><i /><i /><i /><i /><i /></>;

const DENSITY_PREVIEW_SPACING = {
  compact: { gap: 3, padding: 2.25 },
  normal: { gap: 4.5, padding: 3.375 },
  spacious: { gap: 6, padding: 4.5 },
} satisfies Record<DockDensity, CSSProperties>;

/** A closer view for comparing spacing, independent of the desktop layout. */
export function DockDensityPreview({ density }: { density: DockDensity }) {
  return <span className="preview-density">
    <span className="preview-dock" data-density={density}
      style={DENSITY_PREVIEW_SPACING[density]}>{MINI_ICONS}</span>
  </span>;
}

/** Illustrations only: no window capture, network, timers or animation loop. */
export function DockPreview({ position, iconSize, wallpaper, density = "normal" }: { position: DockPosition; iconSize: number; wallpaper: string | null; density?: DockDensity }) {
  return <span className="preview-screen">
    {wallpaper ? <img className="preview-wallpaper" src={wallpaper} alt="" /> : null}
    <span className="preview-topbar"><i /><i /><i /></span>
    <span className="preview-window"><i /><i /><i /></span>
    <span className="preview-dock" data-position={position} data-density={density}
      style={{ "--mini-icon": `${6 + (iconSize - 32) / 16}px` } as CSSProperties}>{MINI_ICONS}</span>
  </span>;
}

type Theme = Exclude<Appearance, "auto">;

/** One theme's bar and dock over the wallpaper. Each layer carries its own
 * wallpaper: a clipped layer cannot blur what lies outside it. */
function ThemeLayer({ theme, wallpaper, half, dark }: { theme: Theme; wallpaper: string | null; half?: boolean; dark?: boolean }) {
  return <span className="theme-layer" data-theme={theme} data-half={half ? "" : undefined} data-dark={dark ? "" : undefined}>
    {wallpaper ? <img className="preview-wallpaper" src={wallpaper} alt="" /> : null}
    <span className="theme-bar"><i /><i /><i /><b /></span>
    <span className="theme-dock">{MINI_ICONS}</span>
  </span>;
}

/** CSS material previews. Adaptive choices show both Windows palettes. */
export function ThemePreview({ appearance, wallpaper }: { appearance: Appearance; wallpaper: string | null }) {
  return <span className="preview-screen preview-theme">
    {appearance === "auto"
      ? <><ThemeLayer theme="light" wallpaper={wallpaper} /><ThemeLayer theme="dark" wallpaper={wallpaper} half /></>
      : appearance === "frosted" || appearance === "liquidGlass"
      ? <><ThemeLayer theme={appearance} wallpaper={wallpaper} /><ThemeLayer theme={appearance} wallpaper={wallpaper} half dark /></>
      : <ThemeLayer theme={appearance} wallpaper={wallpaper} />}
  </span>;
}

/** Preview pixels per sprite cell: every mascot at the same scale, as in the dock. */
const MASCOT_CELL = 2.8;

/** The dock's own mascot sprite, cell for cell, over a backdrop of its own world. */
export function MascotPreview({ character }: { character: MascotCharacter }) {
  const rows = MASCOT_SPRITES[character];
  const width = rows[0].length;
  // One rect per run of equal cells keeps the SVG small.
  const runs: { x: number; y: number; length: number; fill: string }[] = [];
  rows.forEach((row, y) => {
    for (let x = 0; x < row.length;) {
      let end = x + 1;
      while (end < row.length && row[end] === row[x]) end += 1;
      const fill = MASCOT_PALETTE[row[x]];
      if (fill) runs.push({ x, y, length: end - x, fill });
      x = end;
    }
  });
  return <span className="preview-screen preview-screen-mascot" data-character={character}>
    <svg className="preview-mascot" viewBox={`0 0 ${width} ${rows.length}`} shapeRendering="crispEdges"
      style={{ height: `${rows.length * MASCOT_CELL}px` }}>
      {runs.map((run) => <rect key={`${run.x}-${run.y}`} x={run.x} y={run.y} width={run.length} height={1} fill={run.fill} />)}
    </svg>
  </span>;
}

/** A miniature menu bar: the app's name, status icons and the clock. */
function MiniBar({ className }: { className?: string }) {
  return <span className={className ? `mini-bar ${className}` : "mini-bar"}>
    <b className="mini-bar-app" />
    <span className="mini-bar-status"><i /><i /><i /><b /></span>
  </span>;
}

/** What plays, as the island shows it: cover, title and a waveform. */
function NowPlaying() {
  return <>
    <span className="preview-album"><svg viewBox="0 0 16 16"><path d="M6 11V4l6-1v7M6 6l6-1" /><ellipse cx="4" cy="12" rx="2" ry="1.5" /><ellipse cx="10" cy="11" rx="2" ry="1.5" /></svg></span>
    <span className="bar-song"><i /><i /></span>
    <span className="bar-wave"><i /><i /><i /><i /></span>
  </>;
}

/** The notch hangs from the bar's top edge, curving into it; the bubbles
 * sit inside the bar, one for the music and one for the AI limits. */
export function IslandPreview({ style, wallpaper }: { style: IslandStyle; wallpaper: string | null }) {
  return <span className="preview-screen preview-screen-island" data-style={style}>
    {wallpaper ? <img className="preview-wallpaper" src={wallpaper} alt="" /> : null}
    <MiniBar />
    {style === "notch"
      ? <span className="island-notch">
        <svg viewBox="0 0 140 26" preserveAspectRatio="none"><path d="M0 0h140c-7 0-9 3-9 8v8c0 6-4 10-10 10H19C13 26 9 22 9 16V8C9 3 7 0 0 0z" /></svg>
        <span className="island-content"><NowPlaying /></span>
      </span>
      : <span className="island-bubbles">
        <span className="island-bubble"><NowPlaying /></span>
        <span className="island-bubble"><img src={claudeLogo} alt="" /><b>40%</b></span>
      </span>}
    <span className="preview-window island-window"><i /><i /><i /></span>
  </span>;
}

export function SpeedPreview({ speed }: { speed: GenieSpeed }) {
  return <svg className="preview-speed" viewBox="0 0 120 48" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
    <rect x="20" y="4" width="36" height="24" rx="4" opacity=".65" /><path d="M20 11h36" opacity=".35" />
    <path d="M63 16c17 0 7 23 23 23m-5-4 5 4-5 3" stroke="var(--accent)" />
    {speed !== "normal" ? <path d="M12 12H5m7 6H2m10 6H5" opacity=".4" /> : null}
    {speed === "faster" ? <path d="M8 6H3m5 24H3" opacity=".25" /> : null}
    <rect x="88" y="34" width="16" height="10" rx="2" fill="var(--accent)" stroke="none" />
  </svg>;
}

/* ---------------------------------------------------------------- Menu bar
 * Small pictures of what each option adds, drawn as the bar draws it: a dark
 * glass strip with white type. Static: no timers, data or system reads. */

/** A slice of the menu bar holding `children`. */
function BarStrip({ children }: { children: ReactNode }) {
  return <span className="bar-strip">{children}</span>;
}

const BAR_ICONS = {
  mouse: <><rect x="6" y="2.5" width="12" height="19" rx="6" /><path d="M12 2.5v6" /></>,
  headset: <><path d="M4 15v-3a8 8 0 0 1 16 0v3" /><rect x="3.5" y="13" width="3.5" height="6" rx="1.5" /><rect x="17" y="13" width="3.5" height="6" rx="1.5" /><path d="M18.8 19c0 2-2 3-5 3" /><circle cx="12.5" cy="22" r="1.4" /></>,
  bell: <><path d="M6 16V11a6 6 0 0 1 12 0v5l1.5 2h-15z" /><path d="M10 20.5a2 2 0 0 0 4 0" /></>,
  start: <><rect x="4" y="4" width="7" height="7" rx="1" /><rect x="13" y="4" width="7" height="7" rx="1" /><rect x="4" y="13" width="7" height="7" rx="1" /><rect x="13" y="13" width="7" height="7" rx="1" /></>,
} satisfies Record<string, ReactNode>;

function BarIcon({ name }: { name: keyof typeof BAR_ICONS }) {
  return <svg className="bar-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">{BAR_ICONS[name]}</svg>;
}

/** The island with a song playing. */
export function MusicTilePreview() {
  return <BarStrip>
    <span className="bar-pill">
      <span className="preview-album"><svg viewBox="0 0 16 16"><path d="M6 11V4l6-1v7M6 6l6-1" /><ellipse cx="4" cy="12" rx="2" ry="1.5" /><ellipse cx="10" cy="11" rx="2" ry="1.5" /></svg></span>
      <span className="bar-song"><i /><i /></span>
      <span className="bar-wave"><i /><i /><i /><i /></span>
    </span>
  </BarStrip>;
}

/** Two providers' limits with their own logos and rings, as the island shows them. */
export function UsageTilePreview() {
  const ring = (used: number, color: string) => <svg className="bar-ring" viewBox="0 0 20 20">
    <circle cx="10" cy="10" r="7.5" fill="none" stroke="currentColor" strokeOpacity=".22" strokeWidth="2.6" />
    <circle cx="10" cy="10" r="7.5" fill="none" stroke={color} strokeWidth="2.6" strokeLinecap="round"
      strokeDasharray={`${(used / 100) * 47.1} 47.1`} transform="rotate(-90 10 10)" />
  </svg>;
  return <BarStrip>
    <span className="bar-item"><img className="bar-logo" src={claudeLogo} alt="" /><b>40%</b>{ring(40, "#d97757")}</span>
    <span className="bar-item"><img className="bar-logo" src={codexLogo} alt="" /><b>57%</b>{ring(57, "#7fb2ff")}</span>
  </BarStrip>;
}

/** A mouse and headphones with their charge, as in the bar. */
export function AccessoriesTilePreview() {
  return <BarStrip>
    <span className="bar-item"><BarIcon name="mouse" /><b>82%</b></span>
    <span className="bar-item"><BarIcon name="headset" /><b>64%</b></span>
  </BarStrip>;
}

/** CPU and memory over upload and download, as two tight columns. */
export function MonitorTilePreview() {
  return <BarStrip>
    <span className="bar-columns">
      <span><b>CPU</b> 39%</span><span><b>↑</b> 5 KB/s</span>
      <span><b>RAM</b> 83%</span><span><b>↓</b> 3 KB/s</span>
    </span>
  </BarStrip>;
}

/** The bell at the bar's end, after the clock. */
export function NotificationsTilePreview() {
  return <BarStrip>
    <span className="bar-item bar-clock"><b>10:56</b></span>
    <span className="bar-item bar-bell"><BarIcon name="bell" /><i /></span>
  </BarStrip>;
}

/** Two displays, each with its bar. */
export function DisplaysTilePreview() {
  const screen = (wide: boolean) => <span className="mini-display" data-wide={wide ? "" : undefined}>
    <span className="mini-display-bar"><i /><i /></span>
  </span>;
  return <span className="mini-displays">{screen(false)}{screen(true)}</span>;
}

export type HidingMode = "visible" | "automatic" | "intelligent";

/** How the bar or the dock hides: always there; gone until the pointer
 * reaches its edge; gone only while a window reaches under it. */
export function HidingPreview({ mode, target, wallpaper }: { mode: HidingMode; target: "bar" | "dock"; wallpaper: string | null }) {
  return <span className="preview-screen preview-hiding" data-mode={mode} data-target={target}>
    {wallpaper ? <img className="preview-wallpaper" src={wallpaper} alt="" /> : null}
    {target === "bar"
      ? <MiniBar className="hiding-subject" />
      : <span className="preview-dock hiding-subject" data-position="bottom" style={{ "--mini-icon": "6px" } as CSSProperties}>{MINI_ICONS}</span>}
    <span className="preview-window hiding-window"><i /><i /><i /></span>
    {mode === "automatic" ? <svg className="hiding-pointer" viewBox="0 0 12 16"><path d="M1 1v12l3.2-3 2.3 5 2-.9-2.2-4.9H10z" /></svg> : null}
  </span>;
}

/** A fixed dock item with its own icon, as the dock shows it. */
export function DockItemPreview({ item }: { item: "start" | "explorer" | "downloads" | "trash" }) {
  if (item === "start") {
    return <svg className="dock-item" viewBox="0 0 48 48" aria-hidden="true">
      <defs><linearGradient id="start-tile" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stopColor="#52b8ff" /><stop offset="1" stopColor="#0a63d6" /></linearGradient></defs>
      {[[4, 4], [25, 4], [4, 25], [25, 25]].map(([x, y]) => <rect key={`${x}-${y}`} x={x} y={y} width="19" height="19" rx="2.5" fill="url(#start-tile)" />)}
    </svg>;
  }
  const icon = item === "explorer" ? explorerIcon : item === "downloads" ? downloadsIcon : trashIcon;
  return <img className="dock-item" src={icon} alt="" />;
}
