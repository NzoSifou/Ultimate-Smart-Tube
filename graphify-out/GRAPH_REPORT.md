# Graph Report - ultimate-tube  (2026-12-30)

## Corpus Check
- 92 files · ~263,316 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 17 file(s) not represented in the graph (top: (none) 5, .conf 4, .xml 3)

## Summary
- 2663 nodes · 6499 edges · 105 communities (67 shown, 38 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 288 edges (avg confidence: 0.71)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `7dec173e`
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
- Mutex
- St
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
- .key_sheet
- Config Serena
- Cfg
- ANativeWindow
- home.rs
- Rgba
- CI image Firefox
- dearrow.rs
- Paint
- Mp4
- A
- .key_lib
- AMediaCodec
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
- .paint
- Acct
- sponsor.rs
- net.rs
- Mémoire ut-agent (modules)
- manifest.json
- yt.rs
- St
- .draw_lib_page
- AtomicBool
- BarRow
- Override
- player
- Release v1.0.0.0 (29 nov.)
- android.text.TextWatcher
- Gl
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
- lyrics.rs
- async_setup_entry
- pick
- ultimate_smart_tube/manifest.json
- thumbs
- video_node

## God Nodes (most connected - your core abstractions)
1. `St` - 285 edges
2. `Gl` - 151 edges
3. `Ev` - 96 edges
4. `Cfg` - 84 edges
5. `Rgba` - 79 edges
6. `St` - 76 edges
7. `A` - 60 edges
8. `A_FAIRE : ce qui est prévu` - 59 edges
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
- `Page noVNC Connexion Google` --shares_data_with--> `PAGE`  [INFERRED]
  ultimate-firefox/ut.html → ultimate-agent-tube/src/link.rs

## Import Cycles
- 2-file cycle: `ultimate-smart-tube/src/ui.rs -> ultimate-smart-tube/src/ui_yt.rs -> ultimate-smart-tube/src/ui.rs`

## Hyperedges (group relationships)
- **Problèmes bloqués par le jeton PO** — a_faire_erreurs_403, a_faire_historique_youtube, a_faire_jeton_po, a_faire_problemes_connus [EXTRACTED 1.00]
- **API externes communautaires** — a_faire_sponsorblock, a_faire_dearrow, a_faire_ryd, a_faire_paroles [INFERRED 0.85]

## Communities (105 total, 38 thin omitted)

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
Nodes (41): LB, W, CUR, DYING, GEN, Java_fr_nzosifou_ultimatesmarttube_A_hw(), Java_fr_nzosifou_ultimatesmarttube_A_i(), Java_fr_nzosifou_ultimatesmarttube_A_k() (+33 more)

### Community 4 - "ui_yt.rs"
Cohesion: 0.02
Nodes (117): ACCESS_GEN, argb(), B_AUDIO, B_CC, B_CHAN, B_COMM, B_DESC, B_DISLIKE (+109 more)

### Community 6 - "Lecteur : horloge et pause"
Cohesion: 0.04
Nodes (52): OK_AT, PAUSED_AT, T0, ALAT, APTS0, ARATE, ASTREAM, Blk (+44 more)

### Community 7 - "UI : miniatures et abonnements"
Cohesion: 0.05
Nodes (53): age(), BACK_EXITS, BOOT_GEN, CH, CW, Launcher, FRAME, GAP (+45 more)

### Community 8 - "controller.py"
Cohesion: 0.05
Nodes (27): fetch(), H, model(), records(), run(), clean(), ctx(), CV (+19 more)

### Community 9 - "api.rs"
Cohesion: 0.15
Nodes (31): api_get(), token(), abuse_reasons(), API, AVATARS, channel(), channel_info(), clean() (+23 more)

### Community 10 - "gl.rs"
Cohesion: 0.05
Nodes (52): AT, CAT, eglChooseConfig(), eglCreateContext(), eglCreateWindowSurface(), eglDestroySurface(), eglGetDisplay(), eglInitialize() (+44 more)

### Community 11 - "St"
Cohesion: 0.04
Nodes (13): act(), date_str(), fetch_sheet(), fold(), local_md(), mix_seed(), parse_subs_page(), sb_label() (+5 more)

### Community 12 - "handle"
Cohesion: 0.24
Nodes (19): acct_of(), chan(), changelog(), clean(), dev(), handle(), home(), main() (+11 more)

### Community 13 - "Appels Java (jv.rs)"
Cohesion: 0.14
Nodes (30): ao(), ap(), apos(), ar(), aw(), channels(), CLS, env() (+22 more)

### Community 14 - "St"
Cohesion: 0.09
Nodes (8): Refetched, Resolved, Glide, hms(), Playing, St, Cmt, Es

### Community 15 - "Mutex"
Cohesion: 0.10
Nodes (19): NEWCH, NUDGE, SCOPED, TV_VER, TVTRACK, FF_VIEW, CHECKED, THUMBS (+11 more)

### Community 17 - "admin.rs"
Cohesion: 0.09
Nodes (44): act(), ago(), CFG, cfg_all(), CFG_C, code(), devs_of(), email_of() (+36 more)

### Community 18 - "http"
Cohesion: 0.33
Nodes (5): prefetch_only(), prepare(), Res, unix_s(), Prev

### Community 19 - "access.rs"
Cohesion: 0.06
Nodes (57): admin_conn(), check_pass(), configured(), DB, DBM, decide(), DEFAULT_PASS, fail() (+49 more)

### Community 20 - "preload.rs"
Cohesion: 0.15
Nodes (14): background(), CAPS, DIR, fetch(), have(), MAX_VIDEOS, note_caps(), one() (+6 more)

### Community 21 - "acct.rs"
Cohesion: 0.15
Nodes (21): account_of(), client(), Db, DB, DB_PATH, GUEST, login_start(), login_status() (+13 more)

### Community 22 - "Cast côté serveur (Lounge)"
Cohesion: 0.06
Nodes (64): agent(), APP, audio_msgs(), BASE, bind_url(), CAPS, cc_msg(), code() (+56 more)

### Community 23 - "link.rs"
Cohesion: 0.09
Nodes (27): ALPHA, auth(), Code, CODES, complete_ff(), FAILS, FF, FF_CANCELLED (+19 more)

### Community 24 - "Pipe"
Cohesion: 0.10
Nodes (22): Pipe, apply_gain(), audio_t(), audio_t2(), dl(), dl_from(), dl_pre(), dl_seg() (+14 more)

### Community 25 - "Ipv4Addr"
Cohesion: 0.17
Nodes (14): addr4(), cfg(), CFG, connect_srv(), DCACHE, dns_a(), dns_q(), MDNS (+6 more)

### Community 27 - ".key_settings"
Cohesion: 0.07
Nodes (21): access_flow(), admin_req(), cat_range(), fetch_admin(), fetch_sbfull(), opt_label(), set_cats(), SetE (+13 more)

### Community 28 - "ultimate-smart-tube/src/cast.rs"
Cohesion: 0.11
Nodes (17): cast_name(), CFG, code(), DIAL, dial_conn(), dial_http(), enc(), local_ip() (+9 more)

### Community 29 - "feed.rs"
Cohesion: 0.14
Nodes (20): get_u64(), background(), every(), Feed, FEEDS, get(), is_short(), KEEP (+12 more)

### Community 30 - "dearrow.rs"
Cohesion: 0.12
Nodes (10): CACHE, fetch(), get(), CACHE, clean(), get(), text(), UA (+2 more)

### Community 31 - ".key_sheet"
Cohesion: 0.18
Nodes (6): cc_list_req(), fetch_cc(), fetch_cc_list(), fetch_pls(), fetch_reasons(), refresh_cc_list()

### Community 32 - "Config Serena"
Cohesion: 0.08
Nodes (25): activation_command, activation_command_timeout, added_modes, agent_interface, default_modes, encoding, excluded_apis, excluded_tools (+17 more)

### Community 33 - "Cfg"
Cohesion: 0.23
Nodes (19): Cfg, current_profile(), default_profile(), new_st(), pin_hash(), pin_ok(), previous_profile(), prof_cfg() (+11 more)

### Community 34 - "ANativeWindow"
Cohesion: 0.19
Nodes (16): AImageReader, AImageReader_delete(), AImageReader_getWindow(), AImageReader_newWithUsage(), AMediaCodec_setOutputSurface(), ANativeWindow, ANativeWindow_acquire(), ANativeWindow_fromSurface() (+8 more)

### Community 35 - "home.rs"
Cohesion: 0.12
Nodes (53): any_cont(), api_search(), browse(), CACHE, channel(), clean(), ctx(), enc() (+45 more)

### Community 36 - "Rgba"
Cohesion: 0.09
Nodes (29): Rgba, to_hsv(), BG, BLACK, CARD, DIM, FOC, Look (+21 more)

### Community 37 - "CI image Firefox"
Cohesion: 0.09
Nodes (22): runs-on, steps, jobs, build, name, on, push, workflow_dispatch (+14 more)

### Community 38 - "dearrow.rs"
Cohesion: 0.16
Nodes (15): apply(), Brand, brand(), CACHE, fetch(), fetch_limited(), FLIGHT, lookup() (+7 more)

### Community 39 - "Paint"
Cohesion: 0.16
Nodes (10): even_lims(), GRAD_PRESETS, hex(), hsv(), Paint, Lin, Sides, Solid (+2 more)

### Community 40 - "Mp4"
Cohesion: 0.26
Nodes (8): Bx, Bx<'a>, esds_asc(), hdr(), Mp4, u32be(), u64be(), Frame

### Community 42 - ".key_lib"
Cohesion: 0.08
Nodes (11): fetch_hsearch(), fetch_notif(), fetch_page(), fetch_subtab(), norm_q(), note_mix_seed(), parse_row_toks(), scope_api() (+3 more)

### Community 43 - "AMediaCodec"
Cohesion: 0.17
Nodes (22): AMediaCodec, AMediaCodec_configure(), AMediaCodec_createDecoderByType(), AMediaCodec_delete(), AMediaCodec_dequeueInputBuffer(), AMediaCodec_getInputBuffer(), AMediaCodec_getOutputFormat(), AMediaCodec_queueInputBuffer() (+14 more)

### Community 44 - "Runnable"
Cohesion: 0.12
Nodes (6): Runnable, Runnable, Runnable, Runnable, Runnable, Runnable

### Community 45 - "android.content.Intent"
Cohesion: 0.12
Nodes (4): Runnable, android.content.BroadcastReceiver, S, Boot

### Community 47 - ".rows"
Cohesion: 0.15
Nodes (4): Anim, mix(), rail_y(), sec_browse()

### Community 48 - ".push"
Cohesion: 0.12
Nodes (7): fetch_skip(), grouped(), js(), Pin, prefs_of(), remote_dirty(), sb_cfg_in()

### Community 49 - "Src"
Cohesion: 0.20
Nodes (13): Src, ademux(), aopen(), Dm, M, W, vopen(), flt() (+5 more)

### Community 50 - "Ultimate Agent Tube : le serveur"
Cohesion: 0.20
Nodes (11): bgutil-ytdlp-pot-provider, Ultimate Tube (README racine), Ultimate Agent Tube : le serveur, API /v1 texte (play, home, login, cast, app…), data/server.txt réglages (pot_url, ha_url…), PAGE, Page télécommande (/v1/tele/*), Ultimate Firefox Tube (+3 more)

### Community 51 - "ffi.rs"
Cohesion: 0.11
Nodes (48): AAudio_createStreamBuilder(), AAudioStream, AAudioStream_close(), AAudioStream_getBufferCapacityInFrames(), AAudioStream_getFramesRead(), AAudioStream_getFramesWritten(), AAudioStream_getTimestamp(), AAudioStream_getXRunCount() (+40 more)

### Community 54 - ".paint"
Cohesion: 0.18
Nodes (10): legacy_rgba(), paint_def(), PRow, Angle, Cols, Kind, Presets, Sides (+2 more)

### Community 55 - "Acct"
Cohesion: 0.26
Nodes (14): accounts(), Acct, avatar(), warm_loop(), account_ids(), call(), get(), history_tv() (+6 more)

### Community 56 - "sponsor.rs"
Cohesion: 0.35
Nodes (9): ACTS, CACHE, cached(), CATS, chapters(), full_many(), Info, info() (+1 more)

### Community 57 - "net.rs"
Cohesion: 0.08
Nodes (31): access_request(), access_status(), app_sig(), body_ok(), call(), DA, DNS, ensure_key() (+23 more)

### Community 59 - "Mémoire ut-agent (modules)"
Cohesion: 0.22
Nodes (10): Mémoire ut-agent (modules), Conventions de code, Carte du dépôt (mem:core), Maintenance des mémoires Serena, Mémoire smart-tube (modules), Cache avatars sans limite (gel mémoire), Commandes suggérées (build.sh, cargo check), Ne pas pousser Cargo.lock racine (+2 more)

### Community 60 - "manifest.json"
Cohesion: 0.17
Nodes (11): background, scripts, browser_specific_settings, gecko, content_scripts, description, id, manifest_version (+3 more)

### Community 61 - "yt.rs"
Cohesion: 0.10
Nodes (41): agent(), cc_list(), cc_text(), cc_translated(), far_ok(), is_short(), mt_chunks(), mt_deepl() (+33 more)

### Community 63 - "St"
Cohesion: 0.15
Nodes (7): Conn, POOL, pool_put(), pool_take(), Rw, St, T

### Community 64 - ".draw_lib_page"
Cohesion: 0.11
Nodes (13): Adm, ARow, Act, Choice, Info, empty_text(), fetch_info(), local_hm() (+5 more)

### Community 65 - "AtomicBool"
Cohesion: 0.33
Nodes (5): MT_LOCAL, MT_OK, SUSPECT, IP_CHANGED, REVOKED

### Community 66 - "BarRow"
Cohesion: 0.40
Nodes (5): BarRow, Mode, Paint, Reset, Span

### Community 72 - "player"
Cohesion: 0.20
Nodes (15): Prompt jetons PO (bgutil), Prompt jetons PO (bgutil), bgutil-ytdlp-pot-provider, Jeton PO (Proof of Origin), Jeton PO (Proof of Origin), get(), base(), token() (+7 more)

### Community 77 - "Gl"
Cohesion: 0.06
Nodes (11): Gl, lerp(), cover_k(), day_month(), fetch_img_sized(), ink(), pin_key_pos(), png_tex() (+3 more)

### Community 83 - "Ultimate Smart Tube logo (gradient U with play button)"
Cohesion: 0.67
Nodes (4): Ultimate Smart Tube logo (gradient U with play button), Ultimate Smart Tube full logo (U mark + white wordmark), Android TV launcher banner (logo + Ultimate Smart Tube text), App launcher icon (U play logo)

### Community 84 - "build.sh"
Cohesion: 0.50
Nodes (3): PATH, build.sh script, UT_VN

### Community 103 - "Hub"
Cohesion: 0.23
Nodes (3): async_setup_entry(), async_unload_entry(), Hub

### Community 107 - "lyrics.rs"
Cohesion: 0.43
Nodes (6): CACHE, find(), LYRICS, musical(), query(), warm()

### Community 109 - "pick"
Cohesion: 0.39
Nodes (8): local(), Caps, fam(), fits(), Fmt, pick(), qual(), quals()

### Community 110 - "ultimate_smart_tube/manifest.json"
Cohesion: 0.22
Nodes (8): codeowners, config_flow, documentation, domain, iot_class, name, requirements, version

### Community 113 - "thumbs"
Cohesion: 0.22
Nodes (5): WARM_TX, Thumb, ThumbFail, thumbs(), TX

## Knowledge Gaps
- **113 isolated node(s):** `Lin`, `Revoked`, `Surf`, `Gone`, `Key` (+108 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 642 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **38 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Gl` connect `Gl` to `.draw_lib_page`, `Cfg`, `Rgba`, `ui_yt.rs`, `UI : miniatures et abonnements`, `Paint`, `gl.rs`, `St`, `St`, `.rows`, `St`, `thumbs`, `.push`, `ffi.rs`, `.quad2`, `.key_settings`?**
  _High betweenness centrality (0.089) - this node is a cross-community bridge._
- **Are the 8 inferred relationships involving `Ev` (e.g. with `Res` and `Chan`) actually correct?**
  _`Ev` has 8 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Lin`, `Revoked`, `Surf` to the rest of the system?**
  _113 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Icônes Material` be split into smaller, more focused modules?**
  _Cohesion score 0.020833333333333332 - nodes in this community are weakly interconnected._
- **Why does `St` connect `St` to `.draw_lib_page`, `ui_yt.rs`, `.key_lib`, `Gl`, `.push`, `.key_settings`, `.key_sheet`?**
  _High betweenness centrality (0.070) - this node is a cross-community bridge._
- **Are the 61 inferred relationships involving `Cfg` (e.g. with `act()` and `admin_req()`) actually correct?**
  _`Cfg` has 61 INFERRED edges - model-reasoned connections that need verification._
- **Should `history.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.06523855890944498 - nodes in this community are weakly interconnected._