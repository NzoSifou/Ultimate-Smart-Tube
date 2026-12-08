# Graph Report - ultimate-tube  (2026-12-08)

## Corpus Check
- 90 files · ~234,175 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 17 file(s) not represented in the graph (top: (none) 5, .conf 4, .xml 3)

## Summary
- 2485 nodes · 5957 edges · 116 communities (78 shown, 38 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 270 edges (avg confidence: 0.73)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `37d4dcef`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- Icônes Material
- history.rs
- Démarrage et événements TV
- Pont JNI Android
- ui_yt.rs
- Tv
- Lecteur : horloge et pause
- UI : miniatures et abonnements
- controller.py
- api.rs
- gl.rs
- auth.rs
- Player
- Appels Java (jv.rs)
- St
- .key_lib
- .pref
- admin.rs
- Src
- access.rs
- preload.rs
- St
- Cast côté serveur (Lounge)
- Liaison de session web
- Row
- St
- A_FAIRE : fonctions et décisions
- .get
- ultimate-smart-tube/src/cast.rs
- run
- dearrow.rs
- .glyph
- Config Serena
- feed.rs
- acct.rs
- home.rs
- Ipv4Addr
- CI image Firefox
- keeper
- video
- c_uint
- A
- Res
- lyrics.rs
- Runnable
- android.content.Intent
- .vo
- hashmap
- .load
- .onCreate()
- Value
- ffi.rs
- __init__.py
- android.view.SurfaceHolder
- Conn
- .push
- report
- net.rs
- main.rs
- manifest.json
- cc_translated
- innertube
- audio
- SetE
- .draw_panel
- yt.rs
- .key_sheet
- Override
- prefs.rs
- start
- ANativeWindow
- Release v1.0.0.0 (29 nov.)
- android.text.TextWatcher
- sponsor.rs
- Mémoire ut-agent (modules)
- duration
- Stretch
- chat.rs
- Ultimate Smart Tube logo (gradient U with play button)
- build.sh
- endscreen.rs
- graphify skill trigger
- entrypoint.sh
- start.sh
- Table icônes Material (nom -> code)
- ut
- ut-agent
- D-pad remote icon (TV navigation hint)
- YouTube Music logo
- Hub
- .vr
- Fx
- Gl
- link
- media_player.py
- Pipe
- ultimate_smart_tube/manifest.json
- page
- Ultimate Agent Tube : le serveur
- http
- OnceLock

## God Nodes (most connected - your core abstractions)
1. `St` - 266 edges
2. `Gl` - 127 edges
3. `Ev` - 94 edges
4. `Cfg` - 82 edges
5. `St` - 70 edges
6. `A_FAIRE : ce qui est prévu` - 59 edges
7. `A` - 57 edges
8. `Rgba` - 51 edges
9. `run()` - 44 edges
10. `Acct` - 43 edges

## Surprising Connections (you probably didn't know these)
- `Prompt jetons PO (bgutil)` --references--> `get()`  [EXTRACTED]
  PROMPT_PO_TOKEN.md → ultimate-agent-tube/src/admin.rs
- `Prompt jetons PO (bgutil)` --references--> `get()`  [EXTRACTED]
  PROMPT_PO_TOKEN_CODEX.md → ultimate-agent-tube/src/admin.rs
- `Prompt jetons PO (bgutil)` --references--> `Player`  [EXTRACTED]
  PROMPT_PO_TOKEN.md → ultimate-agent-tube/src/yt.rs
- `Prompt jetons PO (bgutil)` --references--> `Player`  [EXTRACTED]
  PROMPT_PO_TOKEN_CODEX.md → ultimate-agent-tube/src/yt.rs
- `Page noVNC Connexion Google` --shares_data_with--> `PAGE`  [INFERRED]
  ultimate-firefox/ut.html → ultimate-agent-tube/src/link.rs

## Import Cycles
- None detected.

## Hyperedges (group relationships)
- **Problèmes bloqués par le jeton PO** — a_faire_erreurs_403, a_faire_historique_youtube, a_faire_jeton_po, a_faire_problemes_connus [EXTRACTED 1.00]
- **API externes communautaires** — a_faire_sponsorblock, a_faire_dearrow, a_faire_ryd, a_faire_paroles [INFERRED 0.85]

## Communities (116 total, 38 thin omitted)

### Community 0 - "Icônes Material"
Cohesion: 0.02
Nodes (95): ACCOUNT_CIRCLE, ADD, ADD_COMMENT, ALBUM, ARROW_BACK, ARROW_UPWARD, ASPECT_RATIO, BACKSPACE (+87 more)

### Community 1 - "history.rs"
Cohesion: 0.13
Nodes (20): auth(), CmTok, CMTOK, cookie_val(), EVERY, HIST_FILTERS, Jar, JARS (+12 more)

### Community 2 - "Démarrage et événements TV"
Cohesion: 0.03
Nodes (82): boot(), bsend(), check_update(), Ev, Admin, Avatar, Cast, CastCode (+74 more)

### Community 3 - "Pont JNI Android"
Cohesion: 0.06
Nodes (42): LB, W, CUR, DYING, GEN, Java_fr_nzosifou_ultimatesmarttube_A_i(), Java_fr_nzosifou_ultimatesmarttube_A_k(), Java_fr_nzosifou_ultimatesmarttube_A_kd() (+34 more)

### Community 4 - "ui_yt.rs"
Cohesion: 0.03
Nodes (117): Cfg, ACCESS_GEN, act(), admin_req(), B_AUDIO, B_CC, B_CHAN, B_COMM (+109 more)

### Community 6 - "Lecteur : horloge et pause"
Cohesion: 0.06
Nodes (39): THUMB_W, ALAT, APTS0, ARATE, ASTREAM, CLOCK, CLOSING, DL_BYTES (+31 more)

### Community 7 - "UI : miniatures et abonnements"
Cohesion: 0.04
Nodes (46): MT_OFF, WARM_TX, DA, DNS, BACK_EXITS, BOOT_GEN, CH, CW (+38 more)

### Community 8 - "controller.py"
Cohesion: 0.06
Nodes (19): fetch(), H, model(), records(), run(), cookies(), ff_major(), http() (+11 more)

### Community 9 - "api.rs"
Cohesion: 0.15
Nodes (31): api_get(), token(), abuse_reasons(), API, AVATARS, channel(), channel_info(), clean() (+23 more)

### Community 10 - "gl.rs"
Cohesion: 0.08
Nodes (31): AT, CAT, eglChooseConfig(), eglCreateContext(), eglCreateWindowSurface(), eglDestroySurface(), eglGetDisplay(), eglInitialize() (+23 more)

### Community 11 - "auth.rs"
Cohesion: 0.13
Nodes (25): request(), authorize(), b64(), b64_enc(), CHAL, challenge(), check(), fail() (+17 more)

### Community 12 - "Player"
Cohesion: 0.39
Nodes (8): local(), Caps, fam(), fits(), Fmt, pick(), qual(), quals()

### Community 13 - "Appels Java (jv.rs)"
Cohesion: 0.14
Nodes (29): ao(), ap(), apos(), ar(), aw(), channels(), CLS, env() (+21 more)

### Community 14 - "St"
Cohesion: 0.09
Nodes (6): Resolved, hms(), read_unlock(), St, Cmt, Es

### Community 15 - ".key_lib"
Cohesion: 0.13
Nodes (4): fetch_notif(), fetch_page(), note_mix_seed(), parse_row_toks()

### Community 16 - ".pref"
Cohesion: 0.06
Nodes (5): bar_rgba(), fetch_cc(), mix_seed(), sb_label(), skip_label()

### Community 17 - "admin.rs"
Cohesion: 0.15
Nodes (28): act(), ago(), CFG, CFG_C, code(), devs_of(), email_of(), hdr_parts() (+20 more)

### Community 18 - "Src"
Cohesion: 0.14
Nodes (15): Src, Bx, Bx<'a>, esds_asc(), hdr(), Mp4, u32be(), u64be() (+7 more)

### Community 19 - "access.rs"
Cohesion: 0.11
Nodes (31): admin_conn(), check_pass(), configured(), DB, DBM, decide(), DEFAULT_PASS, fail() (+23 more)

### Community 20 - "preload.rs"
Cohesion: 0.16
Nodes (14): background(), CAPS, DIR, fetch(), have(), MAX_VIDEOS, note_caps(), one() (+6 more)

### Community 21 - "St"
Cohesion: 0.06
Nodes (7): Gl, fetch_sheet(), png_tex(), skel_c(), St, tab_label(), wrap()

### Community 22 - "Cast côté serveur (Lounge)"
Cohesion: 0.07
Nodes (64): agent(), APP, BASE, bind_url(), CAPS, cc_msg(), code(), DEVINFO (+56 more)

### Community 23 - "Liaison de session web"
Cohesion: 0.10
Nodes (27): ALPHA, auth(), Code, CODES, complete_ff(), FAILS, FF, FF_CANCELLED (+19 more)

### Community 24 - "Row"
Cohesion: 0.17
Nodes (16): age(), hist_push(), Item, now_unix(), parse_subs(), refresh_row(), regroup(), Row (+8 more)

### Community 25 - "St"
Cohesion: 0.13
Nodes (11): ff_relay(), cfg(), CFG, connect_srv(), mdns(), open_srv(), Rw, St (+3 more)

### Community 27 - ".get"
Cohesion: 0.19
Nodes (14): access_request(), access_status(), app_sig(), body_ok(), hex(), host_hdr(), login_saved(), login_with() (+6 more)

### Community 28 - "ultimate-smart-tube/src/cast.rs"
Cohesion: 0.10
Nodes (17): cast_name(), CFG, code(), DIAL, dial_conn(), dial_http(), enc(), local_ip() (+9 more)

### Community 29 - "run"
Cohesion: 0.13
Nodes (14): Anim, current_profile(), img_budget(), new_st(), previous_profile(), profiles(), rail_y(), run() (+6 more)

### Community 30 - "dearrow.rs"
Cohesion: 0.16
Nodes (16): apply(), Brand, brand(), CACHE, fetch(), fetch_limited(), FLIGHT, lookup() (+8 more)

### Community 31 - ".glyph"
Cohesion: 0.31
Nodes (4): glBindTexture(), glGenerateMipmap(), glTexSubImage2D(), Glyph

### Community 32 - "Config Serena"
Cohesion: 0.08
Nodes (25): activation_command, activation_command_timeout, added_modes, agent_interface, default_modes, encoding, excluded_apis, excluded_tools (+17 more)

### Community 33 - "feed.rs"
Cohesion: 0.13
Nodes (21): accounts(), background(), every(), Feed, FEEDS, get(), is_short(), KEEP (+13 more)

### Community 34 - "acct.rs"
Cohesion: 0.14
Nodes (21): account_of(), client(), Db, DB, DB_PATH, GUEST, login_start(), login_status() (+13 more)

### Community 35 - "home.rs"
Cohesion: 0.11
Nodes (42): Acct, avatar(), account_ids(), CACHE, call(), channel(), clean(), ctx() (+34 more)

### Community 36 - "Ipv4Addr"
Cohesion: 0.43
Nodes (6): addr4(), dns_a(), dns_q(), MDNS, query_a(), query_tls()

### Community 37 - "CI image Firefox"
Cohesion: 0.09
Nodes (22): runs-on, steps, jobs, build, name, on, push, workflow_dispatch (+14 more)

### Community 38 - "keeper"
Cohesion: 0.21
Nodes (13): alive(), forget(), forget_account(), is_ff(), jar_get(), jar_path(), keeper(), key() (+5 more)

### Community 39 - "video"
Cohesion: 0.23
Nodes (15): now_ns(), play_pause(), play_pos_ms(), clock_running(), clock_set(), close_vcodec(), freeze_clock(), media_now() (+7 more)

### Community 40 - "c_uint"
Cohesion: 0.19
Nodes (16): glBufferData(), glCompileShader(), glCreateShader(), glDeleteTextures(), glDrawArrays(), glGenBuffers(), glGenTextures(), glGetShaderInfoLog() (+8 more)

### Community 42 - "Res"
Cohesion: 0.40
Nodes (6): prefetch_only(), prepare(), Res, resolve(), prefetch(), Prev

### Community 43 - "lyrics.rs"
Cohesion: 0.43
Nodes (6): CACHE, find(), LYRICS, musical(), query(), warm()

### Community 44 - "Runnable"
Cohesion: 0.12
Nodes (6): Runnable, Runnable, Runnable, Runnable, Runnable, Runnable

### Community 47 - "hashmap"
Cohesion: 0.16
Nodes (5): CACHE, fetch(), get(), CACHE, CACHE

### Community 48 - ".load"
Cohesion: 0.09
Nodes (11): access_flow(), Adm, ARow, Act, Choice, Info, date_str(), empty_text() (+3 more)

### Community 50 - "Value"
Cohesion: 0.29
Nodes (19): any_cont(), browse(), find(), list_more(), lockup(), menu(), next_cont(), note_menu() (+11 more)

### Community 51 - "ffi.rs"
Cohesion: 0.12
Nodes (42): AAudio_createStreamBuilder(), AAudioStream, AAudioStream_close(), AAudioStream_getBufferCapacityInFrames(), AAudioStream_getFramesRead(), AAudioStream_getFramesWritten(), AAudioStream_getTimestamp(), AAudioStream_getXRunCount() (+34 more)

### Community 54 - "Conn"
Cohesion: 0.22
Nodes (7): Conn, POOL, pool_fresh(), pool_put(), pool_take(), get_range(), keep_conns()

### Community 55 - ".push"
Cohesion: 0.05
Nodes (19): cat_range(), fetch_skip(), fold(), js(), load_prefs(), parse_prefs(), parse_subs_page(), Pin (+11 more)

### Community 56 - "report"
Cohesion: 0.20
Nodes (14): Prompt jetons PO (bgutil), Prompt jetons PO (bgutil), bgutil-ytdlp-pot-provider, Jeton PO (Proof of Origin), Jeton PO (Proof of Origin), common(), cpn(), report() (+6 more)

### Community 57 - "net.rs"
Cohesion: 0.11
Nodes (12): AKEY, ALIAS, DCACHE, ORIGIN, POOL_AGE, REVOKED, set_base(), set_tv() (+4 more)

### Community 59 - "main.rs"
Cohesion: 0.24
Nodes (17): init(), blocked(), open_path(), acct_of(), chan(), changelog(), clean(), dev() (+9 more)

### Community 60 - "manifest.json"
Cohesion: 0.17
Nodes (11): background, scripts, browser_specific_settings, gecko, content_scripts, description, id, manifest_version (+3 more)

### Community 61 - "cc_translated"
Cohesion: 0.32
Nodes (13): cc_translated(), mt_chunks(), mt_deepl(), mt_google(), mt_key(), mt_local(), mt_post(), mt_refresh() (+5 more)

### Community 63 - "innertube"
Cohesion: 0.31
Nodes (14): cm_tokens(), comment_act(), comment_post(), comment_report(), comment_report_reasons(), dbg_player(), find_key(), innertube() (+6 more)

### Community 64 - "audio"
Cohesion: 0.20
Nodes (23): AMediaCodec, AMediaCodec_delete(), AMediaCodec_dequeueInputBuffer(), AMediaCodec_dequeueOutputBuffer(), AMediaCodec_getInputBuffer(), AMediaCodec_getOutputBuffer(), AMediaCodec_getOutputFormat(), AMediaCodec_queueInputBuffer() (+15 more)

### Community 65 - "SetE"
Cohesion: 0.18
Nodes (11): fetch_sbfull(), SetE, Action, Block, Cat, Choice, Info, SbFull (+3 more)

### Community 66 - ".draw_panel"
Cohesion: 0.10
Nodes (6): count(), day_month(), fetch_img(), grouped(), spinner(), views()

### Community 67 - "yt.rs"
Cohesion: 0.11
Nodes (33): agent(), atracks(), cc_list(), cc_text(), is_short(), lang_fr(), MT_DIR, mt_file() (+25 more)

### Community 68 - ".key_sheet"
Cohesion: 0.18
Nodes (4): cc_list_req(), fetch_cc_list(), fetch_reasons(), refresh_cc_list()

### Community 71 - "prefs.rs"
Cohesion: 0.42
Nodes (11): unix(), acc_file(), backup(), backups(), clean(), DIR, get(), put() (+3 more)

### Community 72 - "start"
Cohesion: 0.20
Nodes (14): ANativeWindow_acquire(), play_preview(), param(), refresh_url(), audio_t(), dl(), dl_from(), dl_pre() (+6 more)

### Community 74 - "ANativeWindow"
Cohesion: 0.22
Nodes (14): AImageReader, AImageReader_delete(), AImageReader_getWindow(), AImageReader_newWithUsage(), AMediaCodec_setOutputSurface(), ANativeWindow, ANativeWindow_fromSurface(), ANativeWindow_release() (+6 more)

### Community 77 - "sponsor.rs"
Cohesion: 0.35
Nodes (9): ACTS, CACHE, cached(), CATS, chapters(), full_many(), Info, info() (+1 more)

### Community 78 - "Mémoire ut-agent (modules)"
Cohesion: 0.22
Nodes (10): Mémoire ut-agent (modules), Conventions de code, Carte du dépôt (mem:core), Maintenance des mémoires Serena, Mémoire smart-tube (modules), Cache avatars sans limite (gel mémoire), Commandes suggérées (build.sh, cargo check), Ne pas pousser Cargo.lock racine (+2 more)

### Community 79 - "duration"
Cohesion: 0.24
Nodes (9): cfg_all(), get(), get_u64(), set_raw(), app_ok(), cmd(), init(), key_ok() (+1 more)

### Community 81 - "chat.rs"
Cohesion: 0.42
Nodes (8): clean(), ctx(), CV, find(), get(), photo(), post(), runs()

### Community 83 - "Ultimate Smart Tube logo (gradient U with play button)"
Cohesion: 0.67
Nodes (4): Ultimate Smart Tube logo (gradient U with play button), Ultimate Smart Tube full logo (U mark + white wordmark), Android TV launcher banner (logo + Ultimate Smart Tube text), App launcher icon (U play logo)

### Community 84 - "build.sh"
Cohesion: 0.50
Nodes (3): PATH, build.sh script, UT_VN

### Community 85 - "endscreen.rs"
Cohesion: 0.29
Nodes (6): CACHE, clean(), get(), text(), UA, ms()

### Community 103 - "Hub"
Cohesion: 0.26
Nodes (3): async_setup_entry(), async_unload_entry(), Hub

### Community 106 - "Gl"
Cohesion: 0.07
Nodes (20): pm(), Rgba, BG, BLACK, CARD, DIM, FOC, mix() (+12 more)

### Community 107 - "link"
Cohesion: 0.23
Nodes (11): check(), clean(), ctl(), find_text(), hist_buttons(), Ids, ids_of(), link() (+3 more)

### Community 109 - "Pipe"
Cohesion: 0.12
Nodes (16): Pipe, split(), Blk, dl_seg(), first_seq(), next_pipe(), note_head(), range() (+8 more)

### Community 110 - "ultimate_smart_tube/manifest.json"
Cohesion: 0.22
Nodes (8): codeowners, config_flow, documentation, domain, iot_class, name, requirements, version

### Community 111 - "page"
Cohesion: 0.57
Nodes (7): civil_from_days(), day_label(), days_from_civil(), header_day(), libelles(), page(), paris_offset()

### Community 112 - "Ultimate Agent Tube : le serveur"
Cohesion: 0.20
Nodes (11): bgutil-ytdlp-pot-provider, Ultimate Tube (README racine), Ultimate Agent Tube : le serveur, API /v1 texte (play, home, login, cast, app…), data/server.txt réglages (pot_url, ha_url…), PAGE, Page télécommande (/v1/tele/*), Ultimate Firefox Tube (+3 more)

### Community 113 - "http"
Cohesion: 0.33
Nodes (7): call(), ensure_key(), http(), http_img(), http_post(), srv_hello(), srv_real()

### Community 114 - "OnceLock"
Cohesion: 0.33
Nodes (5): CACHE, THUMBS, WARM_SEEN, BASE, TVID

## Knowledge Gaps
- **100 isolated node(s):** `Act`, `Choice`, `Bx<'a>`, `Admin`, `Avatar` (+95 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 606 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **38 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `St` connect `St` to `.draw_panel`, `ui_yt.rs`, `.key_sheet`, `.key_lib`, `.pref`, `.load`, `.push`?**
  _High betweenness centrality (0.084) - this node is a cross-community bridge._
- **Are the 8 inferred relationships involving `Ev` (e.g. with `Res` and `Chan`) actually correct?**
  _`Ev` has 8 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Act`, `Choice`, `Bx<'a>` to the rest of the system?**
  _100 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Icônes Material` be split into smaller, more focused modules?**
  _Cohesion score 0.020833333333333332 - nodes in this community are weakly interconnected._
- **Why does `Gl` connect `St` to `.draw_panel`, `ui_yt.rs`, `.key_sheet`, `UI : miniatures et abonnements`, `c_uint`, `gl.rs`, `Gl`, `St`, `.pref`, `.load`, `.push`, `run`, `.glyph`?**
  _High betweenness centrality (0.080) - this node is a cross-community bridge._
- **Are the 61 inferred relationships involving `Cfg` (e.g. with `act()` and `admin_req()`) actually correct?**
  _`Cfg` has 61 INFERRED edges - model-reasoned connections that need verification._
- **Should `history.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.13043478260869565 - nodes in this community are weakly interconnected._