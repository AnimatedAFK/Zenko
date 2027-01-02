# Rust rewrite progress

Branch `claude/project-thread-cxqzjv` (PR #18). Full plan: docs/MIGRATION_PLAN.md. Rules: RULES.md.
402 of 1,798 zenko.py items ported by `python3 tools/audit_inventory.py` (its list was last updated at 3g; stages 4a-4e aren't in it yet).


## The smart fox (2027-01-02, six features beyond zenko.py)
- **Brain that fits the PC** (`pcfit.rs`, bin `pc.rs`): memory, disk and graphics card read from Windows, then qwen3.5 0.8b / 2b / 4b / 9b; one click gets it and `qwen3-embedding:0.6b`, then tests its speed and offers a better size. Nothing is used before it is downloaded.
- **Actions from one message** (`agent.rs`): the model fills a JSON list of actions over numbered items; times and minutes are checked against what was typed; every delete waits for a yes (`agent_yes` / `agent_no`), typed deletes too (`sure_first`); "undo that" puts the plan back.
- **Memory** (`memory.rs`, `zenko_memory.json`): goals, weak topics, mistakes, facts. Goes only to the local model: private parts sit between U+E000/U+E001 and are cut before anything online. Seen and erased in the window.
- **Search by meaning** (`recall.rs`, `<data>/recall/`): notebooks, sources, reMarkable, syllabus, booklets and chosen folders; words and vectors together; PDFs in a child process (`ZenkoRust.exe --pdftext in out`, the release build aborts on a panic).
- **IB examiner** (`examiner.rs`, `examwin.rs`, `photo.rs`): photo -> words (corrected by the student) -> marked point by point; a mark needs a quote that is really in the answer; lost marks go to memory and can become cards.
- **Hey Zenko** (`wake.rs`, bin `ears.rs`): off by default; the microphone is cut into sentences, whisper.cpp reads each, only what follows her name leaves the thread, the sound is deleted. Holds while she talks or anything else records; rests under 20% battery.
- Windows: `mindwin.rs` / `examwin.rs` (lib), `mindhost.rs` (bin). Openers: right-click menu, Ctrl+K, chat words, Settings' Smart brain button (`open_brain` opens the new window).
- cfg keys `agent_on`, `memory_on`, `recall_on` are on in `Cfg::load` only (goldens unchanged); `wake_on` is off.
- **Fixed on the way:** spoken questions never reached the chat (`chat_send_voice` ran while the app was borrowed): now deferred.
- **Tests:** smartfox, smartnotes, mindwin. Real models: `examples/smartlive` (agent | notes | exam) against a local Ollama.
- **Hey Zenko's two passes:** whisper writes "Hey Manko" unless the prompt names her (`wake::HINT`), and with it can hear her in noise, so a call is checked against an unhinted pass (`wake::sure`). 5 of 5 synthetic voices, no false call in 6 other sounds.
- **Also fixed:** the gold main buttons were black on black in every tool window (uiwin painted the website look with plain GDI, now skin_paint); whisper.cpp's newest release has no Windows zip, so the ears fall back to v1.8.3; the examiner says "estimate" when the question isn't in the given markscheme.
- **Run for real:** the exe under Wine with Ollama + qwen3.5:4b (chat actions, the windows, a markscheme PDF, marking) and a virtual microphone (Hey Zenko). Not on real Windows; no real person's voice or handwriting yet.
- **Next:** the user's Windows test (graphics card, speed, microphone). French oral window opens at 1.75x size because `dpi` is 96-based there (mindhost.rs divides by 96).
- **Measured here** (4 processor cores, no graphics card, qwen3.5:4b): an action 16 to 42 s, 10 cards 101 s, a handwritten page 72 s (read word for word), marking 100 s (3/4, correct), a notes search under 1 s, its written answer 52 s. The model's slips are caught in code: wrong day (`names_day`), uninvited reminders and plans (`wanted`), other days in "clear tomorrow" (`day_said`).

## Ollama brain + full screen (2026-12-29)
- **Ollama:** since its new engine, Ollama answers HTTP 400 to a question longer than its window (4096 tokens) instead of cutting it. Zenko's prompts often are. New `ollama.rs`: asks for a window that fits, retries (bigger window, then a cut), falls to an installed model on 404, turns thinking off, skips embedding models, puts cloud models last, follows OLLAMA_HOST, opens a closed Ollama (`ollama app.exe hidden`, else `ollama serve`), plain-language errors. On after `ollama::modern(..)` (net.rs `register`), off in the goldens. WinHTTP's own 90 s first-byte limit raised.
- Smart brain setup: Get the brain / Smaller brain buttons (the in-app download).
- **Full screen:** WM_SIZE arrived while the page was borrowed and was lost, so nothing was laid out (`sync_size`); a click on the sidebar tore the window loose (now only dragging the title bar); F11; the window's own monitor.
- Text boxes changed by code are laid out again (`Text::stale`): Notes showed the page clicked before.
- Commands that open the window run after the app is free (`later`): Home and Timetable said 1 January 1970.
- 125 to 150% scaling: full screen no longer enlarges the fonts twice (`zk_fit`), headings don't overlap; tool windows stay on the screen.
- **Tested:** tests/ollama.rs; the real exe under Wine 9 at 1920x1080 (100 and 150%), every page maximised, against a real Ollama 0.40.26 with a tiny random model (examples/ollprobe.rs). Not on real Windows, not with a real language model.
- **Wine works here:** `apt install wine64 xdotool imagemagick`, `mkdir /run/user/0`, Xvfb, `wine ZenkoRust.exe --portable`. Ollama comes from conda-forge.

## Stages left to completion (6, as of 2026-11-28; 4f done)
1. ~~3e: zenko8 study tracking + study_route~~ (done)
2. ~~3f: the remaining chat routes~~ (done)
3. ~~3g: desktop leftovers~~ (done; Ctrl K moved to 4c, since it searches the Settings/Customize cards)
4. ~~4a: hub pages Home, Daily, You~~ (done)
5. ~~4b: Timetable, Upcoming (Japanese clock), Reminders, Deadlines pages~~ (done)
6. ~~4c: Settings and Customize pages, plus the Ctrl K search palette (ZkPalette, z20_items)~~ (done)
7. ~~4d: Study pages: Notebook, study Books, Notes~~ (done)
8. ~~4e: Exercise, Garden (zen garden, fishing, koi book), Screen time pages~~ (done)
9. ~~4f: World map and Town square~~ (done)
10. ~~5a: tool windows: periodic table, French dictionary, CG50 calculator, Bible~~ (done)
11. ~~5b: brains and web, plus the non-5b leftovers (reMarkable, timetable PDF, files, Start-menu apps, model downloads, My sources)~~ (done 2026-11-28)
12. ~~5c: voice (VOICEVOX, voice chat, Piper) and the Spotify account~~ (done)
13. ~~5d: installer, updater, crash logs, Zenko Browser link~~ (done)
14. 6: final checks. Done here: full test run (86 pass), clean Windows build, docs/LEFTOVERS.md (tools/leftovers.py). Still needs the user: running ZenkoRust.exe on real Windows and the side-by-side look check

## Done
- **Focus scene + living wallpaper (2026-12-22, new features, user's call):** the shrine from world.rs (`home`, painted by the tab-redesign thread) comes alive full screen.
  - src/worldfx.rs (lib, platform free): `Painted::shrine` flattens the layers into one BGRA picture plus masks (open sky, open water, far back); `Stage::draw(&Shot)` adds moon, stars, ripples, lantern flicker, mist, rain/snow/petals/leaves/fireflies, Zenko, fire, umbrella, foxfire. Every effect is a function of time (no state), so any frame rate works. `focus_fox`, `Visit`, `moon_arc`, `sky_of`, `Timer` are the logic.
  - src/scenes.rs (bin): each scene has its own thread and window. Focus: covers the pointer's screen when a session starts (cfg `focus_scene`), the moon crosses the sky as the timer, Esc/click leaves, Space pauses, she wakes when time is up; while it's in front idle time isn't counted. Wallpaper (cfg `live_wallpaper`): a child of WorkerW, or on Windows 11 24H2+ (Progman has WS_EX_NOREDIRECTIONBITMAP) a layered child of Progman right under SHELLDLL_DefView; needs the supportedOS manifest in build.rs. The user's own wallpaper setting is never touched. 24 fps (15 above 3 MP), still picture on battery unless `wall_battery`, nothing drawn while a window fills the screen or the PC is locked.
  - main.rs `scenes_tick` keeps her in one place at a time: desktop window hidden while the scene is in front or while she strolls in the painting (every 4-9 min when free).
  - Decisions: the release profile aborts on panic, so scene threads must never panic (tests draw every weather at odd sizes in debug). `Look.festive` is 0 until the living-shrine exam count lands.
  - Tests: tests/worldfx.rs (6); full suite passes. Preview: `examples/sceneshot` (stills, or raw frames for ffmpeg). Frame cost here: about 10-18 ms at 1080p.
  - Open: not run on real Windows (attaching behind the icons, fades, focus changes); main screen only for the wallpaper.
- **Living painted world (2026-12-22):** user found the tabs blank and boring; picked the living shrine (time of day, season, more festive as exams finish), one layered landscape with the camera gliding between tabs, and the opening scene. NOT picked: see-through cards, ink/gold touches, music-reactive scenery; cards stay solid.
  - Files: world.rs (16 places in 7 layers, `PLACES`), stage.rs (pictures behind a tab, glide, mouse sway, `over` = page pixels over moving scenery), opening.rs (mist, torii, one-stroke name, seal), hubworld.rs (window side of it), `Draw::Scene` + `Ui.scenery` (plain paper/banner backgrounds let it through), ttpage.rs `widen` (Timetable centred and growing to full screen).
  - Decisions: cfg `painted_world`, `world_sway`, `opening_scene` (on in Cfg::load, off in Cfg::from), toggles + "Play the opening scene" in Settings > Sky, seasons and motion. The back buffer always holds the page at rest; motion is drawn in a second buffer, so no page is repainted while moving. Mouse moves no longer repaint the whole window. Sway slows itself, then stops, on a slow PC; none at the "saver" motion level. An exam counts as finished 3 h after its start (festive_of: 0..4). The Study books tab keeps its own page art.
  - Tests: tests/world.rs (contrast of text on the scenery for every tab, hour and theme; glide, page over scenery, sizes to 3560x2100, exams, opening, Timetable). Speed here (4 cores): glide 12.7 ms, sway 9.8 ms a frame at 1920x1040. Previews: examples/hubshot (any page, WORLD_AT=hour,month,festive), examples/worldshot (place, opening, speed).
  - Problems: not run on real Windows (compiled only). Next: focus scene/wallpaper thread builds on world.rs (keep its names and signatures).
- **Icons v2 (2026-12-22):** user said the three logos looked "mid" because each was the same fox in the same pose. make_icons.py now takes a different pose from frames.bin for each (pose()): app = ema-plaque shape, Zenko "happy" under a moon focus ring with lantern, Fuji, sakura, book, 狐 seal; browser = round gold compass badge, Zenko "dive" dashing over the world with foxfire and floating windows; phone = Zenko-red phone, bedside clock + alarm, Zenko "sleep" on a cushion, night sky. Kanji fonts in the repo are subsets: jp_font() checks the glyphs exist.
- **Icons redesign (2026-12-20):** user asked for detailed, recognisable (not minimalist) icons for all three apps. tools/make_icons.py (Pillow only, run from RUST_REWRITE/) now draws them from the handmade fox master.png at whole-pixel scale: app = Zenko on study books, moon in a gold focus-timer ring, dusk shrine roofs; browser = Zenko sitting on a globe with a vermilion orbit; phone = a phone with Zenko's bedside clock on vermilion (Android adaptive layers in android/.../mipmap-*/ic_launcher_{foreground,background}.png, monochrome kept). Sizes <=32 px use a simpler drawing. Previews in assets/icons/preview/. examples/icon_sprite.rs is no longer needed by it.
- **zenko24 Shrine sync (2026-12-08):** the user made ZenkoRust the only app ("from here onwards, only use zenkorust").
  - shrine.rs (lib) ports ZenkoShrine and _ShrineHandler: shrine_doc and shrine_store, shrine_apply (path patches with "#id" steps), tt_repeats_on, url_page, origin_ok and shrine_route.
  - shrine.rs also has a std-only 127.0.0.1 server: ports 47213-47215, CORS with Private Network Access, and requests answered by `shrine_pump` on the app's 60 ms timer.
  - Pairing happens in a bubble with "Link them" / "Not now" (zenko.py uses a small Tk window). It adds the origin to the shrine_origins setting.
  - open_url turns zenko:// into open_hub:<page>.
  - tt_today understands weekday and weekly repeats.
  - zenko_link.json carries shrine and shrine_port.
  - install.rs registers zenko:// in HKCU at every start, removes it on uninstall, and handles --url (a second copy writes url_wake.txt, which the 1 s tick polls).
  - Data: data/shrine.json (gym exercise names, subject colours, URL_PAGES, SHRINE_HOME) from tools/make_golden_shrine.py.
  - Golden: golden/shrine.json, with two rounds of website patches compared file by file.
  - Tests: tests/shrine.rs, tests/shrine_net.rs (real sockets) and zblink keys. All 73 test binaries pass.
  - zenko.py fix carried in this branch: credited website sessions that are edited are re-credited, and weights are no longer duplicated into shrine.json.
- **Stage 5b + leftovers (2026-11-28):** web.rs/lookup.rs/brain.rs/brainflow.rs (web lookups, Ollama, online brain,
  IB-terms recheck, chat hand-off), nbbrain.rs (study-book tutor), eyes.rs + eyeshost.rs (chat image attach/paste/snap,
  screen reading with the pointer arrow), files.rs (dropped/picked files to deadlines, review card), food.rs (USDA +
  Open Food Facts), remarkable.rs + rmwin.rs (rmapi helper install/pair/browse, rmscene v6 strokes + typed text,
  handwriting PNG, My notes window), timetable PDF, apps.rs (open_app's APPS/Start menu/SITES), pull.rs (brain_pull
  with progress in the book card, chat status and bubbles), sources.rs (My sources: passages, BM25 rank, key
  sentences, no-brain notes/briefing/answers, smart-brain notes in parts, flashcards, export). Goldens: brain, files,
  food, remarkable, ttpdf, apps, sources (tools/make_golden_*.py).
- **Stage 5d:** installer, updater, crash logs and the Zenko Browser link.
  - update.rs (lib): version_tuple/version_newer, write_lnk's [MS-SHLLINK] bytes, update_check (GitHub latest
    release or latest.json), the exe check (MZ, 2 MB), update_download (sha256, 400 MB cap, .part), zk_log_error.
  - install.rs (bin): the preview installs beside the Python Zenko as **ZenkoRust** (own folder in
    LOCALAPPDATA\Programs\ZenkoRust, shortcut, uninstall key and Run value), updates only from a ZenkoRust.exe release
    asset (never zenko.py / Zenko.exe), and shares zenko.py's single-instance mutex so the two never run together on
    the same data folder. --uninstall, --portable, --updated (25 s wait), panic hook to error_log.txt, the 20 h
    update check with Update now / Skip bubble, Settings' Check now / From a file / Install buttons.
  - zblink.rs (lib): browser_inbox.json every 5 s (notes, picture clips, reminders, deadlines, summaries, cards,
    fill-in-the-blank quizzes), zenko_link.json every 15 s and at once when a session/lock-in starts or stops (with
    session and ema_plan, as Zenko23), the reading note, the sidebar's link light, and the built-in summariser
    (summarise_offline/summarise_extract/_sentences/_terms/_stem, also needed by 5b's web summaries).
    Bin: notes into the open Notes page's scratchpad, "Save to notes", "Quiz me" (hub_ask).
  - Decisions: the first-run installer is a Yes/No/Cancel message box instead of zenko.py's Tk installer window
    (same choices; Cancel sets install_skip). Summaries use the built-in summariser until 5b brings the online brain.
  - Tests: update.rs (3), zblink.rs (2). Golden: make_golden_update.py, make_golden_zblink.py.
- **Stage 5c:** voice and the Spotify account.
  - voice.rs (lib): VOICEVOX finders, clip names, speaker list, STT status text; unzip.rs; spotify.rs (PKCE login on
    127.0.0.1:8765, token refresh, api with 401 retry / NO_DEVICE / 403 / 429, now playing, presets, play_query).
  - Bin: voicehost.rs (engine auto-start/stop, speech with bubble timing like zenko.py's, beeps hushed while she talks,
    Customize demo/find/browse/menu), ears.rs (waveIn mic with VAD, whisper-cli or Windows speech, hotkey hold, talk
    mode, whisper/piper installers), speak.rs Piper, spotifyhost.rs (connect/forget, now-playing poll and song
    announcement, tablet and Home buttons, presets).
  - Tests: voice.rs (5), spotify.rs (3); rewards.rs now accepts SayAloud. Golden: make_golden_voice.py.
- **Stage 5a (85e4705 .. this one):** the four study-tool windows.
  - cgmath.rs: the CG50 maths (cg_eval grammar, exact fractions with limit_denominator, %g, roots, linear systems,
    the solver, stats, regression, normal/binomial distributions). ptable.rs: the elements and molar_mass.
    bible.rs: book data, html_unescape, step_parse_line, bundled lexicons (data/lexicon.json), morph_text.
  - toolwin.rs (ZkToolWindow look and geometry), ptwin.rs, frwin.rs, casio.rs (every key mode, keyboard, blink,
    life cg with Python's list aliasing), biblewin.rs (header nav, paned page with verse tags, flowing word cards,
    lexicon entry, explain/note helpers).
  - web.rs: http_get/http_json/_download/quote/translate_text with zenko.py's WebError texts and a SHA-256; the
    request goes through a fetcher the bin registers (WinHTTP, now with Content-Length) so the lib stays testable.
    biblefs.rs: bible_chapter (bolls, bible-api, KJV fallback, disk cache), STEPBible index/sections split into
    chapter files, the format check, step_have_all/download_all, bible_original, the lexicon.
  - Bin: toolwins.rs hosts all four (one each; open_ptable / open_french_dict / open_calc / open_bible[:ref] from
    chat, Books and Ctrl K), threads for the translator and Bible jobs, the 530 ms calculator blink, life pt_last /
    fr_hist / cg / bible_pos / bible_notes, the Bible's book and translation menus, note and study windows.
    uiwin.rs gained down/motion/leave/char events, minsize, hwnd_of and origin.
  - Tests: tool_maths.rs (4), tool_windows.rs (pt 2 cases, fr 3, cg 55 key steps, bible 2: tree, text lines),
    biblefs.rs (network + disk with a mock fetcher). Golden: make_golden_tools.py, make_golden_page.py tools.
  - Deferred to 5b: the brain answers (Ask about the element, Explain the grammar / Examples, Explain this verse);
    they show zenko.py's "no brain" message for now. Bible study notes already cached in life still show.
- **Stage 4f (commits 905508c .. this one):** the World map and the Town square.
  - mapart.rs / mappage.rs / hubmap.rs: the 13 region paintings bit-exact, the page (region bar, painting with pins,
    torii, road, clouds, ring and mini Zenko, hover tip, passport stamps, journey rows, the gold-seal quiz) in 3 cases.
    A right quiz answer adds the seal to life journey.quiz, plays the gift sound, says "Sugoi~!" and checks badges.
  - squareart.rs: Z23 festival street paintings (24 streets), crowd looks and sprites (60 people), the festival
    calendar, square_clean / square_name_ok / square_tag. squarepage.rs: Z23Street (crowd, named people, speech bubbles
    that float above each other, lanterns, fireworks, ambient, bats, Holi puffs) and the page (status row, board,
    entry, rules note), checked in 3 cases (offline winter night, live Christmas Eve dusk with 5 messages in a small
    window, Holi morning). squarelink.rs: SquareLink23's take/visible/post (16 stream lines, reports, looks, posts).
  - Bin: net.rs `request()` (WinHTTP, http/https, any method, body, streamed reading); sqnet.rs (the ntfy stream thread
    with zenko.py's backoff, posts on threads, connect 15 s after start when square_on, look updates); hubsquare.rs
    (800 ms paint, 90 ms street, Go online / rules bubble, Send with slow mode and the put-back on failure, report /
    block / copy menu on a message, the street's yukata / mask / festival preview menu, stall clicks -> z23_stall in
    squarelink.rs). Settings: the square_on check connects / disconnects, the server box is validated like setsrv.
  - Quirks copied: hub_build_square paints before the page is mapped, so the board starts at the top; the board's
    line numbers ignore the offline/quiet note's two lines (as zenko.py's ui["lines"] does).
- **Stage 1:** crates/zenko-art is an exact port of the sprite engine.
- **Stage 2a:** crates/zenko-sound, play reactions, speech bubble, right-click menu, basic sessions.
- **Stage 2b (commits 471e7b1 and the lock-in commit after it):**
  - distraction watch, nags, pep talks, auto-close and breaks (watch.rs)
  - timer panel (panel.rs)
  - new-session dialog (dialog.rs, tkw.rs)
  - Tk grid/pack layout maths (tkgrid.rs)
  - window icon (icon.rs)
  - roaming and the zenko19 routines (life.rs)
  - lock-in (lockin.rs) and the zenko21 pounce overlay (eat.rs)
- **Stage 2c:** what a finished session or lock-in earns (rewards.rs): hunger, the 61 ema badges (plain,
  tiered, secret: Friday 13th, full moon, New Year, birthday, 3 am, dawn), garden xp/health/stage-ups, journey minutes
  and new places, koi bait/gold, the zenko22 counters and 3-minute badge tick, unlocked accent colours (theme.rs).
  zenko_life.json gets zenko.py's start-up setdefaults in its order, so a file written by Rust is identical.
  Files: rewards.rs (new), data/rewards.json (tools/gen_rewards_data.py), lib.rs (`set_fake_now`, helpers),
  session.rs, lockin.rs, play.rs, theme.rs, main.rs (`life_startup`, `pump` each frame).
- **Stage 2d (latest):** tt.rs (timetable load/save, 5-minute and "time for" alerts, the "Start timetable item" menu
  line, ticking an item when its session completes, studied/counted + Ready to Fly badge, the zenko23 "take its ema
  down?" offer, pomodoro rounds), speak.rs (SAPI voice for remind_voice = english), zenko-sound/music.rs (the 3
  background loops, byte-identical float32 maths, CPython 3.12 Neumaier sum), bgm.rs (MCI player, spotify_window,
  media keys), music.rs (music_apply, player_poll, the tablet picture and buttons), slow.rs (30 s life tick, haiku,
  found gifts, facts, visiting fox, seasons/weather particles, weather URLs), net.rs (WinHTTP + weather_poll).
- **Stage 3a (latest):** battery meter on her tail (battery.rs), ema exam countdown on the belly plaque, and the
  Tk-like widget layer every window from here on is built with: ui.rs (lib: widget tree, Windows Tk 8.6 sizes for
  labels/entries/frames/canvases/PixelButton, tkPack.c pack, tkPlace.c place, round_frame cards, canvas items, a
  display list, pointer/keys/entry editing; fonts through the `Fonts` trait) and uiwin.rs (bin: GDI fonts, display
  list to gdi::Op, borderless topmost popups with the KEY colour see-through). First user: the daily check-in card
  (checkin.rs: open_checkin, checkin_save, chat_line, should_speak; opened by the 30 s tick, the menu and later chat).
  Fixed: the session dialog's entries were 2 px too small (tkEntry.c inset = highlight + border + XPAD).

- **Stage 3b:** the hub window. canvasdraw.rs (lib: a Tk canvas painted the way Tk 8.6 on Windows does:
  DisplayRectOval / polygon / line / text / image procs, TkMakeBezierCurve smoothing, ComputeTextBbox and image anchors,
  BlendComplexAlpha), tkpaint.rs (bin: tkWinDraw.c's pens, paths, StrokeInPieces, arcs, baseline text, photo blends),
  ui.rs canvases holding a tk canvas (`Draw::Tk`), place bordermode ignore, lowered widgets. hubwin.rs (the frame:
  zk_border wood tiles + fittings + crest, hub_titlebar with the Ctrl K pill and window buttons, tip bar with the
  fading TIPS, stage, zk_factor/zk_size label fonts, hub_zone, nav_list, badge pins, status line), hubanim.rs (stars
  twinkle, seasonal particles, the living logo with blink/head sway/curl and PAGE_POSE poses), hubw.rs (bin: the
  borderless window, DWM round corners, fade-in, drag, resize edges, min/max/close, sidebar hover + clicks, 170 ms
  re-fit). Menu "Open Zenko window" and open_hub_on_start open it; pages inside it are still empty.
  Fixed on the way: accessories() lacked headphones-with-music and the gym look.

- **Stage 3c (latest):** the Ask Zenko page and her offline chat. tktext.rs (Tk 8.6 text widget: word/char wrap, tags
  with priorities, spacing, margins, offsets, see/PICKPLACE, yview, dlineinfo/bbox, drawing; `yview scroll units/pages`
  and `moveto` incl. Tk keeping the pixel offset on line scrolls), mdtext.rs + mdtex_data.rs (md_segments, LaTeX and
  chemistry formatting, md_plain), chatpage.rs (open_chat(parent=pg): banner, chips, text, status, entry row, Mute,
  ZkScrollbar; _chat_insert and _chat_pump's typed replies), chat.rs + chat_data.rs + pydifflib.rs (chat_send,
  answer_local's own routes, fix_word/fix_typos/fix_first, expand_shorthand, learn_aliases_from, fox_voice,
  learn/forget/learned_reply with difflib's exact matching, learned_summary, life_forget, z19 poses + outfits, z16
  breathing/grounding/voice, life_route check-in + breathing, ask_llm's no-brain fallback), hubw.rs (pages built on
  first show and placed in the stage, z21_show's vertical slide with the motion level, typed replies every 14 ms,
  Enter/Send, chips, wheel 3 lines a notch, scrollbar drag/page, Mute, hello line on an empty chat).
  Fixed: learned.json's setdefault order (replies, sessions, distractions).

- **Stage 3d (latest):** the chat router's version routes and the planner, each checked line for line against zenko.py.
  ema.rs (zenko18 ema rack: ema_parse/when/left, add/list/move/rename/done/snooze/remove, ringing every 5 s, daily
  repeats; timetable add/next/today), plan.rs (plan_targets from deadlines.json, replan, half-hour plan_study_slots,
  plan_maybe from the 30 s tick, zenko23 emas that plan themselves: z23_ema_task, z23_plan_emas, the 0.9 s announce
  with its "Don't plan this one" button, noplan, "X takes N", "plan my emas", Town square line), z22.rs (fishing, koi
  book, passport, badges, square, Zenko Browser link), routes17.rs (z17 periodic table/calculator/dictionary/Bible refs
  + close/keep rules, z15 screen time read side/map/updates/pause, ib_route IA/EE/TOK words/limits/due dates/exam
  countdown, garden + delay-picker lines), gym.rs (weight + trend, food table with food_find/food_estimate/food_sane,
  water, split day, sleep, workout), books.rs (急 delay with undo / I'm back / bubble buttons, grades from text,
  books, bedtime, vision download line, bio facts, English tips). data/routes.json from tools/gen_routes_data.py.
  Start-up now runs z21_migrate_free (whole free hours become half hours), like zenko.py.
  The windows those lines open (periodic table, calculator, dictionary, Bible, koi book, fishing, delay picker, study
  books) are sent as commands the window side doesn't handle yet.

- **Stage 4a:** the Home, Daily and About you pages, each matching zenko.py's widget tree (place, size, text,
  font) in every golden case, plus their canvases (week chart, mood dots, 61-badge shelf) and pictures.
  homepage.rs, dailypage.rs, youpage.rs (new), pagekit.rs (new: hub_card, tt_btn/tt_entry, hub_scroller + wheel +
  scrollbar, glow_bar, zk_fonts, Zenko21's zk_wrap with z21_unwrap / flow + grid reflow / column stacking /
  z21_note_reflows). ui.rs: Checkbutton/Radiobutton (Windows and X11 geometry, `ui.x11` for tests), editable Text,
  label -width, pack(in_=), lift, uniform grid columns, destroy. hubw.rs: the three pages built on first show, Home's
  count-up and 1 s refresh, its buttons/Return/music keys, You's Save (button, Return, leaving a field), switches and
  Forget everything, Daily's moods, cards, check-in, breathing (command), homework, facts add/forget, badge views,
  badge hover tips and pin clicks, daily_refresh every second (skipped while typing), wheel on all three.
  Golden: tools/make_golden_page.py home|you|daily (records wrap pieces for wrapped labels and canvas text; the
  resized "small" cases also record them near the built font sizes). Tests: tests/home_page.rs, you_page.rs,
  daily_page.rs. The resized cases replay zenko.py's order (fonts scaled at the first size, first wrap at the new size).
  The breathing window itself isn't ported yet (garden, 4e); its button sends open_breathing.
- **Stage 3g:** guard.rs: deadline_reminders (15 s after start, then every 30 min), books_slow every 30 s
  (wind-down, bedtime nag with "10 more min" / "Goodnight~", burnout cap with a 15-min break, the rest-day and
  late-night lines; bedtime/wake default to DEFAULT_CONFIG's 23:00/06:00) + gym_water_nudge, screen_tick after
  study_tick (screen_classify/screen_site/screen_excluded, private windows remembered by handle, YouTube study
  videos, idle limits, the 1-hour screen_tell; counts wait in a cache that read_json applies, like zenko.py's
  in-memory life) and zk_slow_tick every minute (idle_quiz_check's pop quiz + Show answer / I knew it / Forgot /
  Later, ib_nudge_check, garden_check, screen_save_maybe, journey_check). Env.bubble = the speech bubble is up.
  hubwin.rs: z19_glow (the progress line and its head in the frame, every 120 ms) and the petal burst after a
  completed session. main.rs: "hub:<page>" chips now open pages, "lockin:N" works, quiz_on() sees a running quiz.
  zenko.py quirk copied: quiz_offers is cleared before its count is read back, so it is always 1.
- **Stage 3f:** the rest of the offline chat. calc.rs: Python's safe calculator (same regex prep, a
  Python-grammar parser, exact big ints, CPython float/complex pow, math errors, repr with "," grouping).
  extra.rs: extra_route (lock-in, pomodoro, focus N, reminders -> emas, weekly report, quiz, calc, define/translate
  web jobs, notes search with difflib ratio, todos, omikuji with weighted picks, JP word of the day, sing, outfits,
  bib, coats, rename, treats, plays, treasures, bond, sulk/sorry). lifechat.rs: life_route's rest (homework ->
  notebook, exams in words, free time, plan, "need N hours", countdown, flashcards + SRS review, quiz answers,
  facts, music, toggles, walk, streak/badges, how are you, haiku, visitor). miscroutes.rs: screen, Spotify (typo
  pass), apps (open_app_hook, Windows side to come in 5a), deadlines (find_dates/find_time), battery, notes LLM.
  Fixed on the way: ema relative times use Python datetime microseconds (py_dt_add), the planner announces from the
  time the line was sent (Planner.asked_at), "review my mistakes", the gift line goes through a timer, pick/haiku/
  visitor use the seeded rng like Python.
- **Stage 3e:** study.rs, zenko8's study smarts. study_tick (1 s, after tick_1s records the window) with
  study_classify / study_context_subject (override, notebook page, learned windows, classify_subject, sites, planned
  sessions, study apps/hints), study_commit -> slog/dlog/hourlog/unsorted, study_flush every 60 s (credit_minutes ->
  planned session auto_s and the 70% tick-off, or studied[exam]) + study_tidy, the "studying Bio?" ask with one-tap
  subject buttons (study_sort learns the window and its words), exam_for/planned_now/log_study, the reports
  (subject_minutes, best_hours, best_time_text, distraction_report, week_report, recap_text), study_slow every 30 s
  (study_missed with the re-plan note, the 21:00 recap, weak-subject alert, golden hour, "25 min X" buttons),
  conjugate_fr and study_route (I'm studying X / switch to, stop studying, what am I studying, logging hours,
  goals, recap, reports, notebook, test me, flashcards from notes; eli12 gives her "thinking" line and an
  `nb_ask:` command for the brains). Per-second commits wait in a queue that read_json("zenko_life.json") applies
  and the next save writes, like zenko.py's in-memory life saved once a minute.
  Fixed on the way: badges (and tier-ups) now also go into the chat log 2.5 s later (zenko.py's award does
  say + gift beep + chat_line; Rust only said it).

- **Stage 4b (commits 713fbad..fd057f7):** Timetable, Upcoming (clock painting, menus, calendar, IA/EE/TOK tracker) and
  Reminders (night shrine, plaques, wisps) pages, each matching zenko.py's golden cases and wired into the hub.
- **Stage 4c (601b1a9..8f8592b):** Settings and Customize pages; the Ctrl+K palette (search, items, reveal + glow),
  Ctrl+1..9, background page prebuild.
- **Stage 4d (ba03a4c..feb6422):** Study books shelf, the 8 open book pages (layout and pixels), practice generators and
  answer checks, the Books page in the hub, the Notes page (scratchpad filing, notebooks, pages).
- **Stage 4e (aa0cb92..b8c60bf, latest):** Screen time page; Exercise page; the Zen garden:
  - gardenart.rs: the garden scene (raster, tree, seasons, sky), bit-exact (golden/garden.json, 12 cases).
  - fishart.rs: all 32 koi (fish_pattern with CPython str seeding, fish_rgba), bit-exact (golden/fish.json, 192 cases).
    mt.rs gained random.gauss and str seeds. zenko-sound breath_tone: the breathing cue .wavs byte-exact (breath.json).
  - gardenpage.rs: the page (painting with Zenko by her tree, lanterns, fireflies, petals, pond koi, decor, the
    breathing guide over a dimmed garden, side panel with Breathe / Koi fishing / Grounding / ema tree / Recent / How
    it grows), the cast/bobber/ripples/jump frame, and the fishing cards (question, escape, catch with its buttons).
    Golden: make_golden_page.py garden, 6 cases (frames held still, one frame at a fixed clock and random 0.99).
  - koibook.rs + koiwin.rs: the koi book as its own titled window (tile grid with silhouettes, scroll, detail panel,
    pond toggle, hints). Golden: make_golden_page.py koibook, 3 cases. uiwin.rs gained open_window (a framed,
    resizable window that sends clicks/wheel/keys/resize to the app) and paints Tk canvases in popups too.
  - hubgarden.rs: the 50 ms garden_anim, foxfire flicker, breath_start/stop/finish (calm log, +0.1 health, done line,
    "Well done~", the tones via PlaySound), 5-4-3-2-1 grounding, Lock in / Plant a new seed, fishing (bait, free casts,
    golden bait, fish_question from your cards or the bank, fish_roll, fish_answer with srs_update, saved misses,
    pond/book/log, all fishing badges, z22_badge_check), the subject menu, keys 1-4 / Esc / Return.
    main.rs: chat and menu commands breath:k, grounding, fish_cast, koi_book open the garden and run there.
- **Batch 2026-12-02 (Rust-only features, not in zenko.py):**
  - Timetable "it's time" card (src/ttnow.rs, tt.rs `tt_now:i`, `tt_snooze`): opens the hub on Timetable, themed
    topmost card with her happy bounce, Start now / 5 more minutes / Not now. cfg tt_popup.
  - Priority-aware planner (plan.rs `plan_smart`, `plan_prio`, `prio_block`): per-deadline priority (life plan_prio,
    else from kind + days left), whole free runs carved into blocks by priority (low ~0.6x, high ~1.6x session) with a
    10 min breather; Upcoming targets card has a Low/Medium/High chip and half-hour steps for small jobs. cfg plan_smart.
  - Town square: sqnet.rs polls (`?poll=1`) when the stream stays silent (school proxies buffer streams), says when a
    filter page answers; squarepage.rs pins the message box and note to the bottom (`PY_LAYOUT` for the golden test).
  - Carried by the scruff (sit.rs `build_held`, lib.rs `held_sway`, Env.held): hand, happy eyes + tongue, longer body,
    pendulum swing from window speed, 4-frame paddling. cfg smooth_anim: 16-frame tails, half-lid blinks.
  - Peeking and the fullscreen ledge (peek.rs, sit.rs `build_ledge`, main.rs `fg_info`): behind the window you use,
    head out of its top/left/right for 18-35 s every few minutes; fullscreen -> squished on a shelf at the top-right
    with a foot hanging. Click pops her out. cfg peek_windows.
  - Browser: themed page right-click menu (win.rs ctx_items/ctx_pick with a deferral, chrome.html zb.ctx), tab-bar
    right-click "Auto-organize tabs" (topic groups added to prefs.js SUBJ).

- 2026-12-10 fixes (user report): **ema Edit** did nothing (zenko.py's "Edit ema" window was never ported, the pill
  only logged a trace). Now src/emaedit.rs builds it with the Ui toolkit (hub_card "Rewrite this ema", What / When /
  Every day, error line, Cancel / Save, Enter saves, Tab switches box), opened via hubrem `run:ema_edit\t<id>` ->
  main.rs hub_run/run_command, Outs routed in the uiwin loop. Logic in ema.rs: `ema_when_text` (the When box's start
  text), `ema_edit_read` (Save's checks + ema_parse), `Companion::ema_rewrite`. Golden: tools/make_golden_emaedit.py
  drives the real Tk dialog (9 cases) -> golden/emaedit.json, test tests/emaedit.rs. **Zenko Browser 0.5.1**: the
  shrine opens at every launch, in front of restored tabs (before, only with no saved tabs); old
  zenko-website.vercel.app addresses are ignored.

- 2026-12-10 icons (user: "icons are not showing up", make them better): ZenkoRust.exe had **no icon resource** (no
  build.rs), and ZenkoBrowser's build.rs only embedded one for MSVC-on-Windows, so the cross-built zips were blank.
  Now `crates/zenko-desktop/build.rs` and `browser/build.rs` embed resource 1 with winresource for MSVC and GNU
  (needs x86_64-w64-mingw32-windres when cross-building; a missing compiler is a cargo warning, not an error).
  Runtime: dialog.rs `res_icon(big)` loads resource 1 at SM_CXICON / SM_CXSMICON; `window_icons()` falls back to
  icon.rs icon_pixels (golden unchanged) only if the exe has none. Used by hub, dialog, Ui windows and the fox class.
  Browser: taskbar icon (ICON_BIG) at 48 px via with_taskbar_icon / set_taskbar_icon. Shortcuts and Apps & features
  point at the exe, so they pick the icon up. New art: tools/make_icons.py (+ examples/icon_sprite.rs, the real HD
  sprite) -> assets/icons/zenko.ico + zenko_browser.ico (copied to browser/assets): shared night-shrine squircle,
  gold rim, glow, stars, seigaiha; app = Zenko holding her ema, browser = torii + globe-moon with Zenko peeking;
  16-40 px drawn simpler (her face / torii). 256 px PNG entry, others classic 32-bit DIB. Browser 0.5.2.

## Architecture decisions (settled)
- **Logic lives in the library.** zenko-desktop lib = platform-free logic, tested on Linux. src/main.rs and the Windows-only modules (gdi, bubble, menu, panel, dialog, tkw, eat) handle the Win32 side.
- **The library never calls the OS.** Companion emits `Ev` events (Say, Beep, Ui, Command). The window side feeds it `Env` (work area, idle time, dragging) and reads `win_move`.
- **Drawing copies Tk's own GDI calls.** Shapes and widget geometry are ported from Tk's C source (tcltk/tk core-8-6-branch).
- **Data files are written exactly like Python's.** Same files in %APPDATA%\FoxBuddy and the same JSON format, using read-modify-write of only our own keys.
- **Quirks are copied too.** One example: zenko.py's window-edge nap never fires, so the port leaves it out.
- **New behaviour is opt-in by setting.** Rust-only features read cfg keys that default to off in the lib (golden tests
  build settings with Cfg::from and stay zenko.py-exact); Cfg::load turns them on for the app (plan_smart,
  smooth_anim, peek_windows, tt_popup).

## Tests (all passing on 2026-12-02: 80 test binaries, incl. plan_smart and carry_peek)
Run with `cargo test --release`. The golden files are made by the tools/ scripts.

| Area | Checked against |
|---|---|
| Sprite art | zenko.py's drawings |
| Sounds | zenko.py's .wav files |
| UI shapes | zenko.py's outlines |
| Distraction decisions (25 window titles) | zenko.py |
| Icon (8 themes) | zenko.py |
| Dialog layout | Real Tk, via `xvfb-run -a /usr/bin/python3.12 tools/make_golden_dialog.py` |
| Session and lock-in rewards (14 cases) | zenko.py's own methods, byte-for-byte zenko_life.json/stats.json, via `tools/make_golden_rewards.py` |
| Timetable alerts, read-aloud, ticking, ema offer (6 more cases in the same golden) | zenko.py, timetable.json byte-for-byte |
| Background music (3 loops + volume copy) | zenko.py's .wav bytes (sha256), `tools/make_golden_music.py` |
| Music tablet picture/buttons, parse_clock, weather URLs, geocode pick | zenko.py, `tools/make_golden_life.py` |
| Check-in card: 13 widgets' sizes/places + 20 canvas items in 3 themes, journal file | Real Tk running zenko.py's open_checkin / checkin_save, `xvfb-run -a /usr/bin/python3.12 tools/make_golden_checkin.py` |
| Hub sidebar: ~2,200 canvas items, moon/sun pixels, icons, text + picture boxes (4 cases) | Real zenko.py under Xvfb, `tools/make_golden_hub.py` |
| Hub frame: every widget's place/size/colours/fonts, border/title/pill items, wood tile pixels (2 cases) | Real zenko.py under Xvfb, `tools/make_golden_hubwin.py` |
| Living logo: mood, clothes, tails + body pixels on 14 pages x 4 times | Real zenko.py's hub_anim, `tools/make_golden_logo.py` |
| Battery meter, ema countdown | zenko.py draw_battery (golden/life.json), rule test |
| Pomodoro, life tick, visitor, weather particles | Rule tests (tests/pomo.rs, tests/life_bits.rs) |
| Behaviour, roaming, lock-in | Rule tests |
| Text widget: every display line, dlineinfo/bbox, yview after see/font changes | Real Tk (golden/hub_pages.json "texts", `tools/make_golden_page.py`) |
| Chat page: whole widget tree in 4 cases, restored + typed replies, 14 wheel/scrollbar steps, thumb items | Real zenko.py's Ask Zenko page, same tool |
| Markdown/LaTeX/chemistry segments (52 cases) | zenko.py's md_segments, `tools/make_golden_md.py` |
| Offline chat: 147 lines (replies incl. fox voice, brain hand-offs, check-in/breathing, session/break state, emas, timetable) + 3 ema ticks | Zenko23.chat_send with seeded random, `tools/make_golden_chat.py` |
| Planner + emas that plan themselves: 23 steps (replies, bubbles + buttons, whole timetable, plan_short/ema_short, deadline ids) | zenko.py with deadlines.json + free time, `tools/make_golden_plan.py` |
| Study tracker + study chat: 112 steps (window ticks, taps, study_slow, chat; lines, bubbles + buttons, commands, slog/dlog/hourlog/unsorted/win_subj/subj_words/goals/studied/said, timetable, self.st, deadline ids) | zenko.py with deadlines, timetable and study history set up, `tools/make_golden_study.py` |
| Calculator: 200+ expressions (ints, floats, complex, errors, grouping) | zenko.py's calc_eval, `tools/make_golden_calc.py` |
| Extra/life/misc chat: 229 lines (replies, bubbles, commands, extras, cfg, life, badges, emas, timetable, deadlines, session, pomodoro, lock-in, quiz, sulk) | Zenko23.chat_send with seeded random, `tools/make_golden_extra.py` |
| Sleep/burnout/water guard, deadline note, screen time (16 window kinds), pop quiz + taps, IB and garden nudges: 64 steps | zenko.py's own methods, `tools/make_golden_guard.py` |
| Focus glow + petal burst: every frame item in 10 cases | zenko.py's z19_glow on a recording canvas, `tools/make_golden_glow.py` |
| Zen garden scene (12), koi art (192), breathing tones (12) | zenko.py's pixels / .wav bytes, `tools/make_golden_garden.py`, `make_golden_fish.py`, `make_golden_breath.py` |
| Zen garden page: 6 cases (whole tree, every canvas item and picture, question + catch cards) and the koi book window: 3 cases | Real zenko.py under Xvfb, `tools/make_golden_page.py garden` / `koibook` |
| World map: 13 paintings (pixels) + the page in 3 cases (tree, every canvas item) | Real zenko.py, `tools/make_golden_map.py`, `tools/make_golden_page.py map` |
| Town square: 24 streets, 60 people, calendar, filters; the page in 3 cases; the link on 16 stream lines + 3 posts | zenko.py, `tools/make_golden_square.py`, `make_golden_page.py square`, `make_golden_squarelink.py` |
| Tool windows: periodic table (2), French dictionary (3), CG50 (55 key steps), Bible (2); CG maths, molar mass, Bible parsing, network/disk layer | Real zenko.py, `tools/make_golden_tools.py`, `make_golden_page.py tools` |
| Updater: shortcut bytes, version compare, update_check answers, exe check, download; browser link: summariser, cloze/split cards, inbox end to end, link file | zenko.py, `tools/make_golden_update.py`, `make_golden_zblink.py` |
| VOICEVOX finders/speakers, STT status, Spotify login/refresh/api with a pretend server | zenko.py, `tools/make_golden_voice.py` |
| 5b brains/web, eyes, files, food, reMarkable, timetable PDF, open_app, brain_pull, My sources | zenko.py with stub servers, `tools/make_golden_{brain,files,food,rm,apps,sources}.py`, `make_brain_data.py` |
| Version routes, Exercise, study books: 127 lines (replies, bubbles, what opens, IB tasks, rules, gym, timetable, grades, session, bedtime) | zenko.py with screen time/garden/stats/browser link set up, `tools/make_golden_routes.py` |

## Open problems
- Nothing has run on real Windows yet (Wine is broken here). New in 12-02 and untested there: the it's-time card's
  focus steal, peeking z-order behind another app, the fullscreen check, the browser's themed menu (WebView2 deferral
  while the page is hidden behind the overlay) and the square's polling fallback on the school network. The bubble, menu, panel, dialog and pounce still need screenshots from the user.
- Town square: the street rebuilds at once on a resize (zenko.py waits 250 ms); the street's random stream and the
  stalls' picks are Rust's own (zenko.py's are unseeded). The live ntfy link is untested here (no network to ntfy.sh
  in this sandbox): its parsing is golden-tested, the WinHTTP stream needs a try on Windows.
- Garden: fishing and breathing use Rust's random stream (zenko.py's is not reproducible either); breath_start doesn't hush
  VOICEVOX yet (5c). The garden cards' long labels aren't re-wrapped by zk_wrap (zenko.py's 140 ms after-map pass).
- The sidebar's side scenes are off (z22_unlocked isn't ported). Only the smooth motion
  level (45 ms) is used. The tkpaint StrokeInPieces path follows Tk core-8-6-branch; older 8.6 builds may differ.
- Voice, Spotify, the installer and updater are written but untested on Windows: the mic (waveIn), whisper/Piper
  helpers, VOICEVOX's run.exe, the Spotify browser login, registry/shortcut writes and the self-replacing update all
  need a real try. z18_init's one-time move of old chat reminders onto the ema rack isn't ported.
- Zenko Browser link: the session key the browser sees is a hash of the session (zenko.py uses id()); the same
  task restarted within 2 s keeps the key. A summary's "Reading..." bubble shows for 0.3 s (the built-in summariser
  is instant here; zenko.py runs it on a thread).
- Known gaps after 5b (docs/LEFTOVERS.md): the chat doesn't show an attached picture inline in the text (the chip and
  thumbnail are there; the Text port has no embedded images); pdf_text is our own extractor (close to pypdf);
  the reMarkable window has no scroll canvas; nb_start_test does nothing visible in zenko.py either.
  Network parts (Ollama, online brains, rmapi, USDA/OFF, the web) are tested against stub servers only.
- The rewards test doesn't replay the 5 s follow-up badge check (in these cases it awards nothing in Python either).

## Three mutes + full check + speed (2026-12-25)
- Done: three title-bar buttons (bell = sounds, bubble = speech, note = music), also in the fox's right-click menu, Ctrl+K,
  Settings and chat ("mute speech"). They no longer touch each other. `sound.rs` has `Mute`, `mutes()`, `migrate_mutes()`
  (cfg `mute_split`, set once: whoever had the old Voice pill off starts with sounds and speech muted); `voicehost.rs`
  `mute_changed` stops what is playing. French oral practice audio stays audible on purpose.
- Settings that did nothing now work: look at the mouse, sound volume, watch without a session, idle yawn, clear art cache,
  prebuild pages, planner options (replan at once), Start with Windows (`install.rs` `set_autostart`).
- New `filetalk.rs`: "summarise that file" and flashcards from a file (zenko.py had them; they answered nothing here).
- config.json is written whole (.part + rename), so a crash can't empty it.
- Speed: the hub's timer is 60/s only while you use it, 20/s behind another program, 4/s minimized (it was 60/s with a 1 ms
  system timer always); nothing is drawn for the desktop fox while she is hidden. `examples/idle_cost`: 0.3 ms a frame,
  about 0.5% of one core here.
- This branch holds PRs 37, 39, 40 and 41 merged together plus the laptop half of the phone sync.
- Tests: tests/mutes.rs (6), tests/phonesync.rs; the full suite passes (187).
- Problems: not run on real Windows (compiled only). Next: the user's Windows test, then merge.

## Phone holds everything (2026-12-25, new feature beyond zenko.py)
- Done: the phone app is the website now (android/ packs website/), so the laptop shares the whole shrine document with it,
  both ways. `src/phonesync.rs` (lib): diff (same patches as website/js/sync.js), z1p pieces for messages over 3800
  characters, `phone_sync` (the phone's edits into Zenko's files, answer = what it lacks) and `phone_push`.
- phonenet.rs: joins pieces, answers "sync", sends status and changes only while a phone spoke in the last 10 minutes.
- Decisions: ntfy.sh allows 250 messages a day per network; the old 90 s ping used them up ("laptop didn't answer").
  phone_doc.json keeps the document the phone was last sent, so usual answers are small patches; a mismatch sends it whole.
- Fixed: shrine.rs give_ids: a long plan numbered within one millisecond could give two blocks the same id.
- Tests: tests/phonesync.rs, plus an end-to-end run of the real page, a local ntfy server and this crate. Windows check clean.
- Problems: ntfy.sh refuses posts from the cloud, so the live relay is only tested with a local server.
- Next: the user's test with a real phone and laptop.

## Phone companion (2026-12-10, new feature beyond zenko.py)
- Done: the desktop half of the Android app in ../android/. `src/phone.rs` (lib): pairing (random ntfy topic +
  AES-256-GCM key), sealed messages (`z1.` + b64url(nonce|GCM(raw deflate(JSON)))), the agenda (7 days of
  timetable blocks, daily/one-off emas, deadlines, anytime emas, a 60-day "soon" list), trimming to one ntfy
  message, health merging and the Exercise page line, the "pair phone" chat words and the QR pairing page (SVG).
  `src/phonenet.rs` (bin, Windows): opens the pairing page, posts the agenda when it changes (or every 2 h) to
  `<topic>d`, polls `<topic>p` every 90 s for Fitbit days ("health"), "done" ticks and "hello".
- Files: src/phone.rs, src/phonenet.rs, tests/phone.rs, chat.rs (pair words before the router), gympage.rs + hubgym.rs (Fitbit line
  under the Daily card, only when gym["_fitbit"] is set so goldens are unchanged), main.rs (phonenet::tick).
- Decisions: relay = ntfy.sh (free, no account, also used by the Town square); the key travels only in the QR code
  on the laptop's screen; the Gemini key of the online brain goes along in the QR so the phone can answer small
  questions without the laptop. The phone app follows the website's look (no pixel art; user's call). Data files: phone.json (pairing + sync state), phone_health.json.
- Tests: tests/phone.rs (5) incl. a shared vector with android/core (Kotlin opens Rust's message, Rust opens Kotlin's);
  full suite: 75 test binaries pass. Windows cross-build OK. ntfy itself is unreachable from this sandbox: the live
  relay needs a try on real devices.

## Phone remote (2026-12-12)
- Done: the phone is now a remote for the laptop. phone.rs: `status()` / `status_hash()` / `Companion::phone_status()`
  (session task/planned/elapsed/paused/dist/ref, break, lock-in until, today's focused seconds) and
  `Companion::phone_command(now, c, v)` for start (a timetable ref starts that block as itself) / pause / resume /
  finish / stop / break / endbreak / lockin / unlock / ping. phonenet.rs: one long-lived ntfy /json stream on the
  phone topic replaces the 90 s poll (a tap reaches Zenko in about a second; reconnects with backoff; message ids
  de-duplicated; commands older than 2 min ignored), and status posts within ~4 s of any change, every 3 min while
  something runs, and on every command/ping.
- Files: crates/zenko-desktop/src/phone.rs, phonenet.rs, tests/phone.rs (remote_status_and_commands).
- Tests: tests/phone.rs 6/6 pass; Windows cross-check (x86_64-pc-windows-msvc) clean. Live ntfy still untested here.

## 2026-12-12: website look (shrine_look), 60fps, voice volume, Day Scroll, booklets
All new behaviour sits behind cfg `shrine_look` (on in Cfg::load, off in Cfg::from) and `Theme.shrine`, so every golden
still compares against zenko.py unchanged.
- Look: `skin.rs` paints the hub's draw list with tiny-skia (anti-aliased) into a DIB back buffer, GDI text on top.
  Website fonts bundled (assets/fonts, made by tools/app_fonts.py from Bodoni Moda/Jost): Zenko Display for titles,
  Zenko Sans for the UI, with a Zen Maru Gothic fallback per run for glyphs they lack (gdi.rs). Palette = website
  colours tinted by the theme (theme::shrine_realm). Buttons: hexagon plates, the main one leaf-gold metal. The wood
  border, sidebar scene and icons are kept on purpose (the user likes them).
- 60fps: 16 ms timer + timeBeginPeriod(1); HubAnim.step and glide_by scale motion by frame time; a page change blends
  two snapshots (0.26 s, rise 18 px, ease-out) instead of relayouting every frame; damage boxes paint separately.
  Before: 45 ms timer (~22fps) and a 0.23 s slide that relaid and repainted the whole window each frame. After: draw
  list 0.2-0.9 ms, full-window paint 15-27 ms in the Linux preview (most frames paint only damage boxes).
- Voice: title-bar Voice/Hushed pill + Settings > voice: on/off and voice_volume (20/45/70/100, default 45), apart from
  the music. WAVs are scaled in memory (sound::scaled_wav, SND_MEMORY); SAPI uses ISpVoice::SetVolume. Piper isn't
  scaled.
- Upcoming: website-style clock (draw_clock_shrine, same rings, free-hour marking and hover info) and `dayscroll.rs`
  beside it: drag to move, lower edge to stretch, drag on empty space for a new block, double-click locks; repeating
  timetable items are locked. Edits write timetable.json (hubup::scroll_apply). The autoplanner is unchanged.
- Booklets: `booklet.rs` Chemistry data booklet + Math AA SL formula booklet (study copies, labelled unofficial), search
  as you type, section chips. Opened from the Chemistry/Math books, Ctrl+K, chat ("data booklet", "formula booklet").
- Preview: `cargo build --release --example hubshot`, then `APPDATA=<dir> target/release/examples/hubshot out.png
  <home|daily|deadlines|chem|math> [w h theme query]`.
- Tests: full suite 75 binaries pass (new: dayscroll x2, booklet, sound wav gain). Windows cross-build clean.
- Open: nothing ran on real Windows yet (ClearType text over the tiny-skia layer, the slide blend, SAPI volume).

## 2026-12-18: chosen study dates and times for the planner
- plan.rs: `When` (one date or a weekday, from..to hours), `when_list` (life["plan_when"][id], past dates dropped),
  `Target.when`. `day_runs` splits open time into runs of one kind (general free / chosen by which targets); a target
  with chosen times only uses those (they count as free even when not marked), others only general free time. With
  nothing chosen the runs are exactly the old ones (goldens unchanged). Both planners (even blocks and plan_smart).
  plan_sig includes plan_when.
- Upcoming page (uppage.rs/hubup.rs): a calendar day (today or later) puts the clock in date mode ("Only Sun 20 Dec",
  Back to weekly / Use weekly hours / Not free) writing free_dates[date]; quick add has a "for" menu (free time or one
  exam/deadline) that adds/cuts chosen times; "Chosen times" list with ✕. hubshot: UP_PICK=n picks a day.
- Tests: tests/plan_when.rs (4). Full suite + Windows cross-build.

## 2026-12-18: booklet scrolling, bigger ema, general check
- Booklets "didn't work": their text box never scrolled (no wheel/scrollbar handling), so only the first screen
  showed. `toolwin::{text_at, wheel_text, key_scroll, bar_to}` + `toolwins::scroll_out` now give every study-tool
  window (booklets, periodic table, French, calculator, Bible notes/study) wheel, PageUp/PageDown and a draggable
  slim scrollbar; the reMarkable/distractions/brain/ttnow windows scroll with the wheel (main.rs OUT loop).
- Frame fox's ema: dot size 3z/2 -> 2z (the classic ema's size; at 1x it was half size). `examples/ema_shot`.
- General check (things that silently did nothing): palette "Talk" (now conv_start), palette "Export timetable as
  PDF", Notes "reMarkable" (hub_run now forwards conv_start/export_pdf/rm_window/open_*/music_preset:* to
  run_command); palette books and chat "open my grades/French book/shelf" (hubw::book_open + hubbook::want);
  Settings music presets Play (music_preset:i) and Use now (now-playing song saved as a Song preset); presets were
  not saved before the first save (cfg had none, so the 3 rows were skipped).
- Tests: new tests/booklet_win.rs (3: search letter by letter, chips, sizes, scrolling). Full suite: 76 zenko-desktop
  binaries + workspace pass; Windows cross-build clean, no warnings.

## Next recommended task
The user tries ZenkoRust.exe on Windows and reports differences; then fix what they find. The user should try ZenkoRust.exe on Windows: every Win32 part (bubble, menus, mic, VOICEVOX, Spotify login, installer, updater) is untested there.

## Gotchas
- The repo root has a tracked `__pycache__/`. Never delete it, and run Python with bytecode writing turned off.
- Rewards golden: `python3 tools/make_golden_rewards.py` pins the clock (UTC) and stubs only screen parts.
- make_golden_chat.py sleeps 0.25 s per line so after(200) actions land on their own line, and records the session's
  elapsed time before each line ("pre"); the Rust test sets it. Python's chat_log must be kept (the page greets an
  empty log).
- make_golden_plan.py / make_golden_routes.py stub the other timers on the class (study_missed, deadline_reminders,
  check_timetable, update_tick, journey_check, z22_badge_check, _life_slow) and point FOX_FOOD_BASE at a dead port.
  Copy Python lists/dicts (json round trip) before recording them: later lines mutate them in place.
- make_golden_study.py also stubs `tick` (the app's own 1 s tick would overwrite _last_fg with the empty Xvfb
  window), `books_slow_tick` and `study_slow_tick`, pins time.monotonic, and sleeps 2.7 s per step so badges'
  after(2500) land on their own step.
- make_golden_extra.py moves the fake clock 2.7 s and sleeps 2.7 s per line, so Tk's real after() timers and the
  fake clock stay in step; the Rust test pumps at now+2.7. Python's idle pose lines (IDLE_LINES) are filtered out.
- make_golden_guard.py cancels the start-up greeting's bubble_job (or the pop quiz never shows) and reseeds random
  inside screen_tell (other after() jobs can use random first); the Rust test reseeds before pump the same way.
- make_golden_page.py garden drops after(50) frames, the 230 ms foxfire flicker and breath_start's second panel, pins
  time.monotonic/random.random only inside `_final`, and ends with zk_fit (a panel rebuilt there misses its Map scaling).
- Cross-compile with `cargo build --release --target x86_64-pc-windows-gnu`.

## Study guides for every subject + the Bible window (2026-12-22, new beyond zenko.py)
- User: "PROPER diagrams for EVERYTHING ... bigger text, questions at the end, works full screen, thorough tests, THIS INCLUDES the Bible".
- Guides: French 63, Bio HL 42, Chem HL 31, Math AA SL 32, Psych SL 28, English 33, Bible 93 (27 topics + one per book). Every page ends with `@qa` questions. All text is original; Bible quotes are KJV.
- Files:
  - data/guides/*.txt and data/french/*.txt: the content. Block format is at the top of src/guide.rs (was frguide.rs); bible_books.txt is a compact form that guide.rs `bible_books()` expands into `b_<code>` pages.
  - src/guide.rs (blocks, search, cards, `STYLES` = one look per book), src/guide/fig.rs (figures, graphs, nets), bookpage.rs `Guide` (the tab), src/bibleview.rs (Bible window: Read, Study, Guide; `BibleWin.sh`, only with `th.shrine`).
- Decisions: letters A-/A+ shared by all books (life.book_state.guide.size); a small book page (under 720 px) shows the page or the list, not both; the Bible view is saved in life.bible_view; zenko.py's look is untouched (goldens pass).
- Tests: tests/guide.rs (8): text well formed, all pages at 5 widths/sizes with and without Test me stay inside the canvas, links and verses exist, every chapter of 66 books covered, book tab and Bible window by clicks in several window sizes. All 81 test groups pass. Preview: examples/hubshot `frg_<page>` (FRG_BOOK, FRG, FRG_FULL, FRG_LIST) and `bible_read|study|<page>`.
- Problems: not run on real Windows. Exam paper marks/timings in the guides are from Claude's knowledge, not checked against an IB document.
- Next: the user's Windows look; teacher's copy for the exam numbers; merge after PRs 39/40 (hubshot.rs may need a small merge).

## French guide tab (2026-12-22, new beyond zenko.py)
- User: "add more stuff for French ... colour coded, many visual stimuli (not pictures but arrows, flowcharts, diagrams) ... everything I ever need for French in a French tab in the study book".
- The French book opens on "French guide" (63 pages); "Tutor & practice" is the old page, unchanged. Pages: basics 9, verbs 15 (with a verb explorer), sentences 9, IB words 19 (all 20 prescribed topics + false friends), exam 11. All text is original.
- Files:
  - data/french/*.txt: the content, in a small block format (documented at the top of src/guide.rs). To add a page, add a `# id | kanji | Title | Group | subtitle` section; no code needed.
  - src/guide.rs: parser, layout and drawing on one canvas (24 block kinds: steps, tree, timeline, tiles, swap, mind, boot, house ...), search, flashcards, verb tenses.
  - src/bookpage.rs `Guide` + `bk:frg:*` commands; src/hubbook.rs `frg_say` / `frg_cards`; src/speak.rs `say_french` (needs a French Windows voice); src/study.rs `verb_parts` (split out of conjugate_fr, same results).
- Decisions: only with Theme.shrine, so the zenko.py goldens still match. One colour per job everywhere (masculine blue, feminine pink, subject gold, verb green, helper orange, ending coral, negative violet ...). A narrow page turns trees into indented lists and hides the blackboard.
- Test me covers answers (click to open); the page and tab are remembered in life.book_state.french.
- Tests: tests/frguide.rs (6: text format, every page at 4 widths with and without Test me, covers, search/cards, verbs, the tab by clicks). Preview: `FRG_FULL=1 hubshot out.png frg_<id> 1400 900` (FRG=test|tutor|find:word).
- Limits: not run on real Windows yet; Paper 1's split of marks per task is from general knowledge (the page says the teacher's copy wins).
- Next: user's look check; more model texts or topics as text sections.

## Exam prep: syllabus window + paste a plan (2026-12-19, new beyond zenko.py)
- Done:
  - `src/syllabus.rs` + `data/syllabus/{bio,chem,math,psych,english,french}.txt`: one tool window ("syllabus") for the
    user's six IB subjects. 149 topics, 688 flashcards, Zenko's own short notes (no third-party notes copied: the
    app is public), "read more" buttons that open a site search (BioNinja, MSJChem, Chemguide, AccelerateMyEdu,
    IB Psych Hub, Themantic, IB English Guys, Français Facile, TV5MONDE).
  - Per-topic 1-5 confidence scale (Lost..Nailed) in life["syllabus"][subject][code]; pressing the same level clears
    it. Colour pips in the list, ratings bar, "Weakest next". Card run: Show answer / Got it / Missed it (keys Space,
    Right, Left); missed cards are copied (once) into the review deck life["cards"].
  - `src/planpaste.rs`: "Paste a plan" window. Lines `exam|deadline|block|every`, strict dates, duplicate-free apply
    into deadlines.json + timetable.json. Pasted exams/deadlines get `noplan` (plan_targets now skips noplan) unless
    the line ends with `| plan`. uiwin paste keeps newlines when an editable Text has focus (Ui::text_edit is pub).
  - Entry points: subject book tool bar (shrine look only, goldens unchanged), Ctrl+K rows, chat ("bio syllabus",
    "syllabus", "paste plan"), hub_run passes open_syllabus:* / plan_paste.
  - Text boxes re-run `update` in fit: new content at the same size wasn't laid out again (stale text).
- Files: src/{syllabus,planpaste}.rs, toolwins.rs, bookpage.rs, hubw.rs, routes17.rs, main.rs, uiwin.rs, ui.rs,
  plan.rs, lib.rs, examples/hubshot.rs (syl_<key> / plan_paste pages), tests/{syllabus,plan_paste}.rs.
- Tests: full suite 80 groups / 141 tests pass; Windows gnu build clean. Zip: rust_rewrite/ZenkoRust-2026-12-19-exam-prep.zip.
- Open: not run on real Windows yet (list wheel scroll, clipboard paste). Psych content follows the 2027 guide as
  the earlier notes describe it; the user should check studies against their teacher's.
- Next: user feedback on the windows; maybe show syllabus ratings on the Upcoming planner.

## Full animation set from the 18 Dec asset sheet (2026-12-18)
- Done:
  - The user's rig asset sheet, drawn from the forest Zenko, is checked and converted: x0.42 to her pixel size, snapped to the master palette, 1px outline.
  - 22 new clips: walk, run, stand, sniff, shake, crouch, rear, leap, dive, land, playbow, stretch, stretchb, lie, doze, liedown, sleep, wake, groom, highfive, munch, sulk (back view).
  - The forest rig idle, moods and touch clips are kept as they were.
- Hitbox: touch zones (nose, head, tails, belly) and the ema/tablet buttons are measured on the picture actually drawn (`ff_rect`, `ff_tab`, `play::ff_zone_at`). The forest fox faces right, so the old classic zones were mirrored.
- Wiring:
  - qwalk plays walk (run while chasing, `Player::fast`).
  - `rig*:pose:*` life routines play `rig_clip(pose)`.
  - lick/lick2 play groom, munch plays munch, highfive plays highfive.
  - A break plays lie (`Player::rest`).
  - Curling up plays liedown, then sleep, then wake.
- Files:
  - tools/fox_rig/sheet/ (README, slice, conv, srig, walk, clips)
  - tools/framefox_pack2.py (`DIR:*` and `_anchor`)
  - assets/framefox/rig_sheet_2026-12-18.png
  - frames.bin (42 clips)
  - fox_gallery is now 480x280
- Tests: tests/framefox.rs has 6 tests (new: walks_routines_and_paws, touch_zones_follow_the_forest_fox).
- Limits: listed in docs/FOX_ANIMATIONS.md (curled ball, true leap pose, props, outfits). The sheet heads are slightly rounder and more front-facing than the master head.

## Forest-fox rig (2026-12-17)
- User chose the forest fox only (parts pack used just for effect icons). tools/fox_rig/ authors 21 clips from master.png with whole-pixel part moves + drawn faces; tools/framefox_pack2.py packs them on one shared anchor, plus the 14 Dec sheet liedown/sleep/wake.
- framefox::INTERACTIONS + clip_for(): state/mood -> clip table; Player.look follows the mouse (lookL/R/U). lib.rs shows the frame fox for idle/focus/blink, any mapped state or mood, and curl; everything else is the classic fox.
- examples/fox_gallery.rs = the test screen (every clip, or --list). Coverage + missing art: docs/FOX_ANIMATIONS.md.

## Sleep/happy sheet (2026-12-14)
- User sent one more 8x8 sheet (lie down, sleep, wake, yawn/stretch, petted, happy). tools/framefox_sheet2.py slices it (x0.78) next to the handmade idle/blink/flick.
- lib.rs ff_on now also covers curled (liedown -> sleep -> wake), happy mood, and touch states giggle/boop/boop2/hearts/highfive/sing/yawn; walks, runs, grooming and games stay classic. Leaving through a classic pose clears a pending wake.
- pick: giggle/boop2 -> pet, hearts/highfive/sing or mood happy -> happy, yawn -> yawn (holds last frame), boop -> blink.
- 76 test groups pass. Zip: rust_rewrite/ZenkoRust-2026-12-14-sleep-happy.zip.

## Handmade idle + classic fox (2026-12-13 evening, replaces the sheet fox)
- User: keep only the handmade idle (zenko_idle_handmade.mp4); every other animation goes back to the classic pixel fox.
- frames.bin now holds just idle/blink/flick from bd857d0. lib.rs sets ff_on only when frame_fox is on, she is not curled, mood is idle/focus and state is idle/focus/blink; otherwise the classic renderer draws her, so walk/run/sleep/moods/touch reactions are the classic ones. Foxfire uses the handmade anchors only while ff_on.
- Tests: framefox.rs updated (clips are idle/blink/flick; a happy mood tick is classic). 76 test groups pass. Zip: rust_rewrite/ZenkoRust-2026-12-13-handmade-idle.zip.

## Final fox from the user's ChatGPT sheets (2026-12-13, replaces the handmade clips)
- User rejected the redrawn run/groom/sleep and chose their final ChatGPT sheets, accepting small inconsistencies.
- tools/framefox_sheets.py slices them (green keyed, spill removed, colours untouched, x0.8 box scale, aligned by alpha correlation) -> tools/framefox_pack.py -> assets/framefox/frames.bin.
- Clips: idle 8, blink 4, flick 8 (look-around), walk 8, run 8, hop 8, happy 8, sad 8 (turns her back), groom 8, liedown/sleep/wake 1 (one sleeping pose).
- framefox::Player::pick: touch states now play: giggle/boop2/sing -> happy, hearts/highfive -> hop, sulk or mood sad -> sad (holds last frame), munch -> groom, boop/yawn -> blink.
- Foxfire anchors moved round her tails. Tests: framefox.rs updated; all 76 test groups pass. Zip: rust_rewrite/ZenkoRust-2026-12-13-final-sheets.zip.

## Handmade pixel fox, frame by frame (2026-12-13, new feature beyond zenko.py, user's call)
- History: painted SDF fox, tween rig, then ChatGPT sprite sheets were all REJECTED (the sheets were
  inconsistent frame to frame, "flickers like a fire", too dark). The user loved the handmade idle: every
  frame built by Claude from ONE master drawing (assets/framefox/master.png, 114x96, from their forest
  reference) with whole-pixel edits only. Keep that method for any new pose.
- cfg `frame_fox` (off in the lib, on in Cfg::load). `src/framefox.rs`: assets/framefox/frames.bin (ZFF1,
  230 KB) clips idle 8 (tail sway + breath), blink 4, flick 4 (ear), walk 8, run 8, happy 8, groom 8,
  liedown 8, sleep 8, wake 8. Player: idle/focus/alert -> idle (+ ear flick every 7-21 s), blink state ->
  blink, qwalk{L,R}N -> walk frame N (mirrored for L), rig* -> run, lick -> groom, mood happy -> happy, curl
  -> liedown once then sleep, un-curl -> wake once; 0.14 s dissolve between clips. Frames shown at z x with
  nearest neighbour (crisp). lib.rs draw_frame_fox: anchor (colw+50z, fox_y+76z), wooden ema + clock
  (draw_belly_at) or music tablet at her chest while she sits; foxfire anchors moved off her face;
  carry/peek/ledge still use the old sprite.
- Tools: tools/framefox_build/ (README), tools/framefox_pack.py. Tests: tests/framefox.rs.
- Next: user's look check on Windows; carry/peek/ledge and hub sidebar poses in the new art; outfits.

## French oral practice (2026-12-22, new beyond zenko.py)
- User picked it from a list of ideas (school mock oral 8-10 Feb 2027, final oral 1-3 Mar). Opens from the French book's "Oral practice" button (shrine look only), Ctrl+K, or "french oral" / "mock oral" in chat.
- Modes: full mock (choose 1 of 2 pictures, 15 min of preparation, presentation, questions on the picture, general talk on another theme), quick 5 questions, one picture. She asks aloud, times each answer, then shows points, fixes, richer phrases and a spoken model answer. Report at the end; weak and unseen questions come first next time.
- Files: src/oral.rs (bank, checks, records), src/oralwin.rs (window), toolwins.rs (host), ears.rs / voice.rs (French whisper), voicehost.rs (clips), data/oral/ (french.txt = all the text, 10 pictures, voice.bin), tests/oral.rs. hubshot page `oral`.
- To change the text: edit data/oral/french.txt, then run tools/make_oral_voice.py (it re-records only changed lines). Pictures: tools/make_oral_scenes.py.
- Decisions: the voice is pre-recorded (Supertonic 3, model OpenRAIL-M, code MIT), so no French Windows voice is needed. Answers are heard by offline whisper with a multilingual model, a one-time download; without it you type. The built-in check is rules only (tense, opinion, reason, linking words, length, common slips); "Ask Zenko" uses the online brain or Ollama. Its points are not IB marks. New dependency: lewton (Ogg Vorbis).
- Problems: nothing here has run on real Windows (microphone, model download, playback). The Hugging Face download links couldn't be reached from the build machine.
- Tests: the full suite passes on top of PR 37. Zip: rust_rewrite/ZenkoRust-2026-12-22-all.zip (a trial app with PRs 37, 39, 40 and 41 together; 178 tests pass on that mix).
- Next: the user's Windows try; adding pictures and questions like the ones their teacher uses.
