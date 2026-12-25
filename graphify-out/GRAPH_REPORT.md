# Graph Report - ultimate-tube  (2026-12-25)

## Corpus Check
- 90 files · ~253,181 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 17 file(s) not represented in the graph (top: (none) 5, .conf 4, .xml 3)

## Summary
- 2578 nodes · 6270 edges · 114 communities (74 shown, 40 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 280 edges (avg confidence: 0.73)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `1c169895`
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
- St
- handle
- Appels Java (jv.rs)
- St
- .draw_panel
- .pref
- admin.rs
- http
- access.rs
- preload.rs
- acct.rs
- Cast côté serveur (Lounge)
- link.rs
- Pipe
- Ipv4Addr
- A_FAIRE : fonctions et décisions
- .key_settings
- ultimate-smart-tube/src/cast.rs
- feed.rs
- dearrow.rs
- .key_play
- Config Serena
- Cfg
- AMediaCodec
- home.rs
- Rgba
- CI image Firefox
- dearrow.rs
- .sb_cfg
- glBindTexture
- A
- enc
- now_ns
- Runnable
- android.content.Intent
- .vo
- run
- .push
- Src
- Ultimate Agent Tube : le serveur
- ffi.rs
- __init__.py
- android.view.SurfaceHolder
- Conn
- Row
- .draw_browse
- net.rs
- Mémoire ut-agent (modules)
- manifest.json
- yt.rs
- St
- .load
- SetE
- AMediaCodec
- c_int
- .new
- Override
- .glyph
- Player
- cc_translated
- Release v1.0.0.0 (29 nov.)
- android.text.TextWatcher
- Gl
- Mutex
- Stretch
- .get
- Ultimate Smart Tube logo (gradient U with play button)
- build.sh
- c_uint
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
- start
- Fx
- lyrics.rs
- async_setup_entry
- pick
- ultimate_smart_tube/manifest.json
- fetch_info
- AtomicBool
- video_node

## God Nodes (most connected - your core abstractions)
1. `St` - 282 edges
2. `Gl` - 134 edges
3. `Ev` - 96 edges
4. `Cfg` - 84 edges
5. `St` - 75 edges
6. `A` - 60 edges
7. `A_FAIRE : ce qui est prévu` - 59 edges
8. `Rgba` - 55 edges
9. `run()` - 48 edges
10. `Acct` - 44 edges

## Surprising Connections (you probably didn't know these)
- `Prompt jetons PO (bgutil)` --references--> `report()`  [EXTRACTED]
  PROMPT_PO_TOKEN.md → ultimate-agent-tube/src/history.rs
- `Prompt jetons PO (bgutil)` --references--> `report()`  [EXTRACTED]
  PROMPT_PO_TOKEN_CODEX.md → ultimate-agent-tube/src/history.rs
- `Prompt jetons PO (bgutil)` --references--> `web_cfg()`  [EXTRACTED]
  PROMPT_PO_TOKEN.md → ultimate-agent-tube/src/history.rs
- `Prompt jetons PO (bgutil)` --references--> `web_cfg()`  [EXTRACTED]
  PROMPT_PO_TOKEN_CODEX.md → ultimate-agent-tube/src/history.rs
- `Prompt jetons PO (bgutil)` --references--> `get()`  [EXTRACTED]
  PROMPT_PO_TOKEN.md → ultimate-agent-tube/src/admin.rs

## Import Cycles
- 2-file cycle: `ultimate-smart-tube/src/ui.rs -> ultimate-smart-tube/src/ui_yt.rs -> ultimate-smart-tube/src/ui.rs`

## Hyperedges (group relationships)
- **Problèmes bloqués par le jeton PO** — a_faire_erreurs_403, a_faire_historique_youtube, a_faire_jeton_po, a_faire_problemes_connus [EXTRACTED 1.00]
- **API externes communautaires** — a_faire_sponsorblock, a_faire_dearrow, a_faire_ryd, a_faire_paroles [INFERRED 0.85]

## Communities (114 total, 40 thin omitted)

### Community 0 - "Icônes Material"
Cohesion: 0.02
Nodes (95): ACCOUNT_CIRCLE, ADD, ADD_COMMENT, ALBUM, ARROW_BACK, ARROW_UPWARD, ASPECT_RATIO, BACKSPACE (+87 more)

### Community 1 - "history.rs"
Cohesion: 0.07
Nodes (72): alive(), auth(), check(), civil_from_days(), clean(), cm_tokens(), CmTok, CMTOK (+64 more)

### Community 2 - "Démarrage et événements TV"
Cohesion: 0.03
Nodes (79): boot(), bsend(), check_update(), Ev, Admin, Avatar, Cast, CastCode (+71 more)

### Community 3 - "Pont JNI Android"
Cohesion: 0.06
Nodes (47): LB, W, CUR, DYING, GEN, Java_fr_nzosifou_ultimatesmarttube_A_hw(), Java_fr_nzosifou_ultimatesmarttube_A_i(), Java_fr_nzosifou_ultimatesmarttube_A_k() (+39 more)

### Community 4 - "ui_yt.rs"
Cohesion: 0.03
Nodes (76): ACCESS_GEN, B_AUDIO, B_CC, B_CHAN, B_COMM, B_DESC, B_DISLIKE, B_LIKE (+68 more)

### Community 6 - "Lecteur : horloge et pause"
Cohesion: 0.06
Nodes (42): ALAT, APTS0, ARATE, ASTREAM, CLOCK, CLOSING, CREATED, DL_BYTES (+34 more)

### Community 7 - "UI : miniatures et abonnements"
Cohesion: 0.05
Nodes (43): MT_OFF, BACK_EXITS, BOOT_GEN, CH, CW, Thumb, ThumbFail, FRAME (+35 more)

### Community 8 - "controller.py"
Cohesion: 0.05
Nodes (27): fetch(), H, model(), records(), run(), clean(), ctx(), CV (+19 more)

### Community 9 - "api.rs"
Cohesion: 0.14
Nodes (32): api_get(), token(), abuse_reasons(), API, avatar(), AVATARS, channel(), channel_info() (+24 more)

### Community 10 - "gl.rs"
Cohesion: 0.11
Nodes (15): AT, CAT, eglSwapBuffers(), FS, FxBuild, glActiveTexture(), glBindBuffer(), glBlendFunc() (+7 more)

### Community 11 - "St"
Cohesion: 0.06
Nodes (3): fetch_notif(), fetch_sheet(), St

### Community 12 - "handle"
Cohesion: 0.31
Nodes (15): acct_of(), chan(), changelog(), clean(), dev(), handle(), home(), main() (+7 more)

### Community 13 - "Appels Java (jv.rs)"
Cohesion: 0.14
Nodes (30): ao(), ap(), apos(), ar(), aw(), channels(), CLS, env() (+22 more)

### Community 14 - "St"
Cohesion: 0.10
Nodes (7): Refetched, Resolved, hms(), Playing, St, Cmt, Es

### Community 16 - ".pref"
Cohesion: 0.09
Nodes (3): fold(), sbv_in(), sbv_place()

### Community 17 - "admin.rs"
Cohesion: 0.08
Nodes (47): act(), ago(), CFG, cfg_all(), CFG_C, code(), devs_of(), email_of() (+39 more)

### Community 18 - "http"
Cohesion: 0.21
Nodes (10): prefetch_only(), note_origin(), param(), refresh_url(), Res, resolve(), Resp, tv_code() (+2 more)

### Community 19 - "access.rs"
Cohesion: 0.06
Nodes (57): admin_conn(), check_pass(), configured(), DB, DBM, decide(), DEFAULT_PASS, fail() (+49 more)

### Community 20 - "preload.rs"
Cohesion: 0.15
Nodes (14): background(), CAPS, DIR, fetch(), have(), MAX_VIDEOS, note_caps(), one() (+6 more)

### Community 21 - "acct.rs"
Cohesion: 0.14
Nodes (21): account_of(), client(), Db, DB, DB_PATH, GUEST, login_start(), login_status() (+13 more)

### Community 22 - "Cast côté serveur (Lounge)"
Cohesion: 0.06
Nodes (64): agent(), APP, audio_msgs(), BASE, bind_url(), CAPS, cc_msg(), code() (+56 more)

### Community 23 - "link.rs"
Cohesion: 0.10
Nodes (26): ALPHA, auth(), Code, CODES, complete_ff(), FAILS, FF, FF_CANCELLED (+18 more)

### Community 24 - "Pipe"
Cohesion: 0.11
Nodes (19): Pipe, Blk, dl(), dl_from(), dl_pre(), dl_seg(), first_seq(), is_current() (+11 more)

### Community 25 - "Ipv4Addr"
Cohesion: 0.29
Nodes (8): addr4(), DCACHE, dns_a(), dns_q(), MDNS, mdns(), query_a(), query_tls()

### Community 27 - ".key_settings"
Cohesion: 0.15
Nodes (5): cat_range(), ink(), opt_label(), set_cats(), SrvEd

### Community 28 - "ultimate-smart-tube/src/cast.rs"
Cohesion: 0.11
Nodes (17): cast_name(), CFG, code(), DIAL, dial_conn(), dial_http(), enc(), local_ip() (+9 more)

### Community 29 - "feed.rs"
Cohesion: 0.15
Nodes (20): accounts(), background(), every(), Feed, FEEDS, get(), is_short(), KEEP (+12 more)

### Community 30 - "dearrow.rs"
Cohesion: 0.09
Nodes (20): CACHE, fetch(), get(), CACHE, clean(), get(), text(), UA (+12 more)

### Community 31 - ".key_play"
Cohesion: 0.10
Nodes (5): cc_list_req(), fetch_cc(), fetch_cc_list(), fetch_reasons(), refresh_cc_list()

### Community 32 - "Config Serena"
Cohesion: 0.08
Nodes (25): activation_command, activation_command_timeout, added_modes, agent_interface, default_modes, encoding, excluded_apis, excluded_tools (+17 more)

### Community 33 - "Cfg"
Cohesion: 0.07
Nodes (36): Cfg, act(), check_now(), comment_act(), fetch_avatar(), fetch_banner(), fetch_changelog(), fetch_comments() (+28 more)

### Community 34 - "AMediaCodec"
Cohesion: 0.18
Nodes (19): AMediaCodec_configure(), AMediaCodec_createDecoderByType(), AMediaCodec_delete(), AMediaCodec_getOutputFormat(), AMediaFormat, AMediaFormat_delete(), AMediaFormat_new(), AMediaFormat_setBuffer() (+11 more)

### Community 35 - "home.rs"
Cohesion: 0.11
Nodes (64): Acct, account_ids(), any_cont(), api_search(), browse(), CACHE, call(), channel() (+56 more)

### Community 36 - "Rgba"
Cohesion: 0.09
Nodes (19): Rgba, BG, BLACK, CARD, DIM, FOC, RED, TXT (+11 more)

### Community 37 - "CI image Firefox"
Cohesion: 0.09
Nodes (22): runs-on, steps, jobs, build, name, on, push, workflow_dispatch (+14 more)

### Community 38 - "dearrow.rs"
Cohesion: 0.16
Nodes (16): apply(), Brand, brand(), CACHE, fetch(), fetch_limited(), FLIGHT, lookup() (+8 more)

### Community 40 - "glBindTexture"
Cohesion: 0.53
Nodes (4): glBindTexture(), glGenTextures(), glTexImage2D(), glTexParameteri()

### Community 42 - "enc"
Cohesion: 0.12
Nodes (17): enc(), fetch_channel(), fetch_hist_more(), fetch_hsearch(), fetch_hsearch_more(), fetch_img_sized(), fetch_page_more(), fetch_page_row_more() (+9 more)

### Community 43 - "now_ns"
Cohesion: 0.13
Nodes (26): AImageReader_delete(), AMediaCodec_setOutputSurface(), now_ns(), play_pause(), play_pos_ms(), prepare(), clock_running(), clock_set() (+18 more)

### Community 44 - "Runnable"
Cohesion: 0.12
Nodes (6): Runnable, Runnable, Runnable, Runnable, Runnable, Runnable

### Community 45 - "android.content.Intent"
Cohesion: 0.12
Nodes (4): Runnable, android.content.BroadcastReceiver, S, Boot

### Community 47 - "run"
Cohesion: 0.17
Nodes (14): current_profile(), default_profile(), img_budget(), new_st(), previous_profile(), prof_locked(), profiles(), read_unlock() (+6 more)

### Community 48 - ".push"
Cohesion: 0.09
Nodes (10): js(), mix_seed(), note_mix_seed(), parse_prefs(), Pin, prefs_of(), push_prefs(), remote_dirty() (+2 more)

### Community 49 - "Src"
Cohesion: 0.13
Nodes (15): Src, Bx, Bx<'a>, esds_asc(), hdr(), Mp4, u32be(), u64be() (+7 more)

### Community 50 - "Ultimate Agent Tube : le serveur"
Cohesion: 0.20
Nodes (11): bgutil-ytdlp-pot-provider, Ultimate Tube (README racine), Ultimate Agent Tube : le serveur, API /v1 texte (play, home, login, cast, app…), data/server.txt réglages (pot_url, ha_url…), PAGE, Page télécommande (/v1/tele/*), Ultimate Firefox Tube (+3 more)

### Community 51 - "ffi.rs"
Cohesion: 0.15
Nodes (36): AAudio_createStreamBuilder(), AAudioStream, AAudioStream_close(), AAudioStream_getBufferCapacityInFrames(), AAudioStream_getFramesRead(), AAudioStream_getFramesWritten(), AAudioStream_getTimestamp(), AAudioStream_getXRunCount() (+28 more)

### Community 54 - "Conn"
Cohesion: 0.29
Nodes (4): Conn, POOL, pool_put(), pool_take()

### Community 55 - "Row"
Cohesion: 0.14
Nodes (19): age(), Launcher, hist_push(), Item, launcher(), now_unix(), parse_home(), parse_subs() (+11 more)

### Community 56 - ".draw_browse"
Cohesion: 0.19
Nodes (4): Anim, mix(), rail_y(), sec_browse()

### Community 57 - "net.rs"
Cohesion: 0.08
Nodes (27): access_request(), access_status(), app_sig(), body_ok(), call(), DA, DNS, ensure_key() (+19 more)

### Community 59 - "Mémoire ut-agent (modules)"
Cohesion: 0.22
Nodes (10): Mémoire ut-agent (modules), Conventions de code, Carte du dépôt (mem:core), Maintenance des mémoires Serena, Mémoire smart-tube (modules), Cache avatars sans limite (gel mémoire), Commandes suggérées (build.sh, cargo check), Ne pas pousser Cargo.lock racine (+2 more)

### Community 60 - "manifest.json"
Cohesion: 0.17
Nodes (11): background, scripts, browser_specific_settings, gecko, content_scripts, description, id, manifest_version (+3 more)

### Community 61 - "yt.rs"
Cohesion: 0.12
Nodes (29): agent(), cc_list(), cc_text(), far_ok(), forget_all(), is_short(), MT_DIR, mt_file() (+21 more)

### Community 63 - "St"
Cohesion: 0.16
Nodes (9): cfg(), CFG, connect_srv(), open_srv(), Rw, St, P, T (+1 more)

### Community 64 - ".load"
Cohesion: 0.20
Nodes (3): access_flow(), empty_text(), tv_model()

### Community 65 - "SetE"
Cohesion: 0.12
Nodes (17): admin_req(), fetch_admin(), fetch_sbfull(), norm_q(), set_find(), set_title(), SetE, Action (+9 more)

### Community 66 - "AMediaCodec"
Cohesion: 0.21
Nodes (17): AMediaCodec, AMediaCodec_dequeueInputBuffer(), AMediaCodec_dequeueOutputBuffer(), AMediaCodec_getInputBuffer(), AMediaCodec_queueInputBuffer(), BufInfo, ademux(), aopen() (+9 more)

### Community 67 - "c_int"
Cohesion: 0.18
Nodes (12): glCompileShader(), glCreateShader(), glDrawArrays(), glGenBuffers(), glGetShaderInfoLog(), glGetShaderiv(), glGetUniformLocation(), glShaderSource() (+4 more)

### Community 68 - ".new"
Cohesion: 0.24
Nodes (11): eglChooseConfig(), eglCreateContext(), eglCreateWindowSurface(), eglDestroySurface(), eglGetDisplay(), eglInitialize(), eglMakeCurrent(), eglSwapInterval() (+3 more)

### Community 71 - ".glyph"
Cohesion: 0.29
Nodes (4): glGenerateMipmap(), glPixelStorei(), glTexSubImage2D(), Glyph

### Community 72 - "Player"
Cohesion: 0.20
Nodes (15): Prompt jetons PO (bgutil), Prompt jetons PO (bgutil), bgutil-ytdlp-pot-provider, Jeton PO (Proof of Origin), Jeton PO (Proof of Origin), play(), url_arg(), token() (+7 more)

### Community 74 - "cc_translated"
Cohesion: 0.32
Nodes (13): cc_translated(), mt_chunks(), mt_deepl(), mt_google(), mt_key(), mt_local(), mt_post(), mt_refresh() (+5 more)

### Community 77 - "Gl"
Cohesion: 0.07
Nodes (11): Gl, cover_k(), grouped(), local_hm(), png_tex(), row_icon(), scope_label(), skel_c() (+3 more)

### Community 78 - "Mutex"
Cohesion: 0.10
Nodes (19): NEWCH, NUDGE, SCOPED, TV_VER, TVTRACK, FF_VIEW, TV_NAMES, CHECKED (+11 more)

### Community 83 - "Ultimate Smart Tube logo (gradient U with play button)"
Cohesion: 0.67
Nodes (4): Ultimate Smart Tube logo (gradient U with play button), Ultimate Smart Tube full logo (U mark + white wordmark), Android TV launcher banner (logo + Ultimate Smart Tube text), App launcher icon (U play logo)

### Community 84 - "build.sh"
Cohesion: 0.50
Nodes (3): PATH, build.sh script, UT_VN

### Community 85 - "c_uint"
Cohesion: 0.12
Nodes (6): glCreateProgram(), glDeleteTextures(), glEnable(), glEnableVertexAttribArray(), glLinkProgram(), pm()

### Community 103 - "Hub"
Cohesion: 0.23
Nodes (3): async_setup_entry(), async_unload_entry(), Hub

### Community 105 - "start"
Cohesion: 0.33
Nodes (7): audio_t(), note_rate(), seek_inplace(), seek_live(), spawn(), start(), take_pre()

### Community 107 - "lyrics.rs"
Cohesion: 0.43
Nodes (6): CACHE, find(), LYRICS, musical(), query(), warm()

### Community 109 - "pick"
Cohesion: 0.39
Nodes (8): local(), Caps, fam(), fits(), Fmt, pick(), qual(), quals()

### Community 110 - "ultimate_smart_tube/manifest.json"
Cohesion: 0.22
Nodes (8): codeowners, config_flow, documentation, domain, iot_class, name, requirements, version

### Community 111 - "fetch_info"
Cohesion: 0.29
Nodes (6): Adm, ARow, Act, Choice, Info, fetch_info()

### Community 112 - "AtomicBool"
Cohesion: 0.33
Nodes (5): MT_LOCAL, MT_OK, SUSPECT, IP_CHANGED, REVOKED

## Knowledge Gaps
- **101 isolated node(s):** `T`, `Admin`, `Avatar`, `Cast`, `CastCode` (+96 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 617 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **40 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Gl` connect `Gl` to `ui_yt.rs`, `UI : miniatures et abonnements`, `gl.rs`, `St`, `St`, `.draw_panel`, `.pref`, `.key_settings`, `.key_play`, `Rgba`, `.sb_cfg`, `glBindTexture`, `run`, `.push`, `Row`, `.draw_browse`, `.load`, `c_int`, `.new`, `.glyph`, `.get`, `c_uint`?**
  _High betweenness centrality (0.067) - this node is a cross-community bridge._
- **Are the 8 inferred relationships involving `Ev` (e.g. with `Res` and `Chan`) actually correct?**
  _`Ev` has 8 INFERRED edges - model-reasoned connections that need verification._
- **What connects `T`, `Admin`, `Avatar` to the rest of the system?**
  _101 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Icônes Material` be split into smaller, more focused modules?**
  _Cohesion score 0.020833333333333332 - nodes in this community are weakly interconnected._
- **Why does `Ev` connect `Démarrage et événements TV` to `Pont JNI Android`, `Rgba`, `ui_yt.rs`, `UI : miniatures et abonnements`, `St`, `run`, `.get`, `http`, `Row`, `ultimate-smart-tube/src/cast.rs`?**
  _High betweenness centrality (0.063) - this node is a cross-community bridge._
- **Are the 61 inferred relationships involving `Cfg` (e.g. with `act()` and `admin_req()`) actually correct?**
  _`Cfg` has 61 INFERRED edges - model-reasoned connections that need verification._
- **Should `history.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.06523855890944498 - nodes in this community are weakly interconnected._