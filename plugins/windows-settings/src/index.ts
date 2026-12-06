import { definePlugin, open, type ResultSpec } from "@spotlight/api";

interface Page {
  title: string;
  uri: string;
  also?: string[];
}

const PAGES: Page[] = [
  { title: "System", uri: "system" },
  { title: "Display", uri: "display", also: ["monitor", "screen", "resolution", "scale", "brightness"] },
  { title: "Night light", uri: "nightlight", also: ["blue light", "warm"] },
  { title: "Sound", uri: "sound", also: ["audio", "volume", "speakers", "microphone"] },
  { title: "Notifications", uri: "notifications", also: ["alerts"] },
  { title: "Focus", uri: "quiethours", also: ["do not disturb", "focus assist"] },
  { title: "Power & battery", uri: "powersleep", also: ["sleep", "battery", "energy saver"] },
  { title: "Storage", uri: "storagesense", also: ["disk", "space", "storage sense"] },
  { title: "Nearby sharing", uri: "crossdevice" },
  { title: "Multitasking", uri: "multitasking", also: ["snap", "alt tab", "virtual desktops"] },
  { title: "Activation", uri: "activation", also: ["product key", "license"] },
  { title: "Troubleshoot", uri: "troubleshoot", also: ["fix", "problems"] },
  { title: "Recovery", uri: "recovery", also: ["reset this pc", "advanced startup"] },
  { title: "Projecting to this PC", uri: "project" },
  { title: "Remote Desktop", uri: "remotedesktop", also: ["rdp"] },
  { title: "Clipboard", uri: "clipboard", also: ["clipboard history"] },
  { title: "About", uri: "about", also: ["pc name", "rename this pc", "specs", "version"] },
  { title: "Bluetooth & devices", uri: "bluetooth", also: ["pair", "devices"] },
  { title: "Printers & scanners", uri: "printers" },
  { title: "Mouse", uri: "mousetouchpad", also: ["pointer speed", "scroll"] },
  { title: "Touchpad", uri: "devices-touchpad", also: ["trackpad", "gestures"] },
  { title: "Pen & Windows Ink", uri: "pen" },
  { title: "AutoPlay", uri: "autoplay" },
  { title: "USB", uri: "usb" },
  { title: "Network & internet", uri: "network", also: ["internet", "ethernet"] },
  { title: "Wi-Fi", uri: "network-wifi", also: ["wifi", "wireless", "wlan"] },
  { title: "VPN", uri: "network-vpn" },
  { title: "Mobile hotspot", uri: "network-mobilehotspot", also: ["tethering"] },
  { title: "Airplane mode", uri: "network-airplanemode", also: ["flight mode"] },
  { title: "Proxy", uri: "network-proxy" },
  { title: "Personalization", uri: "personalization", also: ["customize"] },
  { title: "Background", uri: "personalization-background", also: ["wallpaper", "desktop picture"] },
  { title: "Colors", uri: "colors", also: ["dark mode", "light mode", "accent color", "theme"] },
  { title: "Themes", uri: "themes" },
  { title: "Lock screen", uri: "lockscreen" },
  { title: "Start", uri: "personalization-start", also: ["start menu"] },
  { title: "Taskbar", uri: "taskbar" },
  { title: "Fonts", uri: "fonts" },
  { title: "Installed apps", uri: "appsfeatures", also: ["uninstall", "programs", "apps & features", "remove"] },
  { title: "Default apps", uri: "defaultapps", also: ["default browser", "open with", "file associations"] },
  { title: "Startup apps", uri: "startupapps", also: ["startup", "autostart", "run at login"] },
  { title: "Optional features", uri: "optionalfeatures" },
  { title: "Your info", uri: "yourinfo", also: ["account", "profile picture"] },
  { title: "Sign-in options", uri: "signinoptions", also: ["password", "pin", "windows hello", "fingerprint"] },
  { title: "Email & accounts", uri: "emailandaccounts" },
  { title: "Family", uri: "family-group", also: ["parental controls"] },
  { title: "Other users", uri: "otherusers", also: ["add user", "accounts"] },
  { title: "Windows backup", uri: "backup" },
  { title: "Date & time", uri: "dateandtime", also: ["clock", "time zone"] },
  { title: "Language & region", uri: "regionlanguage", also: ["locale", "country"] },
  { title: "Typing", uri: "typing", also: ["autocorrect", "spell check", "touch keyboard"] },
  { title: "Speech", uri: "speech", also: ["voice"] },
  { title: "Gaming", uri: "gaming-gamebar", also: ["game bar", "xbox"] },
  { title: "Game Mode", uri: "gaming-gamemode" },
  { title: "Accessibility", uri: "easeofaccess", also: ["ease of access"] },
  { title: "Text size", uri: "easeofaccess-display", also: ["bigger text", "font size"] },
  { title: "Narrator", uri: "easeofaccess-narrator", also: ["screen reader"] },
  { title: "Magnifier", uri: "easeofaccess-magnifier", also: ["zoom"] },
  { title: "Privacy & security", uri: "privacy", also: ["permissions"] },
  { title: "Windows Security", uri: "windowsdefender", also: ["antivirus", "defender", "firewall", "virus"] },
  { title: "Location", uri: "privacy-location", also: ["gps"] },
  { title: "Camera", uri: "privacy-webcam", also: ["webcam"] },
  { title: "Microphone", uri: "privacy-microphone", also: ["mic"] },
  { title: "Windows Update", uri: "windowsupdate", also: ["updates", "upgrade", "patch"] },
];

const OPEN = "open";

function result(page: Page): ResultSpec {
  return {
    id: page.uri,
    title: page.title,
    subtitle: "Settings",
    icon: { type: "symbol", symbol: "settings" },
    actions: [{ id: OPEN, title: "Open Settings Page" }],
    searchTerms: page.also,
  };
}

const RESULTS = PAGES.map(result);

export default definePlugin({
  rootSearch: (query) => (query.trim() === "" ? [] : RESULTS),
  runAction: (resultId, actionId) => {
    if (actionId === OPEN) open(`ms-settings:${resultId}`);
  },
});
