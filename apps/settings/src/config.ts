import { invoke } from "@tauri-apps/api/core";

export type Language =
  | "auto"
  | "es"
  | "en"
  | "fr"
  | "zh"
  | "hi"
  | "ar"
  | "bn"
  | "pt"
  | "ru"
  | "vi";
export type IslandStyle = "notch" | "bubble";
export type GenieSpeed = "normal" | "fast" | "faster";
export type MascotCharacter =
  | "crab"
  | "cat"
  | "fox"
  | "capybara"
  | "mochi"
  | "girl"
  | "santa";
export type DockPosition = "left" | "bottom" | "right";
export type DockDensity = "compact" | "normal" | "spacious";
export type DockAutoHideSpeed = "smooth" | "normal" | "fast";
/** View of the existing two settings; saved atomically as a mutually exclusive pair. */
export type DockHidingMode = "visible" | "automatic" | "intelligent";
/** `auto` follows Windows' light or dark mode. */
export type Appearance =
  | "auto"
  | "light"
  | "dark"
  | "frosted"
  | "clear"
  | "liquidGlass";
export interface WeatherLocation {
  latitudeE2: number;
  longitudeE2: number;
  updatedAt: number;
}
export interface LocatedWeather extends WeatherLocation {
  city?: WeatherCity | null;
}
export type WeatherLocationMode = "auto" | "city";
export type WeatherTemperatureUnit = "celsius" | "fahrenheit";
export interface WeatherCity { label: string; latitudeE2: number; longitudeE2: number; timezone?: string | null }

/** Mirrors `muelle_config::Config`. */
export interface Config {
  version: number;
  pinned: string[];
  recent: string[];
  autoHide: boolean;
  smartHide: boolean;
  iconSize: number;
  magnification: boolean;
  magnifiedSize: number;
  dockPosition: DockPosition;
  dockMonitor: string | null;
  dockEdgeGap: number;
  dockDensity: DockDensity;
  dockAutoHideSpeed: DockAutoHideSpeed;
  showStart: boolean;
  showTrash: boolean;
  showDownloads: boolean;
  pinExplorer: boolean;
  genie: boolean;
  genieSpeed: GenieSpeed;
  showMinimized: boolean;
  showOtherWorkspaces: boolean;
  jumpLists: boolean;
  menuBar: boolean;
  menuBarAutoHide: boolean;
  menuBarSmartHide?: boolean;
  aiUsage: boolean;
  menuBarMusic: boolean;
  menuBarIslandStyle: IslandStyle;
  /** A bell at the right end of the menu bar that opens the notification center. */
  menuBarNotifications: boolean;
  /** What the clock opens (an app, shortcut or URI); null for the notification center. */
  menuBarClockTarget: string | null;
  accessoryBattery: boolean;
  weather?: boolean;
  weatherTemperatureUnit?: WeatherTemperatureUnit;
  weatherLocation?: WeatherLocation | null;
  weatherAutoCity?: WeatherCity | null;
  weatherLocationMode?: WeatherLocationMode;
  weatherCity?: WeatherCity | null;
  menuBarSystemMonitor?: boolean;
  /** The menu bar on every display, not only the primary one. */
  menuBarAllDisplays?: boolean;
  showIndicators: boolean;
  /** Unpinned apps appear while open; off, the Dock shows pinned apps only. */
  showOpenApps: boolean;
  showRecents: boolean;
  /** A large clock and date over the desktop wallpaper. */
  desktopClock: boolean;
  desktopClockWeekday?: boolean;
  desktopClock24Hour?: boolean;
  desktopClockSeconds?: boolean;
  desktopClockWeather?: boolean;
  desktopClockClick?: boolean;
  desktopClockAutoContrast?: boolean;
  desktopClockFontSize?: number;
  desktopClockOpacity?: number;
  desktopClockOffsetX?: number;
  desktopClockOffsetY?: number;
  bounceOnOpen: boolean;
  mascot: boolean;
  mascotCharacter?: MascotCharacter;
  mascotAlwaysVisible?: boolean;
  mascotBreakReminder?: boolean;
  checkUpdates: boolean;
  autoUpdate: boolean;
  language: Language;
  appearance: Appearance;
  /** The menu bar's own theme; null (or missing) gives it the dock's. */
  menuBarAppearance: Appearance | null;
  /** The folder shown at the right of the dock, whose contents open as a menu. */
  shortcutsFolder: string | null;
}

export const ICON_SIZE = { min: 24, max: 96 } as const;
export const DOCK_EDGE_GAP = { min: 0, max: 32 } as const;
export const MAX_MAGNIFIED_SIZE = 160;
export const DESKTOP_CLOCK_FONT = { min: 32, max: 120 } as const;
export const DESKTOP_CLOCK_OPACITY = { min: 25, max: 100 } as const;
export const DESKTOP_CLOCK_OFFSET = { min: -800, max: 800 } as const;

export const loadConfig = () => invoke<Config>("get_config");
export const takeSettingsTarget = () =>
  invoke<"weather" | null>("settings_target");
export const defaultConfig = () => invoke<Config>("default_config");
export const saveConfig = (patch: Partial<Config>, previewMascot = false) =>
  invoke<Config>("set_config", { patch, previewMascot });
export const getAutostart = () => invoke<boolean>("get_autostart");
/** Current Windows values for display only; never merge these into Config. */
export interface WindowsPreferences {
  animations: boolean;
  displays: {
    id: string;
    name: string;
    width: number;
    height: number;
    primary: boolean;
  }[];
}

let windowsPreferencesRequest: Promise<WindowsPreferences> | undefined;
/** Coalesce overlapping focus/StrictMode reads, but reread after returning from Windows Settings. */
export const loadWindowsPreferences = () =>
  windowsPreferencesRequest ??= invoke<WindowsPreferences>(
    "windows_preferences",
  )
    .finally(() => {
      windowsPreferencesRequest = undefined;
    });
export const openAnimationSettings = () =>
  invoke<void>("open_animation_settings");
export const setAutostart = (enabled: boolean) =>
  invoke<void>("set_autostart", { enabled });
/** The folder the user picks, or null if they cancel. */
export const pickFolder = (current: string | null) =>
  invoke<string | null>("pick_folder", { current });
/** Adds the picked apps or shortcuts to the Dock; resolves to how many. */
export const addDockApps = (apps: string, all: string) =>
  invoke<number>("add_dock_apps", { apps, all });
/** Saves a copy under Documents; resolves to its path. */
export const backupConfigFile = () => invoke<string>("backup_config");
/** Replaces the configuration with a picked backup, or null if cancelled. */
export const restoreConfigFile = () => invoke<Config | null>("restore_config");
/** An app or shortcut for the clock to open, or null if the user cancels. */
export const pickClockTarget = (
  current: string | null,
  apps: string,
  all: string,
) => invoke<string | null>("pick_clock_target", { current, apps, all });
export interface UpdateInfo {
  version: string;
  /** Release page with the notes, if the manifest has one. */
  notes: string | null;
}

/** Resolves to the newer version available, or null when up to date. */
export const checkUpdate = () => invoke<UpdateInfo | null>("check_update");
export const openReleaseNotes = (url: string) =>
  invoke<void>("open_release_notes", { url });
/** Fixed project URL, opened only when the user asks. */
export const openRepository = () => invoke<void>("open_repository");
export const locateWeather = (language: string) =>
  invoke<LocatedWeather>("locate_weather", { language });
export const searchWeatherCities = (query: string, language: string) =>
  invoke<WeatherCity[]>("search_weather_cities", { query, language });
export const cancelWeatherLocation = () =>
  invoke<void>("cancel_weather_location");
export const openWeatherLocationSettings = () =>
  invoke<void>("open_weather_location_settings");
export const openWeatherAttribution = () =>
  invoke<void>("open_weather_attribution");
let wallpaperRequest: Promise<string | null> | undefined;
/** Share overlapping reads, but let a later focus retry a missing/changed image. */
export const loadWallpaperPreview = () => {
  if (!wallpaperRequest) {
    const request = invoke<string | null>("wallpaper_preview").catch(() => null)
      .finally(() => {
        if (wallpaperRequest === request) wallpaperRequest = undefined;
      });
    wallpaperRequest = request;
  }
  return wallpaperRequest;
};
let wallpaperSelectionRequest: Promise<number | null> | undefined;
/** Share overlapping reads from StrictMode or quick section navigation. */
export const loadWallpaperSelection = () => {
  if (wallpaperSelectionRequest) return wallpaperSelectionRequest;
  const request = invoke<number | null>("wallpaper_selection").finally(() => {
    if (wallpaperSelectionRequest === request) {
      wallpaperSelectionRequest = undefined;
    }
  });
  wallpaperSelectionRequest = request;
  return request;
};
export const applyWallpaper = async (id: number) => {
  await invoke<void>("apply_wallpaper", { id });
  wallpaperRequest = undefined;
  wallpaperSelectionRequest = undefined;
};
export const installUpdate = () => invoke<void>("install_update");
