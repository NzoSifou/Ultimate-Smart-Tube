# Graph Report - ultimate-tube  (2026-12-25)

## Corpus Check
- 90 files · ~253,018 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 17 file(s) not represented in the graph (top: (none) 5, .conf 4, .xml 3)

## Summary
- 2583 nodes · 6271 edges · 107 communities (68 shown, 39 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 280 edges (avg confidence: 0.73)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `88d8215a`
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
- .key_lib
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
- ANativeWindow
- St
- c_uint
- A
- boot
- now_ns
- Runnable
- android.content.Intent
- .vo
- .push
- Src
- Ultimate Agent Tube : le serveur
- ffi.rs
- __init__.py
- android.view.SurfaceHolder
- Conn
- Acct
- Sh
- net.rs
- Mémoire ut-agent (modules)
- manifest.json
- yt.rs
- St
- .load
- SetE
- audio_t2
- c_int
- Override
- .glyph
- Player
- cc_translated
- Release v1.0.0.0 (29 nov.)
- android.text.TextWatcher
- Gl
- Mutex
- Stretch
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
- Fx
- async_setup_entry
- ultimate_smart_tube/manifest.json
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

## Communities (107 total, 39 thin omitted)

### Community 0 - "Icônes Material"
Cohesion: 0.02
Nodes (95): ACCOUNT_CIRCLE, ADD, ADD_COMMENT, ALBUM, ARROW_BACK, ARROW_UPWARD, ASPECT_RATIO, BACKSPACE (+87 more)

### Community 1 - "history.rs"
Cohesion: 0.07
Nodes (72): alive(), auth(), check(), civil_from_days(), clean(), cm_tokens(), CmTok, CMTOK (+64 more)

### Community 2 - "Démarrage et événements TV"
Cohesion: 0.03
Nodes (69): Ev, Admin, Avatar, Cast, CastCode, CcList, CcRefresh, CcText (+61 more)

### Community 3 - "Pont JNI Android"
Cohesion: 0.06
Nodes (47): LB, W, CUR, DYING, GEN, Java_fr_nzosifou_ultimatesmarttube_A_hw(), Java_fr_nzosifou_ultimatesmarttube_A_i(), Java_fr_nzosifou_ultimatesmarttube_A_k() (+39 more)

### Community 4 - "ui_yt.rs"
Cohesion: 0.03
Nodes (87): ACCESS_GEN, Adm, ARow, Act, Choice, B_AUDIO, B_CC, B_CHAN (+79 more)

### Community 6 - "Lecteur : horloge et pause"
Cohesion: 0.06
Nodes (40): ALAT, APTS0, ARATE, ASTREAM, CLOCK, CLOSING, CREATED, END_MS (+32 more)

### Community 7 - "UI : miniatures et abonnements"
Cohesion: 0.04
Nodes (56): MT_OFF, age(), BACK_EXITS, BOOT_GEN, CH, CW, Launcher, Thumb (+48 more)

### Community 8 - "controller.py"
Cohesion: 0.05
Nodes (27): fetch(), H, model(), records(), run(), clean(), ctx(), CV (+19 more)

### Community 9 - "api.rs"
Cohesion: 0.14
Nodes (30): token(), abuse_reasons(), API, AVATARS, channel(), channel_info(), clean(), comments() (+22 more)

### Community 10 - "gl.rs"
Cohesion: 0.10
Nodes (17): AT, CAT, eglChooseConfig(), eglCreateContext(), eglCreateWindowSurface(), eglDestroySurface(), eglGetDisplay(), eglInitialize() (+9 more)

### Community 11 - ".key_lib"
Cohesion: 0.09
Nodes (5): fetch_notif(), fetch_page(), hist_ctl(), menu_act(), post_comment()

### Community 12 - "handle"
Cohesion: 0.24
Nodes (19): acct_of(), chan(), changelog(), clean(), dev(), handle(), home(), main() (+11 more)

### Community 13 - "Appels Java (jv.rs)"
Cohesion: 0.14
Nodes (30): ao(), ap(), apos(), ar(), aw(), channels(), CLS, env() (+22 more)

### Community 14 - "St"
Cohesion: 0.07
Nodes (10): Anim, Glide, hms(), mix(), Playing, rail_y(), read_unlock(), sec_browse() (+2 more)

### Community 15 - ".draw_panel"
Cohesion: 0.16
Nodes (5): Chan, count(), fetch_channel(), grouped(), spinner()

### Community 16 - ".pref"
Cohesion: 0.08
Nodes (6): bar_rgba(), cat_range(), fold(), opt_label(), sbv_place(), set_cats()

### Community 17 - "admin.rs"
Cohesion: 0.08
Nodes (47): act(), ago(), CFG, cfg_all(), CFG_C, code(), devs_of(), email_of() (+39 more)

### Community 18 - "http"
Cohesion: 0.15
Nodes (15): prefetch_only(), call(), ensure_key(), http(), http_img(), http_post(), note_origin(), param() (+7 more)

### Community 19 - "access.rs"
Cohesion: 0.06
Nodes (57): admin_conn(), check_pass(), configured(), DB, DBM, decide(), DEFAULT_PASS, fail() (+49 more)

### Community 20 - "preload.rs"
Cohesion: 0.15
Nodes (14): background(), CAPS, DIR, fetch(), have(), MAX_VIDEOS, note_caps(), one() (+6 more)

### Community 21 - "acct.rs"
Cohesion: 0.14
Nodes (22): account_of(), api_get(), client(), Db, DB, DB_PATH, GUEST, login_start() (+14 more)

### Community 22 - "Cast côté serveur (Lounge)"
Cohesion: 0.06
Nodes (64): agent(), APP, audio_msgs(), BASE, bind_url(), CAPS, cc_msg(), code() (+56 more)

### Community 23 - "link.rs"
Cohesion: 0.11
Nodes (24): ALPHA, auth(), Code, CODES, complete_ff(), FF, ff_fail(), ff_poll() (+16 more)

### Community 24 - "Pipe"
Cohesion: 0.11
Nodes (20): Pipe, audio_t(), dl(), dl_from(), dl_pre(), dl_seg(), first_seq(), is_current() (+12 more)

### Community 25 - "Ipv4Addr"
Cohesion: 0.36
Nodes (7): addr4(), DCACHE, dns_a(), dns_q(), MDNS, query_a(), query_tls()

### Community 27 - ".get"
Cohesion: 0.19
Nodes (14): access_request(), access_status(), app_sig(), body_ok(), hex(), host_hdr(), login_saved(), login_with() (+6 more)

### Community 28 - "ultimate-smart-tube/src/cast.rs"
Cohesion: 0.11
Nodes (17): cast_name(), CFG, code(), DIAL, dial_conn(), dial_http(), enc(), local_ip() (+9 more)

### Community 29 - "feed.rs"
Cohesion: 0.16
Nodes (19): background(), every(), Feed, FEEDS, get(), is_short(), KEEP, kick() (+11 more)

### Community 30 - "dearrow.rs"
Cohesion: 0.05
Nodes (42): CACHE, fetch(), get(), apply(), Brand, brand(), CACHE, fetch() (+34 more)

### Community 31 - ".key_play"
Cohesion: 0.18
Nodes (3): fetch_cc(), fetch_reasons(), refresh_cc_list()

### Community 32 - "Config Serena"
Cohesion: 0.08
Nodes (25): activation_command, activation_command_timeout, added_modes, agent_interface, default_modes, encoding, excluded_apis, excluded_tools (+17 more)

### Community 33 - "Cfg"
Cohesion: 0.07
Nodes (57): Cfg, current_profile(), default_profile(), new_st(), pin_hash(), pin_ok(), previous_profile(), prof_cfg() (+49 more)

### Community 34 - "AMediaCodec"
Cohesion: 0.16
Nodes (23): AMediaCodec, AMediaCodec_configure(), AMediaCodec_createDecoderByType(), AMediaCodec_delete(), AMediaCodec_dequeueInputBuffer(), AMediaCodec_getInputBuffer(), AMediaCodec_getOutputFormat(), AMediaCodec_queueInputBuffer() (+15 more)

### Community 35 - "home.rs"
Cohesion: 0.12
Nodes (55): any_cont(), api_search(), browse(), CACHE, channel(), clean(), ctx(), enc() (+47 more)

### Community 36 - "Rgba"
Cohesion: 0.10
Nodes (17): Rgba, BG, BLACK, CARD, DIM, FOC, RED, TXT (+9 more)

### Community 37 - "CI image Firefox"
Cohesion: 0.09
Nodes (22): runs-on, steps, jobs, build, name, on, push, workflow_dispatch (+14 more)

### Community 38 - "ANativeWindow"
Cohesion: 0.15
Nodes (20): AImageReader, AImageReader_delete(), AImageReader_getWindow(), AImageReader_newWithUsage(), AMediaCodec_setOutputSurface(), AMediaCodec_stop(), ANativeWindow, ANativeWindow_acquire() (+12 more)

### Community 39 - "St"
Cohesion: 0.06
Nodes (5): act(), fetch_comments(), sb_cfg_in(), sb_label(), St

### Community 40 - "c_uint"
Cohesion: 0.18
Nodes (18): glActiveTexture(), glAttachShader(), glBindBuffer(), glBindTexture(), glBlendFunc(), glBufferData(), glClear(), glClearColor() (+10 more)

### Community 42 - "boot"
Cohesion: 0.14
Nodes (14): boot(), bsend(), check_update(), Home, HomeErr, HomeMore, HomeNudge, Login (+6 more)

### Community 43 - "now_ns"
Cohesion: 0.20
Nodes (16): AMediaCodec_releaseOutputBufferAtTime(), now_ns(), play_pause(), play_pos_ms(), clock_running(), clock_set(), freeze_clock(), media_now() (+8 more)

### Community 44 - "Runnable"
Cohesion: 0.12
Nodes (6): Runnable, Runnable, Runnable, Runnable, Runnable, Runnable

### Community 45 - "android.content.Intent"
Cohesion: 0.12
Nodes (4): Runnable, android.content.BroadcastReceiver, S, Boot

### Community 48 - ".push"
Cohesion: 0.11
Nodes (8): js(), mix_seed(), note_mix_seed(), parse_subs_page(), Pin, prefs_of(), sbv_in(), sync_body()

### Community 49 - "Src"
Cohesion: 0.13
Nodes (15): Src, Bx, Bx<'a>, esds_asc(), hdr(), Mp4, u32be(), u64be() (+7 more)

### Community 50 - "Ultimate Agent Tube : le serveur"
Cohesion: 0.20
Nodes (11): bgutil-ytdlp-pot-provider, Ultimate Tube (README racine), Ultimate Agent Tube : le serveur, API /v1 texte (play, home, login, cast, app…), data/server.txt réglages (pot_url, ha_url…), PAGE, Page télécommande (/v1/tele/*), Ultimate Firefox Tube (+3 more)

### Community 51 - "ffi.rs"
Cohesion: 0.16
Nodes (32): AAudio_createStreamBuilder(), AAudioStream, AAudioStream_close(), AAudioStream_getBufferCapacityInFrames(), AAudioStream_getFramesRead(), AAudioStream_getFramesWritten(), AAudioStream_getTimestamp(), AAudioStream_getXRunCount() (+24 more)

### Community 54 - "Conn"
Cohesion: 0.33
Nodes (3): Conn, pool_put(), pool_take()

### Community 55 - "Acct"
Cohesion: 0.33
Nodes (11): accounts(), Acct, avatar(), account_ids(), call(), get(), history_tv(), menu_do() (+3 more)

### Community 56 - "Sh"
Cohesion: 0.29
Nodes (7): Blk, DL_BYTES, KEEP_ID, range(), Sh, strip_range(), worker()

### Community 57 - "net.rs"
Cohesion: 0.08
Nodes (20): AKEY, ALIAS, BASE, CFG, DA, DNS, IP_CHANGED, ORIGIN (+12 more)

### Community 59 - "Mémoire ut-agent (modules)"
Cohesion: 0.22
Nodes (10): Mémoire ut-agent (modules), Conventions de code, Carte du dépôt (mem:core), Maintenance des mémoires Serena, Mémoire smart-tube (modules), Cache avatars sans limite (gel mémoire), Commandes suggérées (build.sh, cargo check), Ne pas pousser Cargo.lock racine (+2 more)

### Community 60 - "manifest.json"
Cohesion: 0.17
Nodes (11): background, scripts, browser_specific_settings, gecko, content_scripts, description, id, manifest_version (+3 more)

### Community 61 - "yt.rs"
Cohesion: 0.10
Nodes (37): agent(), cc_list(), cc_text(), cc_translated(), far_ok(), is_short(), MT_DIR, mt_file() (+29 more)

### Community 63 - "St"
Cohesion: 0.17
Nodes (9): cfg(), connect_srv(), mdns(), open_srv(), Rw, St, P, T (+1 more)

### Community 64 - ".load"
Cohesion: 0.11
Nodes (7): access_flow(), Info, empty_text(), fetch_info(), remote_dirty(), SrvEd, tv_model()

### Community 65 - "SetE"
Cohesion: 0.10
Nodes (20): fetch_hsearch(), fetch_sbfull(), fetch_search(), fetch_suggest(), norm_q(), q2(), scope_api(), scope_local() (+12 more)

### Community 66 - "audio_t2"
Cohesion: 0.50
Nodes (8): ademux(), aopen(), apply_gain(), audio_t2(), Dm, M, W, vopen()

### Community 67 - "c_int"
Cohesion: 0.17
Nodes (12): glCompileShader(), glCreateShader(), glDeleteTextures(), glGenBuffers(), glGetShaderInfoLog(), glGetShaderiv(), glGetUniformLocation(), glShaderSource() (+4 more)

### Community 71 - ".glyph"
Cohesion: 0.18
Nodes (4): glGenerateMipmap(), glPixelStorei(), glTexSubImage2D(), Glyph

### Community 72 - "Player"
Cohesion: 0.17
Nodes (19): Prompt jetons PO (bgutil), Prompt jetons PO (bgutil), bgutil-ytdlp-pot-provider, Jeton PO (Proof of Origin), Jeton PO (Proof of Origin), token(), local(), atracks() (+11 more)

### Community 74 - "cc_translated"
Cohesion: 0.62
Nodes (7): mt_chunks(), mt_deepl(), mt_google(), mt_post(), MtErr, Off, Other

### Community 77 - "Gl"
Cohesion: 0.06
Nodes (14): Gl, Item, cover_k(), fetch_sheet(), ink(), local_hm(), LPage, png_tex() (+6 more)

### Community 78 - "Mutex"
Cohesion: 0.14
Nodes (14): NEWCH, NUDGE, SCOPED, TV_VER, TVTRACK, FAILS, FF_CANCELLED, FF_VIEW (+6 more)

### Community 83 - "Ultimate Smart Tube logo (gradient U with play button)"
Cohesion: 0.67
Nodes (4): Ultimate Smart Tube logo (gradient U with play button), Ultimate Smart Tube full logo (U mark + white wordmark), Android TV launcher banner (logo + Ultimate Smart Tube text), App launcher icon (U play logo)

### Community 84 - "build.sh"
Cohesion: 0.50
Nodes (3): PATH, build.sh script, UT_VN

### Community 103 - "Hub"
Cohesion: 0.23
Nodes (3): async_setup_entry(), async_unload_entry(), Hub

### Community 110 - "ultimate_smart_tube/manifest.json"
Cohesion: 0.22
Nodes (8): codeowners, config_flow, documentation, domain, iot_class, name, requirements, version

## Knowledge Gaps
- **101 isolated node(s):** `Admin`, `Avatar`, `Cast`, `CastCode`, `CcList` (+96 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 617 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **39 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Ev` connect `Démarrage et événements TV` to `Cfg`, `Pont JNI Android`, `Rgba`, `ui_yt.rs`, `UI : miniatures et abonnements`, `boot`, `Gl`, `Mutex`, `.draw_panel`, `http`, `ultimate-smart-tube/src/cast.rs`?**
  _High betweenness centrality (0.071) - this node is a cross-community bridge._
- **Are the 8 inferred relationships involving `Ev` (e.g. with `Res` and `Chan`) actually correct?**
  _`Ev` has 8 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Admin`, `Avatar`, `Cast` to the rest of the system?**
  _101 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Icônes Material` be split into smaller, more focused modules?**
  _Cohesion score 0.020833333333333332 - nodes in this community are weakly interconnected._
- **Why does `Gl` connect `Gl` to `.load`, `c_int`, `Rgba`, `ui_yt.rs`, `.glyph`, `c_uint`, `UI : miniatures et abonnements`, `gl.rs`, `St`, `St`, `.draw_panel`, `.draw_picker`, `.pref`, `.push`, `.quad2`, `.key_play`?**
  _High betweenness centrality (0.062) - this node is a cross-community bridge._
- **Are the 61 inferred relationships involving `Cfg` (e.g. with `act()` and `admin_req()`) actually correct?**
  _`Cfg` has 61 INFERRED edges - model-reasoned connections that need verification._
- **Should `history.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.06523855890944498 - nodes in this community are weakly interconnected._