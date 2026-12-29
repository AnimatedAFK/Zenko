# Zenko Browser

A fast everyday browser in Zenko's night-shrine style that talks to Zenko.

- **Engine:** WebView2 (the Edge/Chromium engine already on Windows 10/11), so sites, sign-ins, video and PDFs work like in Edge.
- **Shell:** Rust (`tao` + `wry`), a few MB, starts instantly. The frame (tabs, toolbar, command bar) is a web page drawn by
  Chromium's GPU compositor, so animations run at your screen's full refresh rate.
- **Built by GitHub Actions** (`.github/workflows/browser.yml`): nothing to install on your PC.

## 0.5.5 (this version)

A full check of the browser: every button, menu and shortcut was tried, and what didn't work was fixed.

**Faster**

- **Starts light.** Tabs from last time wake up when you click them, instead of all loading at once. Pinned tabs and
  Outlook (for the new mail chime) still open straight away.
- **Uses about a third of the power while you read.** The same stars and little animations, drawn in a cheaper way,
  and all of them rest while another window is in front.
- Writes to your disk far less often while you browse.

**Fixed**

- Zoom in and out starts from the page's own zoom, not from the last tab you zoomed.
- Skipping a YouTube ad no longer leaves the video muted or running at the wrong speed.
- A tab can be dragged to the very end of the row.
- "Close other tabs" leaves the tabs in your other spaces alone.
- Right-clicking or pressing Ctrl+K while peeking at a link keeps the peek open, and its menu opens under the mouse.
- Changing a shortcut and clicking away without pressing keys no longer switches every shortcut off.
- "20 marks" isn't read as 20 March any more when you add something to Zenko.
- Reopen closed tab skips empty new tabs, and those no longer fill your history.
- Archived tabs show up in Ctrl+K at once, and restore the right one.
- The blocked-ads number counts for the page you are on, and "Summarize" reads the page you are on.
- "Show in folder" works when the path has spaces, and the download message names the subject folder.
- The battery saver switches off again on mains power, and a focus break isn't cut short by changing a setting.
- The calculator gets -2^2 right (-4).

## 0.5.4

- Another new icon, so the three Zenko apps no longer look alike: a round gold compass badge with Zenko mid-dash
  over the curve of the world, a trail of blue foxfire behind her and little browser windows floating past.

## 0.5.3

- A brand-new, detailed icon: Zenko (the same handmade fox as in the app) sitting on top of a blue and green
  globe with a vermilion orbit ribbon, under a bright day sky with clouds, in a gold-rimmed tile. It says "the
  web" at a glance and sits next to the Zenko app icon (Zenko on her books under the moon). Small sizes in the
  taskbar have their own bigger, simpler drawing.

## 0.5.2

- The icon finally shows everywhere: on the exe, its shortcuts, the taskbar, Alt+Tab and the title bar. Builds
  made outside Windows had no icon inside the exe at all, so Windows showed a blank one.
- A new icon: a vermilion torii in front of a globe-moon on Zenko's night-shrine tile with a gold rim, and Zenko
  peeking through the gate. It's a sibling of the new Zenko app icon. Small sizes have their own simpler drawing.

## 0.5.1

- **Zenko Shrine opens every time the browser starts.** Before, it only appeared in a window with no saved tabs, so with tabs restored from last time you never saw it. Now the shrine opens in front at each launch (your old tabs stay behind it); if one of them already is the shrine, that tab is reused. An old address from before the site moved (zenko-website.vercel.app) is ignored, so it always goes to zenkoshrine.vercel.app.

## 0.5.0

- **Zenko Shrine is the home page.** The new house button next to Reload (or Alt+Home, or "Zenko Shrine" in the menu) opens the Zenko Shrine website, and a fresh window with no saved tabs starts there. Once the shrine has linked with Zenko, the browser follows whatever address it lives at.
- **Live with Zenko.** With Zenko open (zenko24 or newer), the shrine syncs with her live: your timetable, upcoming deadlines and emas, study time, check-ins and body weight move both ways, and everything else in the sanctuary is kept by Zenko, so this browser and any other on the PC show the same thing. The page talks to Zenko on this PC only. If a prompt asks whether the page may reach devices on your network, choose Allow.

## 0.4.0

- **Subject tab groups.** Tabs about the same subject gather after a coloured label in Zenko's subject colours (Bio green, Chem blue, Maths amber, French rose, Psych violet, English red, Core gold). Two tabs of one subject make a group by themselves; right-click a tab > Subject group to choose one or "No group". Click a label to fold the group, right-click it to fold, open a tab in it, send its pages to Zenko notes, ungroup or close it. Drag a tab onto a label or into a group to move it. Ctrl+Tab follows the order you see. Settings > Shape and layout > Group tabs by subject.
- **A little fox lives in the tab bar.** Very discreet: every few minutes a tiny half see-through fox peeks up from the bottom of the empty part of the tab bar, strolls across it, sits and swishes her tail, or curls up for a nap. She only uses empty space and slips away when the mouse comes near. Settings > Motion and sparkle (Off / Discreet).
- **Night shrine theme.** A very dark, low-contrast colour scheme with warm lantern light and fireflies drifting in the sky instead of foxfire. Settings > Colours, or "Night shrine after 10 pm" to switch to it automatically at night.
- **Focus mode follows Zenko.** Starting a focus session or lock-in in Zenko turns focus mode on here at once, and off again when the session ends (unless you turned it on yourself). Settings > Focus mode > Turn on with Zenko study sessions.
- **The shoji screen.** A blocked site now fades away as two shoji screens slide shut, lit from behind, with a hanging ema showing your Zenko session and the minutes left.

## 0.3.0
A real link with Zenko. A fox button in the toolbar glows when Zenko is open (both apps leave each other a small "I'm here"
file in `%APPDATA%\FoxBuddy`, nothing goes online) and shows what's coming up. Right-click now has a **Zenko** submenu:
summarize the selection or the whole page (Zenko's summary pops up in her bubble and chat; without Zenko a quick summary is
made on your PC), make a flashcard, quiz me on this page (fill-in-the-blank cards), add a selected date to Zenko as an
Upcoming deadline or an ema reminder, send text, links or the page to her notes. More right-click items: search the web for
the selection, copy as plain text, count words, copy page link, open image in a new tab. The tab right-click menu keeps
everything it had and adds Copy link, Copy clean link and the Zenko submenu. The new tab shows **Zenko's calendar**: the
next 14 days with dots for deadlines, the upcoming list and her plan for today. No school calendar is read: only what you
add to Zenko yourself.

## 0.2.0
Everything from stage 1, plus: Edge import (sign-ins, passwords, bookmarks, history), address-bar autofill, ad/tracker blocker
with a per-site shield, cookie pop-up rejecting, link cleaning, YouTube ad + sponsor skipping, focus mode (block list, strict
allow-list, 5-minute pass), spaces, subject tab groups, tab tree, split view, peek, profiles (two accounts side by side),
auto-archive, unread badges, search inside open tabs, side panels (notes per page, downloads, history timeline, media, today's
recap), downloads sorted into subject folders, save page offline, citations (MLA/APA), translate, word lookup, clip to Zenko,
reminders to Zenko, InThinking key terms to Zenko, video tools + mini player, link hints, mouse gestures, per-site dark mode /
font / zoom / hide, draft keeping, scroll restore, crash recovery, no-autoplay, battery saver, Outlook chime, start-up routines,
new-tab widgets (timetable, tasks, weather, time online, notes), default-browser registration, unpacked Chrome extensions.

## Stage 1
Tabs on top or on the side (drag to reorder, middle-click to close), session restore, Ctrl+K command bar (tabs, sites, commands,
inline maths), Claude side panel (resizable, pop-out window), shrine new-tab page, one heavily customisable theme (8 Zenko palettes or
your own accent, fonts, tab shapes, roundness, spacing, size, stars, glow, motion), remappable shortcuts, saved passwords and autofill,
tab sleep, mute per tab, video full screen, DevTools, print/PDF, auto-update from GitHub Releases, and the Zenko link
(window title + `%APPDATA%\FoxBuddy\browser_now.json`, so Zenko logs study time per subject).

## Releases
Publish a **pre-release** with a tag like `browser-v0.1.0` (must match `version` in `Cargo.toml`). The workflow attaches
`ZenkoBrowser.exe` + `.sha256`. Pre-release keeps it out of Zenko's own "latest release" updater.

## Data
`%LOCALAPPDATA%\ZenkoBrowser` (session, sign-ins, saved passwords).
