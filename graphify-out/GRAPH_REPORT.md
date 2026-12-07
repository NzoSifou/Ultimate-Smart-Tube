# Graph Report - ultimate-tube  (2026-12-07)

## Corpus Check
- 79 files · ~228,393 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 17 file(s) not represented in the graph (top: (none) 5, .conf 4, .xml 3)

## Summary
- 2361 nodes · 5702 edges · 102 communities (65 shown, 37 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 265 edges (avg confidence: 0.73)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `32418744`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- Icônes Material
- history.rs
- Démarrage et événements TV
- Pont JNI Android
- ui_yt.rs
- Gl
- Lecteur : horloge et pause
- UI : miniatures et abonnements
- Firefox Tube et outils Python
- api.rs
- chat.rs
- http
- yt.rs
- Appels Java (jv.rs)
- St
- .draw_set_right
- .key_play
- admin.rs
- Src
- auth.rs
- preload.rs
- ultimate-smart-tube/src/cast.rs
- Cast côté serveur (Lounge)
- Liaison de session web
- AMediaCodec_delete
- .key_sheet
- A_FAIRE : fonctions et décisions
- Pipe
- gl.rs
- duration
- dearrow.rs
- net.rs
- Config Serena
- feed.rs
- acct.rs
- home.rs
- prefs.rs
- CI image Firefox
- sponsor.rs
- video
- c_int
- A
- chat_start
- Conn
- Runnable
- android.content.Intent
- .vo
- hashmap
- .push
- .onCreate()
- Rgba
- ffi.rs
- AMediaCodec
- android.view.SurfaceHolder
- SrvEd
- .glyph
- Res
- St
- Fx
- manifest.json
- query_a
- access.rs
- .key_lib
- raw
- Override
- Cfg
- http
- Release v1.0.0.0 (29 nov.)
- android.text.TextWatcher
- Stretch
- Acct
- Ultimate Smart Tube logo (gradient U with play button)
- build.sh
- lyrics.rs
- graphify skill trigger
- entrypoint.sh
- start.sh
- Table icônes Material (nom -> code)
- ut
- ut-agent
- D-pad remote icon (TV navigation hint)
- YouTube Music logo
- fetch_info
- .vr
- start
- c_uint
- Dm
- .draw_lib_page

## God Nodes (most connected - your core abstractions)
1. `St` - 265 edges
2. `Gl` - 127 edges
3. `Ev` - 92 edges
4. `Cfg` - 80 edges
5. `St` - 70 edges
6. `A_FAIRE : ce qui est prévu` - 59 edges
7. `A` - 57 edges
8. `Rgba` - 51 edges
9. `run()` - 44 edges
10. `Acct` - 43 edges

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
- None detected.

## Hyperedges (group relationships)
- **Problèmes bloqués par le jeton PO** — a_faire_erreurs_403, a_faire_historique_youtube, a_faire_jeton_po, a_faire_problemes_connus [EXTRACTED 1.00]
- **API externes communautaires** — a_faire_sponsorblock, a_faire_dearrow, a_faire_ryd, a_faire_paroles [INFERRED 0.85]

## Communities (102 total, 37 thin omitted)

### Community 0 - "Icônes Material"
Cohesion: 0.02
Nodes (95): ACCOUNT_CIRCLE, ADD, ADD_COMMENT, ALBUM, ARROW_BACK, ARROW_UPWARD, ASPECT_RATIO, BACKSPACE (+87 more)

### Community 1 - "history.rs"
Cohesion: 0.07
Nodes (72): alive(), auth(), check(), civil_from_days(), clean(), cm_tokens(), CmTok, CMTOK (+64 more)

### Community 2 - "Démarrage et événements TV"
Cohesion: 0.03
Nodes (83): boot(), bsend(), check_update(), Ev, Admin, Avatar, Cast, CastCode (+75 more)

### Community 3 - "Pont JNI Android"
Cohesion: 0.06
Nodes (44): LB, W, CUR, DYING, GEN, Java_fr_nzosifou_ultimatesmarttube_A_i(), Java_fr_nzosifou_ultimatesmarttube_A_k(), Java_fr_nzosifou_ultimatesmarttube_A_kd() (+36 more)

### Community 4 - "ui_yt.rs"
Cohesion: 0.03
Nodes (78): ACCESS_GEN, B_AUDIO, B_CC, B_CHAN, B_COMM, B_DESC, B_DISLIKE, B_LIKE (+70 more)

### Community 5 - "Gl"
Cohesion: 0.07
Nodes (10): Gl, Item, count(), fetch_sheet(), local_hm(), LPage, png_tex(), skel_c() (+2 more)

### Community 6 - "Lecteur : horloge et pause"
Cohesion: 0.08
Nodes (34): ALAT, APTS0, ARATE, ASTREAM, CLOCK, CLOSING, DL_BYTES, END_MS (+26 more)

### Community 7 - "UI : miniatures et abonnements"
Cohesion: 0.04
Nodes (57): DA, DNS, GAIN, SPEED, age(), BACK_EXITS, BOOT_GEN, CH (+49 more)

### Community 8 - "Firefox Tube et outils Python"
Cohesion: 0.08
Nodes (14): cookies(), ff_major(), http(), kb_server(), KbHandler, notify(), main(), start() (+6 more)

### Community 9 - "api.rs"
Cohesion: 0.15
Nodes (31): api_get(), token(), abuse_reasons(), API, AVATARS, channel(), channel_info(), clean() (+23 more)

### Community 10 - "chat.rs"
Cohesion: 0.42
Nodes (8): clean(), ctx(), CV, find(), get(), photo(), post(), runs()

### Community 11 - "http"
Cohesion: 0.18
Nodes (11): fetch_sbfull(), SetE, Action, Block, Cat, Choice, Info, SbFull (+3 more)

### Community 12 - "yt.rs"
Cohesion: 0.08
Nodes (46): Prompt jetons PO (bgutil), Prompt jetons PO (bgutil), bgutil-ytdlp-pot-provider, Jeton PO (Proof of Origin), Jeton PO (Proof of Origin), state(), token(), local() (+38 more)

### Community 13 - "Appels Java (jv.rs)"
Cohesion: 0.13
Nodes (29): ao(), ap(), apos(), ar(), aw(), channels(), CLS, env() (+21 more)

### Community 14 - "St"
Cohesion: 0.09
Nodes (6): Anim, new_st(), profiles(), run(), sec_browse(), St

### Community 15 - ".draw_set_right"
Cohesion: 0.05
Nodes (6): bar_rgba(), cat_range(), fold(), sb_label(), skip_label(), St

### Community 16 - ".key_play"
Cohesion: 0.11
Nodes (4): act(), fetch_cc(), fetch_cc_list(), fetch_comments()

### Community 17 - "admin.rs"
Cohesion: 0.14
Nodes (28): act(), ago(), CFG, CFG_C, code(), devs_of(), email_of(), hdr_parts() (+20 more)

### Community 18 - "Src"
Cohesion: 0.14
Nodes (15): Src, Bx, Bx<'a>, esds_asc(), hdr(), Mp4, u32be(), u64be() (+7 more)

### Community 19 - "auth.rs"
Cohesion: 0.10
Nodes (25): authorize(), b64(), b64_enc(), blocked(), CHAL, challenge(), check(), fail() (+17 more)

### Community 20 - "preload.rs"
Cohesion: 0.15
Nodes (14): background(), CAPS, DIR, fetch(), have(), MAX_VIDEOS, note_caps(), one() (+6 more)

### Community 21 - "ultimate-smart-tube/src/cast.rs"
Cohesion: 0.10
Nodes (17): cast_name(), CFG, code(), DIAL, dial_conn(), dial_http(), enc(), local_ip() (+9 more)

### Community 22 - "Cast côté serveur (Lounge)"
Cohesion: 0.12
Nodes (41): agent(), APP, BASE, bind_url(), CAPS, cc_msg(), code(), DEVINFO (+33 more)

### Community 23 - "Liaison de session web"
Cohesion: 0.05
Nodes (50): Mémoire ut-agent (modules), Conventions de code, Carte du dépôt (mem:core), Maintenance des mémoires Serena, Mémoire smart-tube (modules), Cache avatars sans limite (gel mémoire), Commandes suggérées (build.sh, cargo check), Ne pas pousser Cargo.lock racine (+42 more)

### Community 24 - "AMediaCodec_delete"
Cohesion: 0.19
Nodes (17): AImageReader, AImageReader_delete(), AImageReader_getWindow(), AImageReader_newWithUsage(), AMediaCodec_delete(), AMediaCodec_setOutputSurface(), AMediaCodec_stop(), ANativeWindow (+9 more)

### Community 27 - "Pipe"
Cohesion: 0.11
Nodes (19): Pipe, split(), Blk, dl(), dl_from(), dl_pre(), dl_seg(), first_seq() (+11 more)

### Community 28 - "gl.rs"
Cohesion: 0.10
Nodes (24): AT, CAT, eglChooseConfig(), eglCreateContext(), eglCreateWindowSurface(), eglDestroySurface(), eglGetDisplay(), eglInitialize() (+16 more)

### Community 29 - "duration"
Cohesion: 0.16
Nodes (9): cfg_all(), get(), set_raw(), push_cmd(), cmd(), init(), base(), CACHE (+1 more)

### Community 30 - "dearrow.rs"
Cohesion: 0.16
Nodes (16): apply(), Brand, brand(), CACHE, fetch(), fetch_limited(), FLIGHT, lookup() (+8 more)

### Community 31 - "net.rs"
Cohesion: 0.10
Nodes (16): AKEY, ALIAS, BASE, CFG, DCACHE, MDNS, ORIGIN, POOL (+8 more)

### Community 32 - "Config Serena"
Cohesion: 0.08
Nodes (25): activation_command, activation_command_timeout, added_modes, agent_interface, default_modes, encoding, excluded_apis, excluded_tools (+17 more)

### Community 33 - "feed.rs"
Cohesion: 0.13
Nodes (21): get_u64(), background(), every(), Feed, FEEDS, get(), is_short(), KEEP (+13 more)

### Community 34 - "acct.rs"
Cohesion: 0.14
Nodes (21): account_of(), client(), Db, DB, DB_PATH, GUEST, login_start(), login_status() (+13 more)

### Community 35 - "home.rs"
Cohesion: 0.12
Nodes (50): any_cont(), browse(), CACHE, channel(), clean(), ctx(), fetch(), fetch_guest() (+42 more)

### Community 36 - "prefs.rs"
Cohesion: 0.42
Nodes (11): unix(), acc_file(), backup(), backups(), clean(), DIR, get(), put() (+3 more)

### Community 37 - "CI image Firefox"
Cohesion: 0.11
Nodes (17): runs-on, steps, jobs, build, name, permissions, contents, packages (+9 more)

### Community 38 - "sponsor.rs"
Cohesion: 0.35
Nodes (9): ACTS, CACHE, cached(), CATS, chapters(), full_many(), Info, info() (+1 more)

### Community 39 - "video"
Cohesion: 0.20
Nodes (16): AMediaCodec_releaseOutputBufferAtTime(), ms(), now_ns(), play_pause(), play_pos_ms(), clock_running(), clock_set(), freeze_clock() (+8 more)

### Community 40 - "c_int"
Cohesion: 0.16
Nodes (13): glCompileShader(), glCreateShader(), glGenBuffers(), glGetShaderInfoLog(), glGetShaderiv(), glGetUniformLocation(), glShaderSource(), glTexSubImage2D() (+5 more)

### Community 42 - "chat_start"
Cohesion: 0.29
Nodes (7): on, push, workflow_dispatch, branches, paths, argb(), chat_start()

### Community 43 - "Conn"
Cohesion: 0.24
Nodes (6): Conn, pool_fresh(), pool_put(), pool_take(), get_range(), keep_conns()

### Community 44 - "Runnable"
Cohesion: 0.12
Nodes (6): Runnable, Runnable, Runnable, Runnable, Runnable, Runnable

### Community 47 - "hashmap"
Cohesion: 0.16
Nodes (9): CACHE, fetch(), get(), CACHE, clean(), get(), text(), UA (+1 more)

### Community 48 - ".push"
Cohesion: 0.08
Nodes (10): access_flow(), grouped(), js(), Pin, prefs_of(), sb_cfg_in(), sbv_in(), set_cats() (+2 more)

### Community 50 - "Rgba"
Cohesion: 0.09
Nodes (18): pm(), Rgba, BG, BLACK, CARD, DIM, FOC, RED (+10 more)

### Community 51 - "ffi.rs"
Cohesion: 0.17
Nodes (32): AAudio_createStreamBuilder(), AAudioStream, AAudioStream_close(), AAudioStream_getBufferCapacityInFrames(), AAudioStream_getFramesRead(), AAudioStream_getFramesWritten(), AAudioStream_getTimestamp(), AAudioStream_getXRunCount() (+24 more)

### Community 52 - "AMediaCodec"
Cohesion: 0.17
Nodes (22): AMediaCodec, AMediaCodec_configure(), AMediaCodec_createDecoderByType(), AMediaCodec_dequeueInputBuffer(), AMediaCodec_getInputBuffer(), AMediaCodec_getName(), AMediaCodec_getOutputFormat(), AMediaCodec_queueInputBuffer() (+14 more)

### Community 55 - ".glyph"
Cohesion: 0.19
Nodes (3): glGenerateMipmap(), glPixelStorei(), Glyph

### Community 56 - "Res"
Cohesion: 0.40
Nodes (6): prefetch_only(), prepare(), Res, resolve(), prefetch(), Prev

### Community 57 - "St"
Cohesion: 0.17
Nodes (9): cfg(), connect_srv(), mdns(), open_srv(), Rw, St, P, T (+1 more)

### Community 60 - "manifest.json"
Cohesion: 0.17
Nodes (11): background, scripts, browser_specific_settings, gecko, content_scripts, description, id, manifest_version (+3 more)

### Community 63 - "access.rs"
Cohesion: 0.06
Nodes (61): admin_conn(), check_pass(), configured(), DB, DBM, decide(), DEFAULT_PASS, fail() (+53 more)

### Community 64 - ".key_lib"
Cohesion: 0.08
Nodes (4): fetch_notif(), fetch_page(), mix_seed(), note_mix_seed()

### Community 66 - "raw"
Cohesion: 0.19
Nodes (14): access_request(), access_status(), app_sig(), body_ok(), hex(), host_hdr(), login_saved(), login_with() (+6 more)

### Community 71 - "Cfg"
Cohesion: 0.06
Nodes (59): Cfg, current_profile(), pin_hash(), pin_ok(), previous_profile(), prof_cfg(), prof_info(), prof_locked() (+51 more)

### Community 72 - "http"
Cohesion: 0.25
Nodes (9): call(), ensure_key(), http(), http_img(), http_post(), param(), refresh_url(), srv_hello() (+1 more)

### Community 81 - "Acct"
Cohesion: 0.30
Nodes (12): accounts(), Acct, avatar(), account_ids(), call(), get(), history_tv(), menu_do() (+4 more)

### Community 83 - "Ultimate Smart Tube logo (gradient U with play button)"
Cohesion: 0.67
Nodes (4): Ultimate Smart Tube logo (gradient U with play button), Ultimate Smart Tube full logo (U mark + white wordmark), Android TV launcher banner (logo + Ultimate Smart Tube text), App launcher icon (U play logo)

### Community 84 - "build.sh"
Cohesion: 0.50
Nodes (3): PATH, build.sh script, UT_VN

### Community 85 - "lyrics.rs"
Cohesion: 0.43
Nodes (6): CACHE, find(), LYRICS, musical(), query(), warm()

### Community 103 - "fetch_info"
Cohesion: 0.29
Nodes (6): Adm, ARow, Act, Choice, Info, fetch_info()

### Community 105 - "start"
Cohesion: 0.29
Nodes (8): ANativeWindow_acquire(), play_preview(), note_rate(), seek_inplace(), seek_live(), spawn(), start(), take_pre()

### Community 106 - "c_uint"
Cohesion: 0.25
Nodes (11): glActiveTexture(), glBindBuffer(), glBindTexture(), glBlendFunc(), glBufferData(), glClear(), glDeleteTextures(), glDrawArrays() (+3 more)

### Community 107 - "Dm"
Cohesion: 0.36
Nodes (9): ademux(), aopen(), apply_gain(), audio_t(), audio_t2(), Dm, M, W (+1 more)

### Community 108 - ".draw_lib_page"
Cohesion: 0.12
Nodes (7): Chan, empty_text(), fetch_channel(), remote_dirty(), row_icon(), sub_dy(), tab_label()

## Knowledge Gaps
- **98 isolated node(s):** `T`, `Ok`, `Missing`, `Act`, `Choice` (+93 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 560 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **37 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Ev` connect `Démarrage et événements TV` to `ui_yt.rs`, `Gl`, `UI : miniatures et abonnements`, `.draw_lib_page`, `St`, `Rgba`, `ultimate-smart-tube/src/cast.rs`, `Res`?**
  _High betweenness centrality (0.101) - this node is a cross-community bridge._
- **Are the 8 inferred relationships involving `Ev` (e.g. with `Res` and `Chan`) actually correct?**
  _`Ev` has 8 INFERRED edges - model-reasoned connections that need verification._
- **What connects `T`, `Ok`, `Missing` to the rest of the system?**
  _98 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Icônes Material` be split into smaller, more focused modules?**
  _Cohesion score 0.020833333333333332 - nodes in this community are weakly interconnected._
- **Why does `Gl` connect `Gl` to `.key_lib`, `ui_yt.rs`, `UI : miniatures et abonnements`, `c_int`, `c_uint`, `.draw_lib_page`, `St`, `.draw_set_right`, `.push`, `Rgba`, `SrvEd`, `.glyph`, `.key_sheet`, `gl.rs`?**
  _High betweenness centrality (0.093) - this node is a cross-community bridge._
- **Are the 59 inferred relationships involving `Cfg` (e.g. with `act()` and `admin_req()`) actually correct?**
  _`Cfg` has 59 INFERRED edges - model-reasoned connections that need verification._
- **Should `history.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.06523855890944498 - nodes in this community are weakly interconnected._