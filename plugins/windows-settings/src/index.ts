import { definePlugin, open, type ResultSpec } from "@spotlight/api";

interface SettingsPage {
  title: string;
  uri: string;
  searchTerms?: string[];
}

const SETTINGS_PAGES: SettingsPage[] = [
  { title: "System", uri: "system" },
  { title: "Display", uri: "display", searchTerms: ["monitor", "screen", "resolution", "scale", "brightness"] },
  { title: "Night light", uri: "nightlight", searchTerms: ["blue light", "warm"] },
  { title: "Sound", uri: "sound", searchTerms: ["audio", "volume", "speakers", "microphone"] },
  { title: "Notifications", uri: "notifications", searchTerms: ["alerts"] },
  { title: "Focus", uri: "quiethours", searchTerms: ["do not disturb", "focus assist"] },
  { title: "Power & battery", uri: "powersleep", searchTerms: ["sleep", "battery", "energy saver"] },
  { title: "Storage", uri: "storagesense", searchTerms: ["disk", "space", "storage sense"] },
  { title: "Nearby sharing", uri: "crossdevice" },
  { title: "Multitasking", uri: "multitasking", searchTerms: ["snap", "alt tab", "virtual desktops"] },
  { title: "Activation", uri: "activation", searchTerms: ["product key", "license"] },
  { title: "Troubleshoot", uri: "troubleshoot", searchTerms: ["fix", "problems"] },
  { title: "Recovery", uri: "recovery", searchTerms: ["reset this pc", "advanced startup"] },
  { title: "Projecting to this PC", uri: "project" },
  { title: "Remote Desktop", uri: "remotedesktop", searchTerms: ["rdp"] },
  { title: "Clipboard", uri: "clipboard", searchTerms: ["clipboard history"] },
  { title: "About", uri: "about", searchTerms: ["pc name", "rename this pc", "specs", "version"] },
  { title: "Bluetooth & devices", uri: "bluetooth", searchTerms: ["pair", "devices"] },
  { title: "Printers & scanners", uri: "printers" },
  { title: "Mouse", uri: "mousetouchpad", searchTerms: ["pointer speed", "scroll"] },
  { title: "Touchpad", uri: "devices-touchpad", searchTerms: ["trackpad", "gestures"] },
  { title: "Pen & Windows Ink", uri: "pen" },
  { title: "AutoPlay", uri: "autoplay" },
  { title: "USB", uri: "usb" },
  { title: "Network & internet", uri: "network", searchTerms: ["internet", "ethernet"] },
  { title: "Wi-Fi", uri: "network-wifi", searchTerms: ["wifi", "wireless", "wlan"] },
  { title: "VPN", uri: "network-vpn" },
  { title: "Mobile hotspot", uri: "network-mobilehotspot", searchTerms: ["tethering"] },
  { title: "Airplane mode", uri: "network-airplanemode", searchTerms: ["flight mode"] },
  { title: "Proxy", uri: "network-proxy" },
  { title: "Personalization", uri: "personalization", searchTerms: ["customize"] },
  { title: "Background", uri: "personalization-background", searchTerms: ["wallpaper", "desktop picture"] },
  { title: "Colors", uri: "colors", searchTerms: ["dark mode", "light mode", "accent color", "theme"] },
  { title: "Themes", uri: "themes" },
  { title: "Lock screen", uri: "lockscreen" },
  { title: "Start", uri: "personalization-start", searchTerms: ["start menu"] },
  { title: "Taskbar", uri: "taskbar" },
  { title: "Fonts", uri: "fonts" },
  { title: "Installed apps", uri: "appsfeatures", searchTerms: ["uninstall", "programs", "apps & features", "remove"] },
  { title: "Default apps", uri: "defaultapps", searchTerms: ["default browser", "open with", "file associations"] },
  { title: "Startup apps", uri: "startupapps", searchTerms: ["startup", "autostart", "run at login"] },
  { title: "Optional features", uri: "optionalfeatures" },
  { title: "Your info", uri: "yourinfo", searchTerms: ["account", "profile picture"] },
  { title: "Sign-in options", uri: "signinoptions", searchTerms: ["password", "pin", "windows hello", "fingerprint"] },
  { title: "Email & accounts", uri: "emailandaccounts" },
  { title: "Family", uri: "family-group", searchTerms: ["parental controls"] },
  { title: "Other users", uri: "otherusers", searchTerms: ["add user", "accounts"] },
  { title: "Windows backup", uri: "backup" },
  { title: "Date & time", uri: "dateandtime", searchTerms: ["clock", "time zone"] },
  { title: "Language & region", uri: "regionlanguage", searchTerms: ["locale", "country"] },
  { title: "Typing", uri: "typing", searchTerms: ["autocorrect", "spell check", "touch keyboard"] },
  { title: "Speech", uri: "speech", searchTerms: ["voice"] },
  { title: "Gaming", uri: "gaming-gamebar", searchTerms: ["game bar", "xbox"] },
  { title: "Game Mode", uri: "gaming-gamemode" },
  { title: "Accessibility", uri: "easeofaccess", searchTerms: ["ease of access"] },
  { title: "Text size", uri: "easeofaccess-display", searchTerms: ["bigger text", "font size"] },
  { title: "Narrator", uri: "easeofaccess-narrator", searchTerms: ["screen reader"] },
  { title: "Magnifier", uri: "easeofaccess-magnifier", searchTerms: ["zoom"] },
  { title: "Privacy & security", uri: "privacy", searchTerms: ["permissions"] },
  { title: "Windows Security", uri: "windowsdefender", searchTerms: ["antivirus", "defender", "firewall", "virus"] },
  { title: "Location", uri: "privacy-location", searchTerms: ["gps"] },
  { title: "Camera", uri: "privacy-webcam", searchTerms: ["webcam"] },
  { title: "Microphone", uri: "privacy-microphone", searchTerms: ["mic"] },
  { title: "Windows Update", uri: "windowsupdate", searchTerms: ["updates", "upgrade", "patch"] },
];

const OPEN = "open";

function result(page: SettingsPage): ResultSpec {
  return {
    id: page.uri,
    title: page.title,
    subtitle: "Settings",
    icon: { type: "symbol", symbol: "settings" },
    actions: [{ id: OPEN, title: "Open Settings Page", icon: { type: "symbol", symbol: "externalLink" } }],
    searchTerms: page.searchTerms,
  };
}

const RESULTS = SETTINGS_PAGES.map(result);

export default definePlugin({
  rootSearch: (query) => (query.trim() === "" ? [] : RESULTS),
  runAction: (resultId, actionId) => {
    if (actionId === OPEN) open(`ms-settings:${resultId}`);
  },
});
