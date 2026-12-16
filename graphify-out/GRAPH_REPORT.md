# Graph Report - ultimate-tube  (2026-12-16)

## Corpus Check
- 90 files · ~252,606 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 17 file(s) not represented in the graph (top: (none) 5, .conf 4, .xml 3)

## Summary
- 2584 nodes · 6260 edges · 113 communities (75 shown, 38 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 282 edges (avg confidence: 0.72)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `7f4fe831`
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
- wrap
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
- .get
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
- run
- St
- c_uint
- A
- enc
- now_ns
- Runnable
- android.content.Intent
- .vo
- q
- .push
- Src
- duration
- ffi.rs
- __init__.py
- android.view.SurfaceHolder
- Conn
- Row
- .draw_rail_in
- net.rs
- remote.rs
- manifest.json
- yt.rs
- St
- fetch_info
- SetE
- pull_prefs
- c_int
- .sb_cfg
- Override
- .glyph
- Player
- cc_translated
- Release v1.0.0.0 (29 nov.)
- android.text.TextWatcher
- Gl
- Mutex
- Stretch
- player
- Ultimate Smart Tube logo (gradient U with play button)
- build.sh
- .quad2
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
- sponsor.rs
- Fx
- hashmap
- async_setup_entry
- Player
- ultimate_smart_tube/manifest.json
- lyrics.rs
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

## Communities (113 total, 38 thin omitted)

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
Nodes (48): CUR, DYING, GEN, Java_fr_nzosifou_ultimatesmarttube_A_hw(), Java_fr_nzosifou_ultimatesmarttube_A_i(), Java_fr_nzosifou_ultimatesmarttube_A_k(), Java_fr_nzosifou_ultimatesmarttube_A_kd(), Java_fr_nzosifou_ultimatesmarttube_A_ks() (+40 more)

### Community 4 - "ui_yt.rs"
Cohesion: 0.03
Nodes (69): ACCESS_GEN, B_AUDIO, B_CC, B_CHAN, B_COMM, B_DESC, B_DISLIKE, B_LIKE (+61 more)

### Community 6 - "Lecteur : horloge et pause"
Cohesion: 0.06
Nodes (44): ALAT, APTS0, ARATE, ASTREAM, Blk, CLOCK, CLOSING, CREATED (+36 more)

### Community 7 - "UI : miniatures et abonnements"
Cohesion: 0.05
Nodes (45): age(), BACK_EXITS, BOOT_GEN, CH, CW, Launcher, FRAME, GAP (+37 more)

### Community 8 - "controller.py"
Cohesion: 0.05
Nodes (27): fetch(), H, model(), records(), run(), clean(), ctx(), CV (+19 more)

### Community 9 - "api.rs"
Cohesion: 0.14
Nodes (32): api_get(), token(), abuse_reasons(), API, avatar(), AVATARS, channel(), channel_info() (+24 more)

### Community 10 - "gl.rs"
Cohesion: 0.10
Nodes (17): AT, CAT, eglChooseConfig(), eglCreateContext(), eglCreateWindowSurface(), eglDestroySurface(), eglGetDisplay(), eglInitialize() (+9 more)

### Community 11 - ".draw_lib_page"
Cohesion: 0.09
Nodes (8): Item, empty_text(), fetch_page(), note_mix_seed(), remote_dirty(), row_icon(), scope_label(), tab_label()

### Community 12 - "handle"
Cohesion: 0.29
Nodes (15): acct_of(), chan(), changelog(), clean(), dev(), handle(), home(), main() (+7 more)

### Community 13 - "Appels Java (jv.rs)"
Cohesion: 0.14
Nodes (30): ao(), ap(), apos(), ar(), aw(), channels(), CLS, env() (+22 more)

### Community 14 - "St"
Cohesion: 0.12
Nodes (5): Refetched, mix(), St, Cmt, Es

### Community 15 - "wrap"
Cohesion: 0.15
Nodes (5): LPage, skel_c(), spinner(), sub_dy(), wrap()

### Community 16 - ".pref"
Cohesion: 0.07
Nodes (4): fold(), mix_seed(), parse_subs_page(), sbv_place()

### Community 17 - "admin.rs"
Cohesion: 0.08
Nodes (47): act(), ago(), CFG, cfg_all(), CFG_C, code(), devs_of(), email_of() (+39 more)

### Community 18 - "http"
Cohesion: 0.15
Nodes (15): prefetch_only(), prepare(), ensure_key(), http(), http_img(), note_origin(), param(), refresh_url() (+7 more)

### Community 19 - "access.rs"
Cohesion: 0.06
Nodes (58): admin_conn(), check_pass(), configured(), DB, DBM, decide(), DEFAULT_PASS, fail() (+50 more)

### Community 20 - "preload.rs"
Cohesion: 0.17
Nodes (14): background(), CAPS, DIR, fetch(), have(), MAX_VIDEOS, note_caps(), one() (+6 more)

### Community 21 - "acct.rs"
Cohesion: 0.15
Nodes (21): account_of(), client(), Db, DB, DB_PATH, GUEST, login_start(), login_status() (+13 more)

### Community 22 - "Cast côté serveur (Lounge)"
Cohesion: 0.09
Nodes (51): agent(), APP, audio_msgs(), BASE, bind_url(), CAPS, cc_msg(), code() (+43 more)

### Community 23 - "link.rs"
Cohesion: 0.05
Nodes (44): Mémoire ut-agent (modules), Conventions de code, Carte du dépôt (mem:core), Maintenance des mémoires Serena, Mémoire smart-tube (modules), Cache avatars sans limite (gel mémoire), Commandes suggérées (build.sh, cargo check), Ne pas pousser Cargo.lock racine (+36 more)

### Community 24 - "Pipe"
Cohesion: 0.08
Nodes (23): LB, Pipe, W, ANativeWindow_release(), audio_t(), dl(), dl_from(), dl_pre() (+15 more)

### Community 25 - "Ipv4Addr"
Cohesion: 0.31
Nodes (7): addr4(), DCACHE, dns_a(), dns_q(), MDNS, query_a(), query_tls()

### Community 27 - ".get"
Cohesion: 0.18
Nodes (16): access_request(), access_status(), app_sig(), body_ok(), call(), hex(), host_hdr(), http_post() (+8 more)

### Community 28 - "ultimate-smart-tube/src/cast.rs"
Cohesion: 0.11
Nodes (17): cast_name(), CFG, code(), DIAL, dial_conn(), dial_http(), enc(), local_ip() (+9 more)

### Community 29 - "feed.rs"
Cohesion: 0.14
Nodes (20): accounts(), background(), every(), Feed, FEEDS, get(), is_short(), KEEP (+12 more)

### Community 30 - "dearrow.rs"
Cohesion: 0.16
Nodes (16): apply(), Brand, brand(), CACHE, fetch(), fetch_limited(), FLIGHT, lookup() (+8 more)

### Community 31 - ".key_play"
Cohesion: 0.11
Nodes (10): cc_list_req(), fetch_cc(), fetch_cc_list(), fetch_comments(), fetch_pls(), fetch_reasons(), hist_ctl(), menu_act() (+2 more)

### Community 32 - "Config Serena"
Cohesion: 0.08
Nodes (25): activation_command, activation_command_timeout, added_modes, agent_interface, default_modes, encoding, excluded_apis, excluded_tools (+17 more)

### Community 33 - "Cfg"
Cohesion: 0.13
Nodes (25): Cfg, current_profile(), default_profile(), new_st(), pin_hash(), pin_ok(), previous_profile(), prof_cfg() (+17 more)

### Community 34 - "AMediaCodec"
Cohesion: 0.14
Nodes (33): AImageReader, AImageReader_delete(), AImageReader_getWindow(), AImageReader_newWithUsage(), AMediaCodec, AMediaCodec_configure(), AMediaCodec_createDecoderByType(), AMediaCodec_delete() (+25 more)

### Community 35 - "home.rs"
Cohesion: 0.11
Nodes (62): Acct, account_ids(), any_cont(), api_search(), browse(), CACHE, call(), channel() (+54 more)

### Community 36 - "Rgba"
Cohesion: 0.09
Nodes (19): Rgba, BG, BLACK, CARD, DIM, FOC, RED, TXT (+11 more)

### Community 37 - "CI image Firefox"
Cohesion: 0.09
Nodes (22): runs-on, steps, jobs, build, name, on, push, workflow_dispatch (+14 more)

### Community 38 - "run"
Cohesion: 0.11
Nodes (8): Resolved, Thumb, ThumbFail, Glide, img_budget(), run(), split_page(), thumbs()

### Community 39 - "St"
Cohesion: 0.06
Nodes (3): act(), fetch_notif(), St

### Community 40 - "c_uint"
Cohesion: 0.18
Nodes (18): glActiveTexture(), glAttachShader(), glBindBuffer(), glBindTexture(), glBlendFunc(), glBufferData(), glClear(), glClearColor() (+10 more)

### Community 42 - "enc"
Cohesion: 0.10
Nodes (19): enc(), fetch_creasons(), fetch_hist_more(), fetch_hsearch(), fetch_hsearch_more(), fetch_img_sized(), fetch_page_more(), fetch_page_row_more() (+11 more)

### Community 43 - "now_ns"
Cohesion: 0.19
Nodes (20): AAudioStream_requestStart(), AMediaCodec_flush(), ms(), now_ns(), play_pause(), play_pos_ms(), apply_gain(), audio() (+12 more)

### Community 44 - "Runnable"
Cohesion: 0.12
Nodes (6): Runnable, Runnable, Runnable, Runnable, Runnable, Runnable

### Community 45 - "android.content.Intent"
Cohesion: 0.12
Nodes (4): Runnable, android.content.BroadcastReceiver, S, Boot

### Community 47 - "q"
Cohesion: 0.12
Nodes (17): admin_req(), comment_act(), fetch_admin(), fetch_endscreen(), fetch_menu(), fetch_menu_old(), fetch_next(), fetch_replies() (+9 more)

### Community 48 - ".push"
Cohesion: 0.08
Nodes (11): access_flow(), Chan, count(), fetch_channel(), grouped(), js(), opt_label(), Pin (+3 more)

### Community 49 - "Src"
Cohesion: 0.11
Nodes (21): Src, Bx, Bx<'a>, esds_asc(), hdr(), Mp4, u32be(), u64be() (+13 more)

### Community 50 - "duration"
Cohesion: 0.16
Nodes (5): CACHE, fetch(), get(), CACHE, CACHE

### Community 51 - "ffi.rs"
Cohesion: 0.12
Nodes (37): AAudio_createStreamBuilder(), AAudioStream, AAudioStream_close(), AAudioStream_getBufferCapacityInFrames(), AAudioStream_getFramesRead(), AAudioStream_getFramesWritten(), AAudioStream_getTimestamp(), AAudioStream_getXRunCount() (+29 more)

### Community 54 - "Conn"
Cohesion: 0.33
Nodes (3): Conn, pool_put(), pool_take()

### Community 55 - "Row"
Cohesion: 0.20
Nodes (11): hist_push(), refresh_row(), regroup(), Row, split_push(), split_rows(), wl_reels(), chan_rows() (+3 more)

### Community 56 - ".draw_rail_in"
Cohesion: 0.24
Nodes (3): Anim, rail_y(), sec_browse()

### Community 57 - "net.rs"
Cohesion: 0.08
Nodes (20): AKEY, ALIAS, BASE, CFG, DA, DNS, IP_CHANGED, ORIGIN (+12 more)

### Community 59 - "remote.rs"
Cohesion: 0.23
Nodes (13): bump(), command(), EVV, field(), get(), is_on(), online(), poll() (+5 more)

### Community 60 - "manifest.json"
Cohesion: 0.17
Nodes (11): background, scripts, browser_specific_settings, gecko, content_scripts, description, id, manifest_version (+3 more)

### Community 61 - "yt.rs"
Cohesion: 0.11
Nodes (22): CACHE, cc_list(), MT_DIR, mt_file(), MT_KEEP_S, mt_load(), MT_LOCAL, MT_OFF (+14 more)

### Community 63 - "St"
Cohesion: 0.15
Nodes (10): cfg(), connect_srv(), mdns(), open_srv(), Rw, srv_real(), St, P (+2 more)

### Community 64 - "fetch_info"
Cohesion: 0.29
Nodes (6): Adm, ARow, Act, Choice, Info, fetch_info()

### Community 65 - "SetE"
Cohesion: 0.15
Nodes (14): fetch_sbfull(), norm_q(), set_find(), set_title(), SetE, Action, Block, Cat (+6 more)

### Community 66 - "pull_prefs"
Cohesion: 0.29
Nodes (8): load_prefs(), parse_prefs(), pref_defaults(), pull_prefs(), push_prefs(), rec_of(), sync_body(), sync_ts()

### Community 67 - "c_int"
Cohesion: 0.17
Nodes (12): glCompileShader(), glCreateShader(), glDeleteTextures(), glGenBuffers(), glGetShaderInfoLog(), glGetShaderiv(), glGetUniformLocation(), glShaderSource() (+4 more)

### Community 68 - ".sb_cfg"
Cohesion: 0.14
Nodes (4): bar_rgba(), sb_cfg_in(), sb_label(), skip_label()

### Community 71 - ".glyph"
Cohesion: 0.18
Nodes (4): glGenerateMipmap(), glPixelStorei(), glTexSubImage2D(), Glyph

### Community 72 - "Player"
Cohesion: 0.22
Nodes (14): Prompt jetons PO (bgutil), Prompt jetons PO (bgutil), bgutil-ytdlp-pot-provider, Jeton PO (Proof of Origin), Jeton PO (Proof of Origin), play(), url_arg(), token() (+6 more)

### Community 74 - "cc_translated"
Cohesion: 0.32
Nodes (13): cc_translated(), mt_chunks(), mt_deepl(), mt_google(), mt_key(), mt_local(), mt_post(), mt_refresh() (+5 more)

### Community 77 - "Gl"
Cohesion: 0.07
Nodes (9): Gl, cat_range(), cover_k(), fetch_sheet(), ink(), local_hm(), png_tex(), set_cats() (+1 more)

### Community 78 - "Mutex"
Cohesion: 0.17
Nodes (11): GAMES, MENUS, NEWCH, NUDGE, SCOPED, TV_VER, TVTRACK, FAILS (+3 more)

### Community 81 - "player"
Cohesion: 0.21
Nodes (12): agent(), cc_text(), is_short(), parse(), player(), player_req(), prefetch(), storyboard() (+4 more)

### Community 83 - "Ultimate Smart Tube logo (gradient U with play button)"
Cohesion: 0.67
Nodes (4): Ultimate Smart Tube logo (gradient U with play button), Ultimate Smart Tube full logo (U mark + white wordmark), Android TV launcher banner (logo + Ultimate Smart Tube text), App launcher icon (U play logo)

### Community 84 - "build.sh"
Cohesion: 0.50
Nodes (3): PATH, build.sh script, UT_VN

### Community 103 - "Hub"
Cohesion: 0.23
Nodes (3): async_setup_entry(), async_unload_entry(), Hub

### Community 105 - "sponsor.rs"
Cohesion: 0.35
Nodes (9): ACTS, CACHE, cached(), CATS, chapters(), full_many(), Info, info() (+1 more)

### Community 107 - "hashmap"
Cohesion: 0.33
Nodes (5): CACHE, clean(), get(), text(), UA

### Community 109 - "Player"
Cohesion: 0.39
Nodes (8): local(), Caps, fam(), fits(), Fmt, pick(), qual(), quals()

### Community 110 - "ultimate_smart_tube/manifest.json"
Cohesion: 0.22
Nodes (8): codeowners, config_flow, documentation, domain, iot_class, name, requirements, version

### Community 111 - "lyrics.rs"
Cohesion: 0.43
Nodes (6): CACHE, find(), LYRICS, musical(), query(), warm()

## Knowledge Gaps
- **101 isolated node(s):** `Revoked`, `Surf`, `Gone`, `Key`, `LongOk` (+96 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 619 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **38 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `St` connect `St` to `fetch_info`, `Cfg`, `SetE`, `.sb_cfg`, `enc`, `.draw_lib_page`, `Gl`, `wrap`, `.push`, `.pref`, `q`, `.key_play`?**
  _High betweenness centrality (0.055) - this node is a cross-community bridge._
- **Are the 8 inferred relationships involving `Ev` (e.g. with `Res` and `Chan`) actually correct?**
  _`Ev` has 8 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Revoked`, `Surf`, `Gone` to the rest of the system?**
  _101 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Icônes Material` be split into smaller, more focused modules?**
  _Cohesion score 0.020833333333333332 - nodes in this community are weakly interconnected._
- **Why does `Gl` connect `Gl` to `c_int`, `Rgba`, `ui_yt.rs`, `run`, `.glyph`, `c_uint`, `UI : miniatures et abonnements`, `gl.rs`, `.draw_lib_page`, `.sb_cfg`, `St`, `St`, `wrap`, `.push`, `.pref`, `.quad2`, `.draw_rail_in`, `.key_play`?**
  _High betweenness centrality (0.050) - this node is a cross-community bridge._
- **Are the 61 inferred relationships involving `Cfg` (e.g. with `act()` and `admin_req()`) actually correct?**
  _`Cfg` has 61 INFERRED edges - model-reasoned connections that need verification._
- **Should `history.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.06523855890944498 - nodes in this community are weakly interconnected._