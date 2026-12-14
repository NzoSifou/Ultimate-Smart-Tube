# Graph Report - ultimate-tube  (2026-12-14)

## Corpus Check
- 90 files · ~251,782 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 17 file(s) not represented in the graph (top: (none) 5, .conf 4, .xml 3)

## Summary
- 2585 nodes · 6287 edges · 112 communities (71 shown, 41 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 282 edges (avg confidence: 0.72)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `73cd8c07`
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
- .draw_lib_page
- handle
- Appels Java (jv.rs)
- St
- .key_play
- .pref
- admin.rs
- pause_now
- access.rs
- preload.rs
- acct.rs
- Cast côté serveur (Lounge)
- link.rs
- Pipe
- Ipv4Addr
- A_FAIRE : fonctions et décisions
- .get
- ultimate-smart-tube/src/cast.rs
- feed.rs
- dearrow.rs
- .key_play
- Config Serena
- Cfg
- .draw_set_right
- home.rs
- Rgba
- CI image Firefox
- codec
- St
- c_uint
- A
- enc
- Res
- Runnable
- android.content.Intent
- .vo
- run
- .push
- Src
- .slist
- ffi.rs
- __init__.py
- android.view.SurfaceHolder
- Conn
- Row
- .get
- net.rs
- Player
- manifest.json
- yt.rs
- St
- fetch_info
- SetE
- Ultimate Agent Tube : le serveur
- c_int
- .sb_cfg
- Override
- Mémoire ut-agent (modules)
- Acct
- cc_translated
- Release v1.0.0.0 (29 nov.)
- android.text.TextWatcher
- Gl
- .glyph
- Stretch
- check_now
- Ultimate Smart Tube logo (gradient U with play button)
- build.sh
- CODES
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
- Mutex
- Fx
- async_setup_entry
- Player
- ultimate_smart_tube/manifest.json
- AtomicU32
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
9. `run()` - 50 edges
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

## Communities (112 total, 41 thin omitted)

### Community 0 - "Icônes Material"
Cohesion: 0.02
Nodes (95): ACCOUNT_CIRCLE, ADD, ADD_COMMENT, ALBUM, ARROW_BACK, ARROW_UPWARD, ASPECT_RATIO, BACKSPACE (+87 more)

### Community 1 - "history.rs"
Cohesion: 0.07
Nodes (72): alive(), auth(), check(), civil_from_days(), clean(), cm_tokens(), CmTok, CMTOK (+64 more)

### Community 2 - "Démarrage et événements TV"
Cohesion: 0.03
Nodes (85): ms(), boot(), bsend(), check_update(), Ev, Admin, Avatar, Cast (+77 more)

### Community 3 - "Pont JNI Android"
Cohesion: 0.07
Nodes (47): CUR, DYING, GEN, Java_fr_nzosifou_ultimatesmarttube_A_hw(), Java_fr_nzosifou_ultimatesmarttube_A_i(), Java_fr_nzosifou_ultimatesmarttube_A_k(), Java_fr_nzosifou_ultimatesmarttube_A_kd(), Java_fr_nzosifou_ultimatesmarttube_A_ks() (+39 more)

### Community 4 - "ui_yt.rs"
Cohesion: 0.03
Nodes (68): B_AUDIO, B_CC, B_CHAN, B_COMM, B_DESC, B_DISLIKE, B_LIKE, B_NEXT (+60 more)

### Community 6 - "Lecteur : horloge et pause"
Cohesion: 0.05
Nodes (48): ALAT, APTS0, ARATE, ASTREAM, audio_t(), CLOCK, CLOSING, CREATED (+40 more)

### Community 7 - "UI : miniatures et abonnements"
Cohesion: 0.05
Nodes (44): BACK_EXITS, BOOT_GEN, CH, CW, Thumb, ThumbFail, FRAME, GAP (+36 more)

### Community 8 - "controller.py"
Cohesion: 0.05
Nodes (27): fetch(), H, model(), records(), run(), clean(), ctx(), CV (+19 more)

### Community 9 - "api.rs"
Cohesion: 0.15
Nodes (31): api_get(), token(), abuse_reasons(), API, avatar(), AVATARS, channel(), channel_info() (+23 more)

### Community 10 - "gl.rs"
Cohesion: 0.08
Nodes (24): AT, CAT, eglChooseConfig(), eglCreateContext(), eglCreateWindowSurface(), eglDestroySurface(), eglGetDisplay(), eglInitialize() (+16 more)

### Community 11 - ".draw_lib_page"
Cohesion: 0.09
Nodes (9): empty_text(), fetch_page(), local_hm(), note_mix_seed(), remote_dirty(), row_icon(), sbv_place(), sub_dy() (+1 more)

### Community 12 - "handle"
Cohesion: 0.24
Nodes (18): acct_of(), chan(), changelog(), clean(), dev(), handle(), home(), main() (+10 more)

### Community 13 - "Appels Java (jv.rs)"
Cohesion: 0.14
Nodes (30): ao(), ap(), apos(), ar(), aw(), channels(), CLS, env() (+22 more)

### Community 14 - "St"
Cohesion: 0.10
Nodes (6): Refetched, Resolved, hms(), St, Cmt, Es

### Community 15 - ".key_play"
Cohesion: 0.09
Nodes (3): count(), fetch_notif(), spinner()

### Community 16 - ".pref"
Cohesion: 0.12
Nodes (3): fold(), mix_seed(), sbv_in()

### Community 17 - "admin.rs"
Cohesion: 0.09
Nodes (46): act(), ago(), CFG, cfg_all(), CFG_C, code(), devs_of(), email_of() (+38 more)

### Community 18 - "pause_now"
Cohesion: 0.22
Nodes (15): now_ns(), play_pause(), play_pos_ms(), clock_running(), clock_set(), freeze_clock(), media_now(), next_pipe() (+7 more)

### Community 19 - "access.rs"
Cohesion: 0.06
Nodes (58): admin_conn(), check_pass(), configured(), DB, DBM, decide(), DEFAULT_PASS, fail() (+50 more)

### Community 20 - "preload.rs"
Cohesion: 0.17
Nodes (14): background(), CAPS, DIR, fetch(), have(), MAX_VIDEOS, note_caps(), one() (+6 more)

### Community 21 - "acct.rs"
Cohesion: 0.13
Nodes (21): account_of(), client(), Db, DB, DB_PATH, GUEST, login_start(), login_status() (+13 more)

### Community 22 - "Cast côté serveur (Lounge)"
Cohesion: 0.06
Nodes (64): agent(), APP, audio_msgs(), BASE, bind_url(), CAPS, cc_msg(), code() (+56 more)

### Community 23 - "link.rs"
Cohesion: 0.13
Nodes (19): ALPHA, auth(), complete_ff(), ff_fail(), ff_poll(), ff_start(), FF_TTL, ff_yt() (+11 more)

### Community 24 - "Pipe"
Cohesion: 0.09
Nodes (21): LB, Pipe, W, split(), Blk, dl(), dl_from(), dl_pre() (+13 more)

### Community 25 - "Ipv4Addr"
Cohesion: 0.31
Nodes (7): addr4(), DCACHE, dns_a(), dns_q(), MDNS, query_a(), query_tls()

### Community 27 - ".get"
Cohesion: 0.20
Nodes (14): access_request(), access_status(), app_sig(), body_ok(), hex(), host_hdr(), login_saved(), login_with() (+6 more)

### Community 28 - "ultimate-smart-tube/src/cast.rs"
Cohesion: 0.11
Nodes (17): cast_name(), CFG, code(), DIAL, dial_conn(), dial_http(), enc(), local_ip() (+9 more)

### Community 29 - "feed.rs"
Cohesion: 0.12
Nodes (23): accounts(), get_u64(), background(), every(), Feed, FEEDS, get(), is_short() (+15 more)

### Community 30 - "dearrow.rs"
Cohesion: 0.05
Nodes (41): CACHE, fetch(), get(), apply(), Brand, brand(), CACHE, fetch() (+33 more)

### Community 31 - ".key_play"
Cohesion: 0.16
Nodes (5): cc_list_req(), fetch_cc(), fetch_cc_list(), fetch_reasons(), refresh_cc_list()

### Community 32 - "Config Serena"
Cohesion: 0.08
Nodes (25): activation_command, activation_command_timeout, added_modes, agent_interface, default_modes, encoding, excluded_apis, excluded_tools (+17 more)

### Community 33 - "Cfg"
Cohesion: 0.11
Nodes (29): Cfg, act(), comment_act(), fetch_avatar(), fetch_banner(), fetch_comments(), fetch_endscreen(), fetch_img() (+21 more)

### Community 34 - ".draw_set_right"
Cohesion: 0.14
Nodes (4): cat_range(), ink(), set_cats(), SrvEd

### Community 35 - "home.rs"
Cohesion: 0.12
Nodes (55): any_cont(), api_search(), browse(), CACHE, channel(), clean(), ctx(), enc() (+47 more)

### Community 36 - "Rgba"
Cohesion: 0.08
Nodes (19): pm(), Rgba, BG, BLACK, CARD, DIM, FOC, RED (+11 more)

### Community 37 - "CI image Firefox"
Cohesion: 0.09
Nodes (22): runs-on, steps, jobs, build, name, on, push, workflow_dispatch (+14 more)

### Community 38 - "codec"
Cohesion: 0.13
Nodes (24): AImageReader_delete(), AMediaCodec_configure(), AMediaCodec_createDecoderByType(), AMediaFormat, AMediaFormat_delete(), AMediaFormat_new(), AMediaFormat_setBuffer(), AMediaFormat_setInt32() (+16 more)

### Community 39 - "St"
Cohesion: 0.07
Nodes (3): fetch_sheet(), scope_label(), St

### Community 40 - "c_uint"
Cohesion: 0.19
Nodes (16): glAttachShader(), glBindTexture(), glBufferData(), glCreateProgram(), glDeleteTextures(), glEnable(), glEnableVertexAttribArray(), glGenerateMipmap() (+8 more)

### Community 42 - "enc"
Cohesion: 0.12
Nodes (15): chat_start(), enc(), fetch_channel(), fetch_creasons(), fetch_hist_more(), fetch_hsearch_more(), fetch_img_sized(), fetch_page_more() (+7 more)

### Community 43 - "Res"
Cohesion: 0.28
Nodes (8): prefetch_only(), prepare(), note_origin(), Res, resolve(), unix_s(), prefetch(), Prev

### Community 44 - "Runnable"
Cohesion: 0.12
Nodes (6): Runnable, Runnable, Runnable, Runnable, Runnable, Runnable

### Community 45 - "android.content.Intent"
Cohesion: 0.12
Nodes (4): Runnable, android.content.BroadcastReceiver, S, Boot

### Community 47 - "run"
Cohesion: 0.12
Nodes (16): Anim, current_profile(), default_profile(), img_budget(), new_st(), previous_profile(), prof_locked(), profiles() (+8 more)

### Community 48 - ".push"
Cohesion: 0.07
Nodes (11): access_flow(), grouped(), js(), opt_label(), parse_prefs(), parse_subs_page(), Pin, prefs_of() (+3 more)

### Community 49 - "Src"
Cohesion: 0.11
Nodes (21): Src, Bx, Bx<'a>, esds_asc(), hdr(), Mp4, u32be(), u64be() (+13 more)

### Community 50 - ".slist"
Cohesion: 0.21
Nodes (9): fetch_hsearch(), fetch_search(), fetch_suggest(), norm_q(), q2(), scope_api(), scope_local(), set_find() (+1 more)

### Community 51 - "ffi.rs"
Cohesion: 0.11
Nodes (51): AAudio_createStreamBuilder(), AAudioStream, AAudioStream_close(), AAudioStream_getBufferCapacityInFrames(), AAudioStream_getFramesRead(), AAudioStream_getFramesWritten(), AAudioStream_getTimestamp(), AAudioStream_getXRunCount() (+43 more)

### Community 54 - "Conn"
Cohesion: 0.22
Nodes (7): Conn, POOL, pool_fresh(), pool_put(), pool_take(), get_range(), keep_conns()

### Community 55 - "Row"
Cohesion: 0.15
Nodes (17): age(), hist_push(), Item, now_unix(), refresh_row(), regroup(), Row, split_push() (+9 more)

### Community 56 - ".get"
Cohesion: 0.22
Nodes (3): Glide, mix(), rail_y()

### Community 57 - "net.rs"
Cohesion: 0.08
Nodes (26): AKEY, ALIAS, BASE, call(), CFG, DA, DNS, ensure_key() (+18 more)

### Community 59 - "Player"
Cohesion: 0.22
Nodes (14): Prompt jetons PO (bgutil), Prompt jetons PO (bgutil), bgutil-ytdlp-pot-provider, Jeton PO (Proof of Origin), Jeton PO (Proof of Origin), play(), url_arg(), token() (+6 more)

### Community 60 - "manifest.json"
Cohesion: 0.17
Nodes (11): background, scripts, browser_specific_settings, gecko, content_scripts, description, id, manifest_version (+3 more)

### Community 61 - "yt.rs"
Cohesion: 0.09
Nodes (30): agent(), CACHE, cc_list(), cc_text(), is_short(), MT_DIR, mt_file(), MT_KEEP_S (+22 more)

### Community 63 - "St"
Cohesion: 0.15
Nodes (9): cfg(), connect_srv(), mdns(), open_srv(), Rw, St, P, T (+1 more)

### Community 64 - "fetch_info"
Cohesion: 0.29
Nodes (6): Adm, ARow, Act, Choice, Info, fetch_info()

### Community 65 - "SetE"
Cohesion: 0.13
Nodes (14): admin_req(), fetch_admin(), fetch_sbfull(), SetE, Action, Admin, Block, Cat (+6 more)

### Community 66 - "Ultimate Agent Tube : le serveur"
Cohesion: 0.20
Nodes (11): bgutil-ytdlp-pot-provider, Ultimate Tube (README racine), Ultimate Agent Tube : le serveur, API /v1 texte (play, home, login, cast, app…), data/server.txt réglages (pot_url, ha_url…), PAGE, Page télécommande (/v1/tele/*), Ultimate Firefox Tube (+3 more)

### Community 67 - "c_int"
Cohesion: 0.22
Nodes (10): glCompileShader(), glCreateShader(), glGenBuffers(), glGetShaderInfoLog(), glGetShaderiv(), glGetUniformLocation(), glShaderSource(), glUniform2f() (+2 more)

### Community 68 - ".sb_cfg"
Cohesion: 0.18
Nodes (3): bar_rgba(), sb_cfg_in(), sb_label()

### Community 71 - "Mémoire ut-agent (modules)"
Cohesion: 0.22
Nodes (10): Mémoire ut-agent (modules), Conventions de code, Carte du dépôt (mem:core), Maintenance des mémoires Serena, Mémoire smart-tube (modules), Cache avatars sans limite (gel mémoire), Commandes suggérées (build.sh, cargo check), Ne pas pousser Cargo.lock racine (+2 more)

### Community 72 - "Acct"
Cohesion: 0.33
Nodes (10): Acct, account_ids(), call(), get(), history_tv(), menu_do(), menu_undo(), playlist_set() (+2 more)

### Community 74 - "cc_translated"
Cohesion: 0.32
Nodes (13): cc_translated(), mt_chunks(), mt_deepl(), mt_google(), mt_key(), mt_local(), mt_post(), mt_refresh() (+5 more)

### Community 77 - "Gl"
Cohesion: 0.09
Nodes (5): Gl, cover_k(), png_tex(), skel_c(), wrap()

### Community 83 - "Ultimate Smart Tube logo (gradient U with play button)"
Cohesion: 0.67
Nodes (4): Ultimate Smart Tube logo (gradient U with play button), Ultimate Smart Tube full logo (U mark + white wordmark), Android TV launcher banner (logo + Ultimate Smart Tube text), App launcher icon (U play logo)

### Community 84 - "build.sh"
Cohesion: 0.50
Nodes (3): PATH, build.sh script, UT_VN

### Community 103 - "Hub"
Cohesion: 0.23
Nodes (3): async_setup_entry(), async_unload_entry(), Hub

### Community 105 - "Mutex"
Cohesion: 0.12
Nodes (15): NEWCH, NUDGE, SCOPED, TV_VER, TVTRACK, FAILS, FF, FF_CANCELLED (+7 more)

### Community 109 - "Player"
Cohesion: 0.39
Nodes (8): local(), Caps, fam(), fits(), Fmt, pick(), qual(), quals()

### Community 110 - "ultimate_smart_tube/manifest.json"
Cohesion: 0.22
Nodes (8): codeowners, config_flow, documentation, domain, iot_class, name, requirements, version

## Knowledge Gaps
- **101 isolated node(s):** `T`, `Ok`, `Missing`, `Revoked`, `Surf` (+96 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 617 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **41 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Ev` connect `Démarrage et événements TV` to `Pont JNI Android`, `Rgba`, `ui_yt.rs`, `UI : miniatures et abonnements`, `Res`, `St`, `run`, `Row`, `ultimate-smart-tube/src/cast.rs`?**
  _High betweenness centrality (0.081) - this node is a cross-community bridge._
- **Are the 8 inferred relationships involving `Ev` (e.g. with `Res` and `Chan`) actually correct?**
  _`Ev` has 8 INFERRED edges - model-reasoned connections that need verification._
- **What connects `T`, `Ok`, `Missing` to the rest of the system?**
  _101 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Icônes Material` be split into smaller, more focused modules?**
  _Cohesion score 0.020833333333333332 - nodes in this community are weakly interconnected._
- **Why does `Gl` connect `Gl` to `.draw_set_right`, `c_int`, `Rgba`, `ui_yt.rs`, `.sb_cfg`, `UI : miniatures et abonnements`, `c_uint`, `St`, `gl.rs`, `.draw_lib_page`, `.glyph`, `run`, `St`, `.key_play`, `.pref`, `.push`, `.get`, `.key_play`?**
  _High betweenness centrality (0.059) - this node is a cross-community bridge._
- **Are the 61 inferred relationships involving `Cfg` (e.g. with `act()` and `admin_req()`) actually correct?**
  _`Cfg` has 61 INFERRED edges - model-reasoned connections that need verification._
- **Should `history.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.06523855890944498 - nodes in this community are weakly interconnected._