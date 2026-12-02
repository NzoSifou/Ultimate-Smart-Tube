# Graph Report - ultimate-tube  (2026-12-02)

## Corpus Check
- 75 files · ~206,172 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 13 file(s) not represented in the graph (top: (none) 5, .xml 3, .ttf 2)

## Summary
- 2191 nodes · 5360 edges · 87 communities (57 shown, 30 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 249 edges (avg confidence: 0.71)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `2fa1a7ba`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- Icônes Material
- history.rs
- Démarrage et événements TV
- Pont JNI Android
- ui_yt.rs
- .draw_lib_page
- Lecteur : horloge et pause
- UI : miniatures et abonnements
- Firefox Tube et outils Python
- innertube
- Sortie audio et décodeurs
- home.rs
- Lecture : formats (yt.rs)
- Appels Java (jv.rs)
- Lecteur : superposition
- St
- keeper
- Administration serveur
- Src
- Rgba
- Ultimate Agent Tube : le serveur
- Cast côté TV (DIAL)
- Cast côté serveur (Lounge)
- Liaison de session web
- Mémoire ut-agent (modules)
- .draw_set_right
- A_FAIRE : fonctions et décisions
- Téléchargeurs parallèles
- gl.rs
- page
- Réseau et préférences TV
- Config Serena
- .draw_panel
- acct.rs
- duration
- CI image Firefox
- dearrow.rs
- Préchargement serveur
- play
- A
- Res
- Runnable
- android.content.Intent
- .vo()
- http
- .push
- .onCreate()
- run
- video
- android.view.SurfaceHolder
- SetE
- St
- start()
- prefs.rs
- manifest.json
- .key_lib
- pot.rs
- Conn
- Row
- .draw_rail_in
- Override
- Release v1.0.0.0 (29 nov.)
- android.text.TextWatcher
- SrvEd
- Stretch
- Ultimate Smart Tube logo (gradient U with play button)
- build.sh
- graphify skill trigger
- entrypoint.sh
- start.sh
- Table icônes Material (nom -> code)
- ut
- ut-agent
- D-pad remote icon (TV navigation hint)
- YouTube Music logo

## God Nodes (most connected - your core abstractions)
1. `St` - 257 edges
2. `Gl` - 126 edges
3. `Ev` - 88 edges
4. `Cfg` - 79 edges
5. `St` - 70 edges
6. `A_FAIRE : ce qui est prévu` - 59 edges
7. `A` - 57 edges
8. `Rgba` - 50 edges
9. `run()` - 44 edges
10. `Acct` - 43 edges

## Surprising Connections (you probably didn't know these)
- `Prompt jetons PO (bgutil)` --references--> `Player`  [EXTRACTED]
  PROMPT_PO_TOKEN.md → ultimate-agent-tube/src/yt.rs
- `Prompt jetons PO (bgutil)` --references--> `Player`  [EXTRACTED]
  PROMPT_PO_TOKEN_CODEX.md → ultimate-agent-tube/src/yt.rs
- `Prompt jetons PO (bgutil)` --references--> `forget()`  [EXTRACTED]
  PROMPT_PO_TOKEN.md → ultimate-agent-tube/src/yt.rs
- `Prompt jetons PO (bgutil)` --references--> `forget()`  [EXTRACTED]
  PROMPT_PO_TOKEN_CODEX.md → ultimate-agent-tube/src/yt.rs
- `Page noVNC Connexion Google` --shares_data_with--> `PAGE`  [INFERRED]
  ultimate-firefox/ut.html → ultimate-agent-tube/src/link.rs

## Import Cycles
- None detected.

## Hyperedges (group relationships)
- **Problèmes bloqués par le jeton PO** — a_faire_erreurs_403, a_faire_historique_youtube, a_faire_jeton_po, a_faire_problemes_connus [EXTRACTED 1.00]
- **API externes communautaires** — a_faire_sponsorblock, a_faire_dearrow, a_faire_ryd, a_faire_paroles [INFERRED 0.85]

## Communities (87 total, 30 thin omitted)

### Community 0 - "Icônes Material"
Cohesion: 0.02
Nodes (95): ACCOUNT_CIRCLE, ADD, ADD_COMMENT, ALBUM, ARROW_BACK, ARROW_UPWARD, ASPECT_RATIO, BACKSPACE (+87 more)

### Community 1 - "history.rs"
Cohesion: 0.10
Nodes (30): auth(), check(), clean(), CmTok, CMTOK, cookie_val(), ctl(), EVERY (+22 more)

### Community 2 - "Démarrage et événements TV"
Cohesion: 0.03
Nodes (72): boot(), bsend(), check_update(), Ev, Admin, Avatar, Cast, CastCode (+64 more)

### Community 3 - "Pont JNI Android"
Cohesion: 0.07
Nodes (47): ANativeWindow_acquire(), ANativeWindow_release(), keep_on(), CUR, DYING, GEN, Java_fr_nzosifou_ultimatesmarttube_A_i(), Java_fr_nzosifou_ultimatesmarttube_A_k() (+39 more)

### Community 4 - "ui_yt.rs"
Cohesion: 0.03
Nodes (111): Cfg, act(), admin_req(), argb(), B_AUDIO, B_CC, B_CHAN, B_COMM (+103 more)

### Community 5 - ".draw_lib_page"
Cohesion: 0.06
Nodes (13): FxBuild, Gl, fetch_avatar(), fetch_img_sized(), fetch_sheet(), local_hm(), Pair, pin_key_pos() (+5 more)

### Community 6 - "Lecteur : horloge et pause"
Cohesion: 0.06
Nodes (41): ALAT, APTS0, ARATE, ASTREAM, CLOCK, END_MS, freeze_clock(), GAIN (+33 more)

### Community 7 - "UI : miniatures et abonnements"
Cohesion: 0.05
Nodes (48): age(), BACK_EXITS, BOOT_GEN, CH, CW, Launcher, Thumb, GAP (+40 more)

### Community 8 - "Firefox Tube et outils Python"
Cohesion: 0.08
Nodes (13): cookies(), ff_major(), http(), kb_server(), KbHandler, main(), start(), stop() (+5 more)

### Community 9 - "innertube"
Cohesion: 0.27
Nodes (14): cm_tokens(), comment_act(), comment_post(), comment_report(), comment_report_reasons(), dbg_player(), find_key(), innertube() (+6 more)

### Community 10 - "Sortie audio et décodeurs"
Cohesion: 0.15
Nodes (35): AAudio_createStreamBuilder(), AAudioStream, AAudioStream_close(), AAudioStream_getBufferCapacityInFrames(), AAudioStream_getFramesRead(), AAudioStream_getFramesWritten(), AAudioStream_getTimestamp(), AAudioStream_getXRunCount() (+27 more)

### Community 11 - "home.rs"
Cohesion: 0.06
Nodes (107): Acct, api_get(), abuse_reasons(), API, avatar(), AVATARS, channel(), channel_info() (+99 more)

### Community 12 - "Lecture : formats (yt.rs)"
Cohesion: 0.11
Nodes (31): state(), agent(), atracks(), CACHE, cc_list(), cc_text(), forget(), is_short() (+23 more)

### Community 13 - "Appels Java (jv.rs)"
Cohesion: 0.10
Nodes (37): state(), ao(), ap(), apos(), ar(), aw(), channels(), CLS (+29 more)

### Community 14 - "Lecteur : superposition"
Cohesion: 0.09
Nodes (9): Resolved, hms(), Playing, read_unlock(), St, ChatMsg, Cmt, Es (+1 more)

### Community 15 - "St"
Cohesion: 0.05
Nodes (5): fetch_cc(), fetch_cc_list(), fetch_notif(), mix_seed(), St

### Community 16 - "keeper"
Cohesion: 0.21
Nodes (13): alive(), forget(), is_ff(), jar_get(), jar_path(), keeper(), key(), mark_ff() (+5 more)

### Community 17 - "Administration serveur"
Cohesion: 0.13
Nodes (28): act(), ago(), CFG, CFG_C, code(), email_of(), hdr_parts(), HELP (+20 more)

### Community 18 - "Src"
Cohesion: 0.12
Nodes (21): Src, Bx, Bx<'a>, esds_asc(), hdr(), Mp4, u32be(), u64be() (+13 more)

### Community 19 - "Rgba"
Cohesion: 0.08
Nodes (19): Rgba, BG, BLACK, CARD, DIM, FOC, RED, TXT (+11 more)

### Community 20 - "Ultimate Agent Tube : le serveur"
Cohesion: 0.20
Nodes (11): bgutil-ytdlp-pot-provider, Ultimate Tube (README racine), Ultimate Agent Tube : le serveur, API /v1 texte (play, home, login, cast, app…), data/server.txt réglages (pot_url, ha_url…), PAGE, Page télécommande (/v1/tele/*), Ultimate Firefox Tube (+3 more)

### Community 21 - "Cast côté TV (DIAL)"
Cohesion: 0.10
Nodes (16): cast_name(), CFG, code(), DIAL, dial_conn(), dial_http(), enc(), local_ip() (+8 more)

### Community 22 - "Cast côté serveur (Lounge)"
Cohesion: 0.11
Nodes (42): agent(), APP, BASE, bind_url(), CAPS, cc_msg(), code(), DEVINFO (+34 more)

### Community 23 - "Liaison de session web"
Cohesion: 0.11
Nodes (25): ALPHA, auth(), Code, CODES, complete_ff(), FAILS, FF, FF_CANCELLED (+17 more)

### Community 24 - "Mémoire ut-agent (modules)"
Cohesion: 0.22
Nodes (10): Mémoire ut-agent (modules), Conventions de code, Carte du dépôt (mem:core), Maintenance des mémoires Serena, Mémoire smart-tube (modules), Cache avatars sans limite (gel mémoire), Commandes suggérées (build.sh, cargo check), Ne pas pousser Cargo.lock racine (+2 more)

### Community 25 - ".draw_set_right"
Cohesion: 0.10
Nodes (5): cat_range(), fetch_banner(), fold(), sbv_place(), set_cats()

### Community 27 - "Téléchargeurs parallèles"
Cohesion: 0.08
Nodes (22): LB, Pipe, W, split(), Blk, dl(), DL_BYTES, dl_from() (+14 more)

### Community 28 - "gl.rs"
Cohesion: 0.05
Nodes (52): AT, CAT, eglChooseConfig(), eglCreateContext(), eglCreateWindowSurface(), eglDestroySurface(), eglGetDisplay(), eglInitialize() (+44 more)

### Community 29 - "page"
Cohesion: 0.57
Nodes (7): civil_from_days(), day_label(), days_from_civil(), header_day(), libelles(), page(), paris_offset()

### Community 31 - "Réseau et préférences TV"
Cohesion: 0.11
Nodes (16): addr4(), ALIAS, cfg(), CFG, DA, DCACHE, DNS, MDNS (+8 more)

### Community 32 - "Config Serena"
Cohesion: 0.08
Nodes (25): activation_command, activation_command_timeout, added_modes, agent_interface, default_modes, encoding, excluded_apis, excluded_tools (+17 more)

### Community 33 - ".draw_panel"
Cohesion: 0.20
Nodes (5): count(), day_month(), fetch_img(), spinner(), views()

### Community 35 - "acct.rs"
Cohesion: 0.07
Nodes (43): account_of(), accounts(), client(), Db, DB, DB_PATH, GUEST, login_start() (+35 more)

### Community 36 - "duration"
Cohesion: 0.21
Nodes (10): cfg_all(), devs_of(), get(), get_u64(), set_raw(), push_cmd(), cmd(), init() (+2 more)

### Community 37 - "CI image Firefox"
Cohesion: 0.09
Nodes (22): runs-on, steps, jobs, build, name, on, push, workflow_dispatch (+14 more)

### Community 38 - "dearrow.rs"
Cohesion: 0.05
Nodes (48): CACHE, fetch(), get(), clean(), ctx(), CV, find(), get() (+40 more)

### Community 39 - "Préchargement serveur"
Cohesion: 0.20
Nodes (13): CAPS, DIR, fetch(), have(), local(), MAX_VIDEOS, note_caps(), one() (+5 more)

### Community 40 - "play"
Cohesion: 0.47
Nodes (9): pick(), Caps, fam(), fits(), Fmt, pick(), Player, qual() (+1 more)

### Community 43 - "Res"
Cohesion: 0.40
Nodes (6): prefetch_only(), prepare(), Res, resolve(), prefetch(), Prev

### Community 44 - "Runnable"
Cohesion: 0.11
Nodes (7): Runnable, Runnable, Runnable, android.animation.ValueAnimator.AnimatorUpdateListener, Runnable, Runnable, Runnable

### Community 47 - "http"
Cohesion: 0.28
Nodes (8): connect_srv(), ensure_key(), http(), http_post(), refresh_url(), srv_hello(), srv_real(), tv_hdr()

### Community 48 - ".push"
Cohesion: 0.16
Nodes (3): fetch_skip(), grouped(), Pin

### Community 49 - ".onCreate()"
Cohesion: 0.15
Nodes (3): Runnable, android.content.BroadcastReceiver, android.widget.TextView.OnEditorActionListener

### Community 50 - "run"
Cohesion: 0.13
Nodes (12): Anim, current_profile(), img_budget(), new_st(), previous_profile(), profiles(), run(), save_profiles() (+4 more)

### Community 51 - "video"
Cohesion: 0.14
Nodes (30): AMediaCodec, AMediaCodec_createDecoderByType(), AMediaCodec_delete(), AMediaCodec_dequeueInputBuffer(), AMediaCodec_dequeueOutputBuffer(), AMediaCodec_getInputBuffer(), AMediaCodec_getName(), AMediaCodec_getOutputFormat() (+22 more)

### Community 54 - "SetE"
Cohesion: 0.18
Nodes (11): fetch_sbfull(), SetE, Action, Block, Cat, Choice, Info, SbFull (+3 more)

### Community 55 - "St"
Cohesion: 0.25
Nodes (3): St, P, T

### Community 56 - "start()"
Cohesion: 0.36
Nodes (7): param(), note_rate(), seek_inplace(), seek_live(), spawn(), start(), take_pre()

### Community 59 - "prefs.rs"
Cohesion: 0.42
Nodes (11): unix(), acc_file(), backup(), backups(), clean(), DIR, get(), put() (+3 more)

### Community 60 - "manifest.json"
Cohesion: 0.17
Nodes (11): background, scripts, browser_specific_settings, gecko, content_scripts, description, id, manifest_version (+3 more)

### Community 62 - ".key_lib"
Cohesion: 0.10
Nodes (10): Adm, ARow, Act, Choice, Info, date_str(), empty_text(), fetch_page() (+2 more)

### Community 64 - "pot.rs"
Cohesion: 0.14
Nodes (16): Prompt jetons PO (bgutil), Prompt jetons PO (bgutil), bgutil-ytdlp-pot-provider, Jeton PO (Proof of Origin), Jeton PO (Proof of Origin), common(), cpn(), report() (+8 more)

### Community 66 - "Conn"
Cohesion: 0.21
Nodes (6): Conn, pool_put(), pool_take(), Resp, tv_code(), get_range()

### Community 67 - "Row"
Cohesion: 0.19
Nodes (12): hist_push(), Item, refresh_row(), regroup(), Row, split_push(), split_rows(), wl_reels() (+4 more)

### Community 68 - ".draw_rail_in"
Cohesion: 0.40
Nodes (3): mix(), rail_y(), sec_browse()

### Community 83 - "Ultimate Smart Tube logo (gradient U with play button)"
Cohesion: 0.67
Nodes (4): Ultimate Smart Tube logo (gradient U with play button), Ultimate Smart Tube full logo (U mark + white wordmark), Android TV launcher banner (logo + Ultimate Smart Tube text), App launcher icon (U play logo)

### Community 84 - "build.sh"
Cohesion: 0.50
Nodes (3): PATH, build.sh script, UT_VN

## Knowledge Gaps
- **95 isolated node(s):** `Cat`, `Choice`, `Info`, `Action`, `Sections` (+90 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 529 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **30 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Gl` connect `.draw_lib_page` to `.draw_panel`, `Row`, `.draw_rail_in`, `ui_yt.rs`, `UI : miniatures et abonnements`, `Lecteur : superposition`, `St`, `.push`, `run`, `Rgba`, `.draw_set_right`, `gl.rs`, `.key_lib`?**
  _High betweenness centrality (0.102) - this node is a cross-community bridge._
- **Are the 8 inferred relationships involving `Ev` (e.g. with `Res` and `Chan`) actually correct?**
  _`Ev` has 8 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Cat`, `Choice`, `Info` to the rest of the system?**
  _95 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Icônes Material` be split into smaller, more focused modules?**
  _Cohesion score 0.020833333333333332 - nodes in this community are weakly interconnected._
- **Why does `St` connect `St` to `.draw_panel`, `Row`, `ui_yt.rs`, `.draw_lib_page`, `innertube`, `.push`, `Rgba`, `.draw_set_right`, `.key_lib`?**
  _High betweenness centrality (0.085) - this node is a cross-community bridge._
- **Are the 58 inferred relationships involving `Cfg` (e.g. with `act()` and `admin_req()`) actually correct?**
  _`Cfg` has 58 INFERRED edges - model-reasoned connections that need verification._
- **Should `history.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.10420168067226891 - nodes in this community are weakly interconnected._