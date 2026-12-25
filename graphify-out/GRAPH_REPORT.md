# Graph Report - ultimate-tube  (2026-12-25)

## Corpus Check
- 90 files · ~253,634 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 17 file(s) not represented in the graph (top: (none) 5, .conf 4, .xml 3)

## Summary
- 2583 nodes · 6279 edges · 115 communities (73 shown, 42 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 280 edges (avg confidence: 0.73)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `9cb22a16`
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
- .draw_reel
- .sbv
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
- ANativeWindow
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
- .rows
- .push
- Src
- Ultimate Agent Tube : le serveur
- ffi.rs
- __init__.py
- android.view.SurfaceHolder
- boot
- Row
- Anim
- net.rs
- Mémoire ut-agent (modules)
- manifest.json
- yt.rs
- St
- .draw_lib_page
- SetE
- Dm
- c_int
- .new
- Override
- .glyph
- player
- cc_translated
- Release v1.0.0.0 (29 nov.)
- android.text.TextWatcher
- Gl
- .get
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
- .set_pref
- thumbs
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

## Communities (115 total, 42 thin omitted)

### Community 0 - "Icônes Material"
Cohesion: 0.02
Nodes (95): ACCOUNT_CIRCLE, ADD, ADD_COMMENT, ALBUM, ARROW_BACK, ARROW_UPWARD, ASPECT_RATIO, BACKSPACE (+87 more)

### Community 1 - "history.rs"
Cohesion: 0.07
Nodes (72): alive(), auth(), check(), civil_from_days(), clean(), cm_tokens(), CmTok, CMTOK (+64 more)

### Community 2 - "Démarrage et événements TV"
Cohesion: 0.03
Nodes (65): Ev, Admin, Avatar, Cast, CastCode, CcList, CcRefresh, CcText (+57 more)

### Community 3 - "Pont JNI Android"
Cohesion: 0.06
Nodes (47): LB, W, CUR, DYING, GEN, Java_fr_nzosifou_ultimatesmarttube_A_hw(), Java_fr_nzosifou_ultimatesmarttube_A_i(), Java_fr_nzosifou_ultimatesmarttube_A_k() (+39 more)

### Community 4 - "ui_yt.rs"
Cohesion: 0.03
Nodes (78): ACCESS_GEN, B_AUDIO, B_CC, B_CHAN, B_COMM, B_DESC, B_DISLIKE, B_LIKE (+70 more)

### Community 6 - "Lecteur : horloge et pause"
Cohesion: 0.05
Nodes (47): play_pause(), play_pos_ms(), ALAT, apply_gain(), APTS0, ARATE, ASTREAM, CLOCK (+39 more)

### Community 7 - "UI : miniatures et abonnements"
Cohesion: 0.05
Nodes (39): Mémoire smart-tube (modules), Cache avatars sans limite (gel mémoire), MT_OFF, BACK_EXITS, BOOT_GEN, CH, CW, FRAME (+31 more)

### Community 8 - "controller.py"
Cohesion: 0.05
Nodes (27): fetch(), H, model(), records(), run(), clean(), ctx(), CV (+19 more)

### Community 9 - "api.rs"
Cohesion: 0.14
Nodes (32): api_get(), token(), abuse_reasons(), API, avatar(), AVATARS, channel(), channel_info() (+24 more)

### Community 10 - "gl.rs"
Cohesion: 0.11
Nodes (15): AT, CAT, eglSwapBuffers(), FS, FxBuild, glActiveTexture(), glBindBuffer(), glBlendFunc() (+7 more)

### Community 12 - "handle"
Cohesion: 0.24
Nodes (19): acct_of(), chan(), changelog(), clean(), dev(), handle(), home(), main() (+11 more)

### Community 13 - "Appels Java (jv.rs)"
Cohesion: 0.14
Nodes (30): ao(), ap(), apos(), ar(), aw(), channels(), CLS, env() (+22 more)

### Community 14 - "St"
Cohesion: 0.11
Nodes (5): Refetched, Resolved, St, Cmt, Es

### Community 15 - ".draw_reel"
Cohesion: 0.13
Nodes (4): fetch_notif(), scope_label(), spinner(), sub_dy()

### Community 16 - ".sbv"
Cohesion: 0.14
Nodes (3): fold(), sbv_in(), sbv_place()

### Community 17 - "admin.rs"
Cohesion: 0.08
Nodes (47): act(), ago(), CFG, cfg_all(), CFG_C, code(), devs_of(), email_of() (+39 more)

### Community 18 - "http"
Cohesion: 0.24
Nodes (9): prefetch_only(), prepare(), note_origin(), Res, resolve(), unix_s(), get_range(), prefetch() (+1 more)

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
Cohesion: 0.06
Nodes (43): NEWCH, NUDGE, SCOPED, TV_VER, TVTRACK, ALPHA, auth(), Code (+35 more)

### Community 24 - "Pipe"
Cohesion: 0.11
Nodes (19): Pipe, Blk, dl(), dl_from(), dl_pre(), dl_seg(), first_seq(), is_current() (+11 more)

### Community 25 - "Ipv4Addr"
Cohesion: 0.36
Nodes (8): local_ip(), addr4(), DCACHE, dns_a(), dns_q(), mdns(), query_a(), query_tls()

### Community 27 - ".key_settings"
Cohesion: 0.12
Nodes (5): cat_range(), cover_k(), ink(), set_cats(), SrvEd

### Community 28 - "ultimate-smart-tube/src/cast.rs"
Cohesion: 0.11
Nodes (16): cast_name(), CFG, code(), DIAL, dial_conn(), dial_http(), enc(), NAME (+8 more)

### Community 29 - "feed.rs"
Cohesion: 0.15
Nodes (20): accounts(), background(), every(), Feed, FEEDS, get(), is_short(), KEEP (+12 more)

### Community 30 - "dearrow.rs"
Cohesion: 0.09
Nodes (20): CACHE, fetch(), get(), CACHE, clean(), get(), text(), UA (+12 more)

### Community 31 - ".key_play"
Cohesion: 0.08
Nodes (8): act(), fetch_cc(), fetch_comments(), fetch_reasons(), hist_ctl(), menu_act(), post_comment(), refresh_cc_list()

### Community 32 - "Config Serena"
Cohesion: 0.08
Nodes (25): activation_command, activation_command_timeout, added_modes, agent_interface, default_modes, encoding, excluded_apis, excluded_tools (+17 more)

### Community 33 - "Cfg"
Cohesion: 0.07
Nodes (47): Cfg, current_profile(), default_profile(), new_st(), pin_hash(), pin_ok(), previous_profile(), prof_cfg() (+39 more)

### Community 34 - "ANativeWindow"
Cohesion: 0.23
Nodes (13): AImageReader, AImageReader_delete(), AImageReader_getWindow(), AImageReader_newWithUsage(), ANativeWindow, ANativeWindow_acquire(), ANativeWindow_release(), drop_warm() (+5 more)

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

### Community 39 - ".sb_cfg"
Cohesion: 0.18
Nodes (3): bar_rgba(), sb_cfg_in(), sb_label()

### Community 40 - "glBindTexture"
Cohesion: 0.53
Nodes (4): glBindTexture(), glGenTextures(), glTexImage2D(), glTexParameteri()

### Community 42 - "enc"
Cohesion: 0.09
Nodes (22): enc(), fetch_creasons(), fetch_hist_more(), fetch_hsearch(), fetch_hsearch_more(), fetch_img_sized(), fetch_page_more(), fetch_page_row_more() (+14 more)

### Community 43 - "now_ns"
Cohesion: 0.15
Nodes (31): AMediaCodec, AMediaCodec_configure(), AMediaCodec_createDecoderByType(), AMediaCodec_delete(), AMediaCodec_dequeueInputBuffer(), AMediaCodec_dequeueOutputBuffer(), AMediaCodec_getInputBuffer(), AMediaCodec_getOutputBuffer() (+23 more)

### Community 44 - "Runnable"
Cohesion: 0.12
Nodes (6): Runnable, Runnable, Runnable, Runnable, Runnable, Runnable

### Community 45 - "android.content.Intent"
Cohesion: 0.12
Nodes (4): Runnable, android.content.BroadcastReceiver, S, Boot

### Community 48 - ".push"
Cohesion: 0.09
Nodes (9): access_flow(), count(), fetch_channel(), grouped(), js(), opt_label(), Pin, prefs_of() (+1 more)

### Community 49 - "Src"
Cohesion: 0.13
Nodes (15): Src, Bx, Bx<'a>, esds_asc(), hdr(), Mp4, u32be(), u64be() (+7 more)

### Community 50 - "Ultimate Agent Tube : le serveur"
Cohesion: 0.20
Nodes (11): bgutil-ytdlp-pot-provider, Ultimate Tube (README racine), Ultimate Agent Tube : le serveur, API /v1 texte (play, home, login, cast, app…), data/server.txt réglages (pot_url, ha_url…), PAGE, Page télécommande (/v1/tele/*), Ultimate Firefox Tube (+3 more)

### Community 51 - "ffi.rs"
Cohesion: 0.11
Nodes (44): AAudio_createStreamBuilder(), AAudioStream, AAudioStream_close(), AAudioStream_getBufferCapacityInFrames(), AAudioStream_getFramesRead(), AAudioStream_getFramesWritten(), AAudioStream_getTimestamp(), AAudioStream_getXRunCount() (+36 more)

### Community 54 - "boot"
Cohesion: 0.09
Nodes (24): age(), boot(), bsend(), check_update(), Home, HomeErr, HomeMore, HomeNudge (+16 more)

### Community 55 - "Row"
Cohesion: 0.19
Nodes (13): hist_push(), Item, refresh_row(), regroup(), Row, run(), split_push(), split_rows() (+5 more)

### Community 57 - "net.rs"
Cohesion: 0.07
Nodes (24): CACHE, THUMBS, WARM_SEEN, BASE, call(), cfg(), CFG, DA (+16 more)

### Community 59 - "Mémoire ut-agent (modules)"
Cohesion: 0.29
Nodes (8): Mémoire ut-agent (modules), Conventions de code, Carte du dépôt (mem:core), Maintenance des mémoires Serena, Commandes suggérées (build.sh, cargo check), Ne pas pousser Cargo.lock racine, Fin de tâche, Stack technique (Rust 2024, ureq, GLES3)

### Community 60 - "manifest.json"
Cohesion: 0.17
Nodes (11): background, scripts, browser_specific_settings, gecko, content_scripts, description, id, manifest_version (+3 more)

### Community 61 - "yt.rs"
Cohesion: 0.10
Nodes (26): atracks(), cc_list(), lang_fr(), MT_DIR, mt_file(), MT_KEEP_S, mt_load(), MT_LOCAL (+18 more)

### Community 63 - "St"
Cohesion: 0.12
Nodes (11): Conn, connect_srv(), open_srv(), POOL, pool_put(), pool_take(), Rw, St (+3 more)

### Community 64 - ".draw_lib_page"
Cohesion: 0.10
Nodes (8): empty_text(), fetch_page(), local_hm(), mix_seed(), note_mix_seed(), remote_dirty(), row_icon(), tab_label()

### Community 65 - "SetE"
Cohesion: 0.18
Nodes (11): fetch_sbfull(), SetE, Action, Block, Cat, Choice, Info, SbFull (+3 more)

### Community 66 - "Dm"
Cohesion: 0.73
Nodes (6): ademux(), aopen(), Dm, M, W, vopen()

### Community 67 - "c_int"
Cohesion: 0.18
Nodes (12): glCompileShader(), glCreateShader(), glDrawArrays(), glGenBuffers(), glGetShaderInfoLog(), glGetShaderiv(), glGetUniformLocation(), glShaderSource() (+4 more)

### Community 68 - ".new"
Cohesion: 0.24
Nodes (11): eglChooseConfig(), eglCreateContext(), eglCreateWindowSurface(), eglDestroySurface(), eglGetDisplay(), eglInitialize(), eglMakeCurrent(), eglSwapInterval() (+3 more)

### Community 71 - ".glyph"
Cohesion: 0.29
Nodes (4): glGenerateMipmap(), glPixelStorei(), glTexSubImage2D(), Glyph

### Community 72 - "player"
Cohesion: 0.18
Nodes (18): Prompt jetons PO (bgutil), Prompt jetons PO (bgutil), bgutil-ytdlp-pot-provider, Jeton PO (Proof of Origin), Jeton PO (Proof of Origin), token(), agent(), cc_text() (+10 more)

### Community 74 - "cc_translated"
Cohesion: 0.32
Nodes (13): cc_translated(), mt_chunks(), mt_deepl(), mt_google(), mt_key(), mt_local(), mt_post(), mt_refresh() (+5 more)

### Community 77 - "Gl"
Cohesion: 0.10
Nodes (5): Gl, fetch_sheet(), png_tex(), skel_c(), wrap()

### Community 78 - ".get"
Cohesion: 0.19
Nodes (14): access_request(), access_status(), app_sig(), body_ok(), hex(), host_hdr(), login_saved(), login_with() (+6 more)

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

### Community 113 - "thumbs"
Cohesion: 0.22
Nodes (5): WARM_TX, Thumb, ThumbFail, thumbs(), TX

## Knowledge Gaps
- **101 isolated node(s):** `Act`, `Choice`, `Admin`, `Avatar`, `Cast` (+96 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 618 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **42 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Ev` connect `Démarrage et événements TV` to `Pont JNI Android`, `Rgba`, `ui_yt.rs`, `UI : miniatures et abonnements`, `St`, `thumbs`, `http`, `boot`, `Row`, `ultimate-smart-tube/src/cast.rs`?**
  _High betweenness centrality (0.069) - this node is a cross-community bridge._
- **Are the 8 inferred relationships involving `Ev` (e.g. with `Res` and `Chan`) actually correct?**
  _`Ev` has 8 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Act`, `Choice`, `Admin` to the rest of the system?**
  _101 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Icônes Material` be split into smaller, more focused modules?**
  _Cohesion score 0.020833333333333332 - nodes in this community are weakly interconnected._
- **Why does `St` connect `St` to `.draw_lib_page`, `Cfg`, `.sb_cfg`, `enc`, `Gl`, `.draw_reel`, `.push`, `.set_pref`, `.sbv`, `fetch_info`, `.key_settings`, `.key_play`?**
  _High betweenness centrality (0.062) - this node is a cross-community bridge._
- **Are the 61 inferred relationships involving `Cfg` (e.g. with `act()` and `admin_req()`) actually correct?**
  _`Cfg` has 61 INFERRED edges - model-reasoned connections that need verification._
- **Should `history.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.06523855890944498 - nodes in this community are weakly interconnected._