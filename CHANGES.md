# Zenko changes

## v2026.12.08-zenko24
**Zenko and the Zenko Shrine website are now one.**
- **Live sync.** Open the shrine website while Zenko is running and press "Link with Zenko" in any hall. Zenko asks once whether that page may sync; choose "Link them". From then on, everything moves both ways within a few seconds:
  - your timetable (blocks made on the website, including weekday and weekly ones, show up in Zenko's planner, and hers on the website),
  - what's coming up: Upcoming deadlines and ema reminders (tick, add, rename or remove them on either side),
  - study time per subject (Zenko's tracked hours appear on the website; minutes logged on the website count in Zenko, once),
  - check-ins (mood and note), body weight, subject names and weekly goals,
  - and everything else in the sanctuary (objectives, books, notes, habits, reflections, workouts, ward) is kept by Zenko, so every browser on this PC shows the same sanctuary.
- **Private by design.** The website talks to Zenko directly on this PC (127.0.0.1); nothing is uploaded anywhere, and only pages you allowed can read or write.
- **"Open in the app" opens instantly** once linked, without the browser's "open Zenko?" question.
- Zenko Browser 0.5.0 uses the shrine as its home page.

## v2026.12.08-zenko23.1

A small update that connects Zenko with the Zenko Shrine website. Your saved data and settings carry over.

- **Open Zenko from the website.** Zenko now registers a `zenko://` link for your Windows account (no admin needed). The "Open Zenko" button on the website, and the "Open in the app" button in each hall, wake her up and open the matching page: Path opens your timetable, Library your notebook, Mountain the exercise page, Pond your daily page. If she's already running she pops up instead of starting twice.
- The link is registered the first time this version runs, and removed if you uninstall Zenko.

## v2026.11.25-zenko23

Zenko 23 lets your ema reminders plan their own study time, turns the Town square into a festival street, and links study sessions with Zenko Browser's focus mode. Your saved data and settings carry over.

- **Emas that plan themselves.** Hang a homework-like ema ("finish bio IA draft by friday", "revise chem organic", "maths past paper 1 on saturday") and Zenko finds study time for it in your free half hours (the Upcoming clock) before it's due, around your exam plan. She tells you when she planned it, and the sessions show on your timetable and in the Upcoming plan as "Ema: ...".
  - She guesses how long a task takes (an IA or essay 2 h, a past paper 1.5 h, homework 45 min, revision 1 h, reading 30 min) or uses what you write ("revise bio for 2 hours"). Say "bio IA takes 3 hours" to change it.
  - An ema with no date gets planned within three days. An ema at a set time ("study french at 5pm", "call mum at 6pm") keeps that time free instead.
  - When you tick off the last session she asks if she can take the ema down. Daily emas (like "drink water every day") are never planned.
  - Say "plan my emas" to see it all, or "don't plan call mum". Settings > Emas that plan themselves turns it off.
- **The Town square is a festival street now.** A little country town on festival night above the chat: machiya houses with lit lattices, strings of chochin lanterns that flicker, yatai stalls (takoyaki, goldfish scooping, candy apples, shaved ice, masks...), a yagura with a taiko drum, a crowd walking by in yukata, and fireworks. The sky follows the time of day.
  - **Everyone in the chat walks in the crowd** with their name above them, and new messages pop up as speech bubbles over their heads. You're there too, as a fox in a yukata. Right-click the street to pick your yukata colour or wear a fox mask; others see your look.
  - **Click the stalls:** feed Zenko takoyaki, scoop a goldfish (+1 koi bait), draw an omikuji fortune once a day, try the shooting gallery, buy a charm.
  - **Real festival dates.** The street dresses up for New Year, Setsubun, Valentine's Day, Hina-matsuri, Holi, hanami, Children's Day, Tanabata, summer matsuri, Obon (bon-odori dancers), Tsukimi, Halloween (pumpkins, witches, little ghosts, bats), Diwali (diyas, rangoli), Christmas (snow, a big tree, Santa hats) and New Year's Eve, with the seasons in between (autumn leaves right now). The banner says which festival is next. Right-click > Preview a festival to see any of them.
- **Study sessions turn on Zenko Browser's focus mode.** Start a focus session or lock-in and the browser's focus mode switches on at once; it switches off when the session ends. Distracting sites rest behind a shoji screen that slides shut, with your session and minutes left on a hanging ema.
- New chat commands: "plan my emas", "X takes 2 hours", "don't plan X", "festival".

## v2026.11.25-zenko22

Zenko 22 adds koi fishing, a much longer journey, lots more badges, the Town square and a real link with Zenko Browser. Your saved data and settings carry over.

- **Koi fishing in the Zen garden.** Cast a line in the pond (the 釣り · Koi fishing card, or say "go fishing"). When something bites, answer a question to reel it in: one of your due flashcards, or a question from a bank of about 110 (your six IB subjects, general knowledge and Japan). Harder questions and deeper water bring rarer fish.
  - 32 kinds of fish, from medaka and goldfish to ogon, kujaku, tanchō and the legendary Ryū and Kitsunebi. Each fish you catch has its own pattern and size. They're drawn as proper pixel art with scales, fins and sheen.
  - Some only bite at night, in rain or snow, in a season, or under a full moon.
  - A koi book with silhouettes of what you haven't caught yet, and up to 6 favourites swimming in your pond.
  - 3 free casts a day; focus time earns bait (one per 10 minutes) and 25-minute lock-ins earn golden bait. Study hours unlock better rods (Lacquer, Silver, Dragon) and lanterns that help at night.
- **The journey goes on after Japan.** When Zenko has visited all 18 Japanese places she carries on: Kyoto through the four seasons, Korea, China, the Silk Road, then the old legends (Penglai, Kunlun, the Dragon Palace, the Moon Palace and more). 31 new places up to 450 focus hours, each with its own drawn map, a story, a "did you know" and Zenko's line.
  - Every place has a small quiz: answer it for a gold seal in your **passport**, a stamp page for each region.
  - Places unlock rewards: travel outfits (snow coat, bingata, furisode, hanbok, hanfu, traveller's cloak, hagoromo), speech-bubble styles, garden decorations (deer, sea torii, maple, Korean lantern, pine, camel, moon rabbit, stone kitsune), sidebar scenes and new accent colours. Pick them in Customize.
- **Many more ema badges.** 61 now: 15 come in bronze, silver and gold tiers (hours, sessions, flashcards, fish, places and more), 16 new ones, and 12 secret ones that show as "?" until you find them. Click an earned plaque to pin up to 3 to the sidebar. Filters for All, Earned, Tiers and Secret.
- **Her speech bubble grows with her.** At Large and Huge sizes the bubble, its text and buttons scale up too (Customize > Speech bubble can turn this off).
- **Town square (new page).** One shared chat room for everyone using Zenko, online only. Pick a nickname (it shows with a short tag like #7fe7). Links, phone numbers, emails and social handles are removed, rude words are hidden, there's a 15-second slow mode, and you can right-click a message to report or block. Three reports hide a message for everyone. It uses the free ntfy.sh relay, so there's nothing to set up (Settings > Town square can point it at another ntfy server). It's off until you press Go online.
- **Zenko Browser link.** Zenko and the browser now see each other: a light in her sidebar (and a fox button in the browser) glows when both are open. She shares your upcoming deadlines, today's plan and ema reminders with the browser's new tab. Things you send from the browser's right-click Zenko menu arrive here: summaries (in her bubble and Chat, with "Save to notes"), flashcards, "quiz me on this page" cards, and dates as Upcoming deadlines or ema reminders. When you settle on a page in the browser she may notice what you're reading (at most every 10 minutes, never during a focus session; Settings can turn this off).
- New chat commands: "go fishing", "koi book", "passport", "badges", "town square", "browser".

## v2026.11.24-zenko21.3

- **Zenko Browser can hand things to Zenko.** Text you send from the browser (right-click > "Send to Zenko notes", the notes side panel, the InThinking "Send key terms to Zenko" button, or a page clip) lands in your Notes scratchpad and files itself into the right subject notebook. Dates you select in the browser (right-click > "Add to Zenko reminders", e.g. "Due Fri 28 Nov") hang on the ema rack. Zenko checks every few seconds and tells you when something arrives.

## v2026.11.24-zenko21.2

- **Zenko knows Zenko Browser.** She now treats the new Zenko Browser like Edge or Chrome: study time on its pages (and in its Claude panel) is logged for the right subject automatically, the screen-time page lists it as "Zenko Browser", and focus sessions can close its distracting tabs the same way.

## v2026.11.24-zenko21.1

- **Focus sessions close distractions much sooner.** After her first warning ("Closing YouTube in 10 seconds unless you go back to…"), Zenko now closes the tab 10 seconds later instead of waiting about a minute. Setting: `close_after_warning` (seconds).
- **A new lock-in pounce.** The old animation slid her sitting sprite across the window. Now her full fox body hunts it properly: she crouches in the corner with a little butt wiggle, leaps in a real arc (stretching out, then diving with a foxfire trail), lands in a puff of dust and gobbles the window with her head down. Bites spread out from her mouth with crumbs flying. Then a happy full-tummy shake with sparkles, and she hops away while the dark melts. The frames are drawn ahead of time in the background, so the pounce never stutters. If she has to pounce before they're ready, she uses quick frames instead of making you wait.

## v2026.11.24-zenko21

Zenko 21 rebuilds the Notes tab and makes her look sharper. Your saved data and settings carry over.

- **Notes tab, rebuilt.**
  - **Scratchpad**: type anything, in a rush, with no headings. When you leave the Notes page or close the window, Zenko follows the topic line by line and files each part into the right subject notebook (French bits into French, Bio bits into Bio, and so on). A line like "Chem" or "Bio notes" starts a new subject straight away. "File it now" and "Undo last filing" buttons, and a live "Will file: French (3 lines), Bio (2 lines)" preview. Anything she can't place goes to "Unsorted". The draft is saved as you type, so nothing is lost if Zenko closes.
  - **Notebooks**: one per IB subject (Biology HL, Chemistry HL, Math AA SL, French ab initio SL, Psychology SL, English Lang & Lit HL), with folders you can open and close, pages you can read and edit, New page, New folder, Open and Delete (Delete moves things to a .bin folder, so you can get them back).
  - **Import a folder**: pick any folder, for example your reMarkable export. Its folder structure is copied in. A folder called Bio, Chemistry, French and so on goes straight into that subject's notebook; everything else lands under Imported. Zenko can keep checking that folder (on start and every 15 minutes) and copy in new or changed files the same way. PDFs with typed text can be read inside the app; handwriting opens in your PDF viewer.
  - The reMarkable cloud reader moved to its own window (the reMarkable… button).
- **Sharper pixel art.** Every sprite (her on the desktop, the clock fox, the pixel icons and more) is now enlarged with the Scale2x/Scale3x pixel-art filters instead of plain blocky squares. The designs are the same, with many more pixels and smoother edges. Settings > Pixel art quality can switch it off.
- **Text no longer squishes.** The window has a minimum size (1120 x 700, or your screen if smaller), and labels, card titles, checkboxes and button rows that were wrapped while the window was narrow now spread back out when there is room again.
- **Half-hour free time.** The Upcoming clock ring is now 24 half-hour pieces, so each hour has two halves you can tap or drag on their own. There's also a "Free from [16:30] to [18:00]  Add as free time / Remove" picker under the clock. The planner fits a full session into each free hour and a 25-minute session into a lone free half hour. Your old free hours are converted automatically.
- **New fonts.** The app now uses **Zen Maru Gothic**, a soft, rounded Japanese typeface that stays very easy to read, and page and card titles use **Zen Old Mincho**, a calm brush-style serif that fits the shrine look. Both are free (SIL Open Font License) and come inside zenko.py. On Windows they are loaded for Zenko only, so nothing is installed and no admin rights or PowerShell are needed. Text is sized up slightly so small hints stay readable. You can switch the titles back in Settings > Pixel art and fonts, or choose another body font under Look > Font.
- **A real page slide.** Switching tabs now slides the pages vertically: going down the sidebar the new page rises from below, going up it comes from above, and for a moment you can see both pages. The slide is timed by the clock, not by frames, and heavy redraws (the garden, the map, text fitting) wait until the page has landed, so it stays smooth. In tests the frames came about every 9 ms. Battery saver switches pages instantly.

## v2026.11.24-zenko20

Zenko 20 is the speed and ease update. Everything she could do before still works, and your saved data and settings are untouched.

- **Much faster.** The window now opens about 0.6 s after start instead of 1.6 s, and switching between pages is near instant (all 15 pages: 4.9 s before, 0.7 s now, measured on the same PC).
  - Every picture Zenko paints (her frames, tails, walk, the sidebar fox, the shelf, the muscle map, the wave banner) is remembered in `%APPDATA%\FoxBuddy\cache`, so it is painted only once, ever, instead of on every start.
  - Her next frames are pre-drawn in the background, so walking and poses never stutter the first time.
  - Pages get ready quietly in the background while you aren't touching anything, so clicking one shows it straight away (Settings > Speed and smoothness can turn this off).
  - When Zenko.exe runs a newer zenko.py from an update, it now compiles it once and reuses that (0.57 s down to 0.06 s per start).
- **Calmer on your PC.** Animations slow down when the window is hidden or you're in another app, and nothing is redrawn unless it changed. New **Motion** choice in Customize > Look and feel: Auto (calmer on battery), Smooth, Balanced or Battery saver.
- **Quick search (Ctrl+K)**, or click the search bar at the top: type a few letters to jump to any page, any settings card (it scrolls there and glows), a study book ("bio", "chem"), a theme or accent, or an action like box breathing, the periodic table, the calculator, a focus session or a break. Anything else you type can go straight to Chat.
- **Shortcuts**: Ctrl+1 to Ctrl+9 open the sidebar pages in order, Ctrl+, opens Settings, Alt+Left goes back to the page you were on.
- **Arrange the sidebar** (Customize > Sidebar pages): tick which pages show and move them up or down. Hidden pages are still one Ctrl+K away. There's also a compact sidebar option.
- **Accent colours** (Customize > Look and feel): Gold, Torii, Sakura, Jade, Sky, Wisteria or Moonlight on top of any fox theme, or keep the theme's own.
- Small polish: the Home button glow, tips and the chat "thinking" dots no longer repaint every frame, and the search bar fits its text.

## v2026.11.24-zenko19.1

- Zenko is fluffy again when she walks and does her poses. She has a round, soft body with a fluffy coat edge, a big white chest ruff under her chin, round haunches, thick fluffy legs instead of thin dark "stockings", round little paws like the ones she shows when sitting, and bigger cloud-like tails.
- The real fox skeleton and movement are unchanged: the 4-beat walk with a little hop, the stretches, the play bow, lying down, and the mousing pounce.
- The outfits still fit over the new fluffy body.

## v2026.11.23-zenko19
- **A brand-new walk**: she now walks on all four paws like a real fox, built from a proper skeleton (shoulder, elbow, wrist and paw in front; hip, knee, hock and paw behind), using the real four-beat fox/dog walk (left hind, left front, right hind, right front). The black "stockings" on her legs, small paws and a long brush of tails are kept, and there's a little hop in her step.
- **Real fox poses**, all on the same skeleton: front stretch (forearms flat, rump up, big yawn), back-leg stretch, play bow with a swishing tail, lying down like a sphinx and dozing off, sniffing the ground, a shake-off, and the mousing pounce (crouch, rear up on the hind legs, leap, dive front paws first, pinned!). She does them by herself now and then when you're not focusing, or ask in chat: "stretch", "play bow", "pounce", "lie down", "sniff". Customize has buttons for each and an on/off switch.
- **Wardrobe** (earned with study hours): seasonal kimono (sakura in spring, ro silk in summer, momiji in autumn, snow in winter), a festival yukata, and a sailor uniform for exam season. "Dress for the season" switches by itself: uniform when an exam is within 3 weeks, yukata in late summer, otherwise the season's kimono. Chat: "wear the yukata", "dress for the season".
- **The sky follows the clock, gently**: the sidebar and Zen garden take on a soft dawn, a deep jade-blue day and a plum-and-ember dusk; night is the same shrine night as before. The moon rests while a hazy sun is up.
- **Seasons and weather**: sakura petals, fireflies, falling momiji or snow in the sidebar; a sakura or maple branch in the corner; snow on the torii and hills in winter; petals, leaves or a dusting of snow in the Zen garden; rain when it's raining where you live (needs your city in Settings).
- **Pixel-art menu icons** in her gold style (torii, scroll, hourglass, ema, book, dumbbell, bonsai, compass...).
- **The little fox at the top acts out the page**: reads a book in Study books, lifts dumbbells in Exercise, meditates in the Zen garden, trots on the World map, lies down in Settings, talks in Chat.
- **Page transitions**: a thin foxfire wisp sweeps across with the slide when you switch pages.
- **Focus glow**: during a focus session a dim foxfire line fills the window's wooden frame as a progress bar (only in the frame, so it never covers anything), and petals run round the frame when you finish.
- **Settings navigation bar**: a quiet row (Look, Focus, Voice, Life, Brain, Apps, Data) under the title jumps to each section and follows you as you scroll.
- **Study alerts use her voice**: "Heads up: ... in 5 min" and reminders are now said in her VOICEVOX voice (in Japanese, the bubble stays English) instead of the Windows voice. If VOICEVOX isn't running she does her little "kon kon~" clip. Settings > Sky, seasons and motion lets you pick the Windows voice again or silence.
- Every new effect has its own switch in Settings > Sky, seasons and motion.

## v2026.11.23-zenko18.1
- **Bible word lookups work with no internet**: the full Strong's Hebrew and Greek lexicon (STEPBible, CC BY 4.0, about 23,000 entries) is now built into Zenko, so clicking any word shows its complete dictionary entry even on school wifi.
- If GitHub is blocked, the original-language text now also tries a second download source (jsDelivr).

## v2026.11.23-zenko18
- **Reminders tab (絵馬)**: a night shrine. Each reminder is a wooden ema plaque on a shrine rack, and your planned study for today hangs above as paper lanterns. Write one at the top ("call mum at 6pm", "take vitamins every day at 8") or tap a time. Click a plaque to mark it done (it gets a red 済 stamp and moves to the fulfilled row), edit it, snooze it or take it down.
- **Zenko tells a reminder from a plan**: "remind me to study at 9" hangs an ema; "plan bio at 9am for 45 min" or "I'll study chem at 8pm" goes on your timetable. In chat you can also say "my reminders", "move call mum to 7pm", "mark stretch as done", "rename 2 to ...", "snooze vitamins for 30 min", "delete reminder 3".
- **Both are said out loud** in English when it's time (the Mute button doesn't silence these; the switch on the Reminders page does).
- Pages no longer cut off a column on smaller windows: a column that doesn't fit moves under the other one, and goes back side by side when the window is wide again.

## v2026.11.23-zenko17.2
- **Mute in Chat only mutes her spoken lines** (the Japanese VOICEVOX sentences and read-out replies). Her little voice sounds when you pet or boop her keep playing.
- **She always walks back to the far right** of the screen after wandering, chasing the mouse or napping on a window.

## v2026.11.23-zenko17.1
- **Bible originals work for every verse**: fixed the "No such file" error. The app mixed up "Isa" (Isaiah) with "1 Sa" (1 Samuel), so it sometimes downloaded the wrong part of the Bible. All 1,189 chapters were checked against the STEPBible data. A new "Save all Hebrew + Greek for offline" button saves the whole Old and New Testament once (do it at home if school wifi blocks GitHub). Old, mixed-up saves are cleared once by themselves.
- **Calculator Equation mode** now works like the real one: F1 SIMUL (2 to 6 unknowns), F2 POLY (degree 2 to 6, including complex roots), F3 SOLVER (type any equation, e.g. x^2=2^x or sin(x)=0.5, and it finds every real solution from -1000 to 1000). SHIFT then . types "=".
- **Her voice and bubble start together**: the bubble waits until her voice is ready (at most 5 seconds), and a long line plays as one clip with no gaps. Voice clips are saved, so lines she has said before play instantly.
- **Mute button in Chat**: stops her talking right away (for long answers). Press it again to unmute. It is remembered.

## v2026.11.23-zenko17
- **Her voice matches what she says**: with VOICEVOX on, every speech bubble is said out loud in Japanese (translated for free online, or by your local Ollama model, and remembered so it works offline next time). The bubble stays in English. Talk mode with the anime voice works the same way.
- **Only voice lines**: no more drums, bells, plucks or chimes when you play with her. The interface click sounds are switched off once (Settings > General turns them back on).
- **Close or keep rules** (Settings): simple sentences like "On YouTube, if the title has bio, cell → Keep it open" or "Reddit → Close it". Your rules come first. Also in chat: "keep youtube if it has bio", "always close reddit", "my rules".
- **Study tool windows** (each opens in its own window): a periodic table with IB data-booklet values, electron configurations and a molar-mass box in the Chemistry book; a French dictionary and translator in the French book; and an fx-CG50-style graphing calculator (Run, Graph with roots/max/min/intersections, Equation, Statistics, Normal/Binomial distributions) in the Math book.
- **Bible book** on the shelf (opens in its own window): NKJV fetched chapter by chapter (it is copyrighted, so it can't be built in) with KJV/WEB/ASV/YLT; click any verse for the original Hebrew, Aramaic or Greek word by word (STEPBible data, CC BY 4.0) with Strong's numbers, grammar in plain English and lexicon entries; "Explain this verse" writes study notes; Bible Hub interlinear and commentary links; your own notes per verse.
- Themed scrollbars, and the tutor and sources answer boxes scroll with the mouse wheel.
- Voice input fixes: newer whisper.cpp builds print nothing with -np, so the words are read from a text file; a muted microphone is reported; a blocked PowerShell speech helper now offers the offline engine instead of failing silently.
- Steadier maximise/fullscreen: memory clean-up only runs on the window thread, and a crash log (fault_log.txt) is kept if it ever happens again.
- Many more haiku, and she doesn't repeat one until about 40 others have been said.

## v2026.11.22-zenko16.1
- **Study videos really get through now**: YouTube videos about your subjects (like "Cellular Respiration", "How do vaccines work?", "SN1 vs SN2 reactions") are no longer eaten in lock-in or flagged in focus sessions. Two bugs: any title with the word "reaction" was treated as a reaction video, and one-word topics like "Enzymes" were judged too strictly. She now uses a much bigger list of IB topic words for all six subjects and understands plurals.
- YouTube's home and search pages get 75 seconds so you can find your video before she pounces.
- Settings > Study helpers: add your own words that mean a video is for study (a teacher's or channel's name).

## v2026.11.22-zenko16
- **Zen garden**: the Garden tab is now a calm, moonlit karesansui (raked gravel, mossy rocks, stone lantern, water basin, temple wall) with no big red blocks. Your tree still grows from focus.
- **Breathing exercises**: box breathing (before an exam), 4-7-8 (before sleep), slow breathing and the calming sigh, with a guided glowing circle, counts, and soft synthesised sounds. Plus a 5-4-3-2-1 grounding card.
- **Talk out loud**: press Talk (chat window or right-click menu) and have a spoken conversation. Speech-to-text runs offline with whisper.cpp (one-time ~60 MB download in Settings > Talk with Zenko). She answers in a clear English voice or her VOICEVOX anime voice.
- **Self-updating from zenko.py**: Zenko.exe now checks this repo's releases and runs a newer zenko.py (SHA-256 checked) without a rebuild; if the new code fails to start it falls back to the built-in version.
- Fix: lock-ins and focus sessions now really grow the garden tree again.
