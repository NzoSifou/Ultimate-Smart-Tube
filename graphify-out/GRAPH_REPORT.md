# Graph Report - ultimate-tube  (2026-12-16)

## Corpus Check
- 90 files · ~252,365 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 17 file(s) not represented in the graph (top: (none) 5, .conf 4, .xml 3)

## Summary
- 2583 nodes · 6261 edges · 106 communities (66 shown, 40 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 282 edges (avg confidence: 0.72)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `22b53c9f`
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
- .push
- handle
- Appels Java (jv.rs)
- St
- .key_play
- .pref
- admin.rs
- now_ns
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
- codec
- St
- ANativeWindow
- A
- enc
- Res
- Runnable
- android.content.Intent
- .vo
- Anim
- .push
- Src
- .slist
- ffi.rs
- __init__.py
- android.view.SurfaceHolder
- Conn
- Row
- .draw_rail_in
- net.rs
- Mutex
- manifest.json
- yt.rs
- St
- fetch_info
- SetE
- pull_prefs
- .sb_cfg
- Override
- Mémoire ut-agent (modules)
- cc_translated
- Release v1.0.0.0 (29 nov.)
- android.text.TextWatcher
- Gl
- Stretch
- check_now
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
- Hub
- .vr
- async_setup_entry
- Player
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
- `Prompt jetons PO (bgutil)` --references--> `Player`  [EXTRACTED]
  PROMPT_PO_TOKEN.md → ultimate-agent-tube/src/yt.rs
- `Prompt jetons PO (bgutil)` --references--> `Player`  [EXTRACTED]
  PROMPT_PO_TOKEN_CODEX.md → ultimate-agent-tube/src/yt.rs
- `Prompt jetons PO (bgutil)` --references--> `get()`  [EXTRACTED]
  PROMPT_PO_TOKEN.md → ultimate-agent-tube/src/admin.rs
- `Prompt jetons PO (bgutil)` --references--> `get()`  [EXTRACTED]
  PROMPT_PO_TOKEN_CODEX.md → ultimate-agent-tube/src/admin.rs
- `Prompt jetons PO (bgutil)` --references--> `forget()`  [EXTRACTED]
  PROMPT_PO_TOKEN.md → ultimate-agent-tube/src/yt.rs

## Import Cycles
- 2-file cycle: `ultimate-smart-tube/src/ui.rs -> ultimate-smart-tube/src/ui_yt.rs -> ultimate-smart-tube/src/ui.rs`

## Hyperedges (group relationships)
- **Problèmes bloqués par le jeton PO** — a_faire_erreurs_403, a_faire_historique_youtube, a_faire_jeton_po, a_faire_problemes_connus [EXTRACTED 1.00]
- **API externes communautaires** — a_faire_sponsorblock, a_faire_dearrow, a_faire_ryd, a_faire_paroles [INFERRED 0.85]

## Communities (106 total, 40 thin omitted)

### Community 0 - "Icônes Material"
Cohesion: 0.02
Nodes (95): ACCOUNT_CIRCLE, ADD, ADD_COMMENT, ALBUM, ARROW_BACK, ARROW_UPWARD, ASPECT_RATIO, BACKSPACE (+87 more)

### Community 1 - "history.rs"
Cohesion: 0.06
Nodes (79): Prompt jetons PO (bgutil), Prompt jetons PO (bgutil), bgutil-ytdlp-pot-provider, Jeton PO (Proof of Origin), Jeton PO (Proof of Origin), account_of(), alive(), auth() (+71 more)

### Community 2 - "Démarrage et événements TV"
Cohesion: 0.03
Nodes (83): boot(), bsend(), check_update(), Ev, Admin, Avatar, Cast, CastCode (+75 more)

### Community 3 - "Pont JNI Android"
Cohesion: 0.06
Nodes (48): CUR, DYING, GEN, Java_fr_nzosifou_ultimatesmarttube_A_hw(), Java_fr_nzosifou_ultimatesmarttube_A_i(), Java_fr_nzosifou_ultimatesmarttube_A_k(), Java_fr_nzosifou_ultimatesmarttube_A_kd(), Java_fr_nzosifou_ultimatesmarttube_A_ks() (+40 more)

### Community 4 - "ui_yt.rs"
Cohesion: 0.03
Nodes (68): ACCESS_GEN, B_AUDIO, B_CC, B_CHAN, B_COMM, B_DESC, B_DISLIKE, B_LIKE (+60 more)

### Community 6 - "Lecteur : horloge et pause"
Cohesion: 0.05
Nodes (51): play_pause(), play_pos_ms(), ALAT, APTS0, ARATE, ASTREAM, audio_t(), CLOCK (+43 more)

### Community 7 - "UI : miniatures et abonnements"
Cohesion: 0.04
Nodes (45): age(), BACK_EXITS, BOOT_GEN, CH, CW, Thumb, ThumbFail, FRAME (+37 more)

### Community 8 - "controller.py"
Cohesion: 0.05
Nodes (27): fetch(), H, model(), records(), run(), clean(), ctx(), CV (+19 more)

### Community 9 - "api.rs"
Cohesion: 0.15
Nodes (31): api_get(), token(), abuse_reasons(), API, AVATARS, channel(), channel_info(), clean() (+23 more)

### Community 10 - "gl.rs"
Cohesion: 0.05
Nodes (52): AT, CAT, eglChooseConfig(), eglCreateContext(), eglCreateWindowSurface(), eglDestroySurface(), eglGetDisplay(), eglInitialize() (+44 more)

### Community 11 - ".push"
Cohesion: 0.08
Nodes (13): Item, Chan, count(), fetch_channel(), grouped(), LPage, row_icon(), scope_label() (+5 more)

### Community 12 - "handle"
Cohesion: 0.26
Nodes (17): acct_of(), chan(), changelog(), clean(), dev(), handle(), home(), main() (+9 more)

### Community 13 - "Appels Java (jv.rs)"
Cohesion: 0.13
Nodes (30): ao(), ap(), apos(), ar(), aw(), channels(), CLS, env() (+22 more)

### Community 14 - "St"
Cohesion: 0.10
Nodes (6): key_near(), Glide, hms(), read_unlock(), run(), St

### Community 16 - ".pref"
Cohesion: 0.06
Nodes (5): cat_range(), fold(), parse_subs_page(), sbv_place(), set_cats()

### Community 17 - "admin.rs"
Cohesion: 0.08
Nodes (47): act(), ago(), CFG, cfg_all(), CFG_C, code(), devs_of(), email_of() (+39 more)

### Community 18 - "now_ns"
Cohesion: 0.20
Nodes (13): ms(), now_ns(), prefetch_only(), prepare(), Blk, get_range(), pre_create(), prefetch() (+5 more)

### Community 19 - "access.rs"
Cohesion: 0.06
Nodes (57): admin_conn(), check_pass(), configured(), DB, DBM, decide(), DEFAULT_PASS, fail() (+49 more)

### Community 20 - "preload.rs"
Cohesion: 0.15
Nodes (14): background(), CAPS, DIR, fetch(), have(), MAX_VIDEOS, note_caps(), one() (+6 more)

### Community 21 - "acct.rs"
Cohesion: 0.15
Nodes (20): client(), Db, DB, DB_PATH, GUEST, login_start(), login_status(), logout() (+12 more)

### Community 22 - "Cast côté serveur (Lounge)"
Cohesion: 0.06
Nodes (64): agent(), APP, audio_msgs(), BASE, bind_url(), CAPS, cc_msg(), code() (+56 more)

### Community 23 - "link.rs"
Cohesion: 0.05
Nodes (48): bgutil-ytdlp-pot-provider, Ultimate Tube (README racine), Ultimate Agent Tube : le serveur, API /v1 texte (play, home, login, cast, app…), data/server.txt réglages (pot_url, ha_url…), NEWCH, NUDGE, SCOPED (+40 more)

### Community 24 - "Pipe"
Cohesion: 0.10
Nodes (15): LB, Pipe, W, dl(), dl_from(), dl_pre(), dl_seg(), first_seq() (+7 more)

### Community 25 - "Ipv4Addr"
Cohesion: 0.36
Nodes (7): addr4(), DCACHE, dns_a(), dns_q(), MDNS, query_a(), query_tls()

### Community 27 - ".get"
Cohesion: 0.13
Nodes (24): access_request(), access_status(), app_sig(), body_ok(), call(), ensure_key(), hex(), host_hdr() (+16 more)

### Community 28 - "ultimate-smart-tube/src/cast.rs"
Cohesion: 0.11
Nodes (17): cast_name(), CFG, code(), DIAL, dial_conn(), dial_http(), enc(), local_ip() (+9 more)

### Community 29 - "feed.rs"
Cohesion: 0.14
Nodes (20): accounts(), background(), every(), Feed, FEEDS, get(), is_short(), KEEP (+12 more)

### Community 30 - "dearrow.rs"
Cohesion: 0.05
Nodes (41): CACHE, fetch(), get(), apply(), Brand, brand(), CACHE, fetch() (+33 more)

### Community 31 - ".key_play"
Cohesion: 0.18
Nodes (3): fetch_cc(), fetch_reasons(), refresh_cc_list()

### Community 32 - "Config Serena"
Cohesion: 0.08
Nodes (25): activation_command, activation_command_timeout, added_modes, agent_interface, default_modes, encoding, excluded_apis, excluded_tools (+17 more)

### Community 33 - "Cfg"
Cohesion: 0.08
Nodes (45): Cfg, current_profile(), default_profile(), new_st(), pin_hash(), pin_ok(), previous_profile(), prof_cfg() (+37 more)

### Community 34 - "AMediaCodec"
Cohesion: 0.16
Nodes (24): AMediaCodec, AMediaCodec_delete(), AMediaCodec_dequeueInputBuffer(), AMediaCodec_getInputBuffer(), AMediaCodec_queueInputBuffer(), AMediaCodec_setOutputSurface(), AMediaCodec_start(), AMediaCodec_stop() (+16 more)

### Community 35 - "home.rs"
Cohesion: 0.11
Nodes (65): Acct, avatar(), account_ids(), any_cont(), api_search(), browse(), CACHE, call() (+57 more)

### Community 36 - "Rgba"
Cohesion: 0.09
Nodes (18): pm(), Rgba, BG, BLACK, CARD, DIM, FOC, RED (+10 more)

### Community 37 - "CI image Firefox"
Cohesion: 0.09
Nodes (22): runs-on, steps, jobs, build, name, on, push, workflow_dispatch (+14 more)

### Community 38 - "codec"
Cohesion: 0.32
Nodes (11): AMediaCodec_configure(), AMediaCodec_createDecoderByType(), AMediaFormat, AMediaFormat_delete(), AMediaFormat_new(), AMediaFormat_setBuffer(), AMediaFormat_setInt32(), AMediaFormat_setInt64() (+3 more)

### Community 39 - "St"
Cohesion: 0.07
Nodes (5): fetch_notif(), fetch_page(), mix_seed(), note_mix_seed(), St

### Community 40 - "ANativeWindow"
Cohesion: 0.31
Nodes (9): AImageReader, AImageReader_delete(), AImageReader_getWindow(), AImageReader_newWithUsage(), ANativeWindow, ANativeWindow_acquire(), ANativeWindow_release(), dummy_win() (+1 more)

### Community 42 - "enc"
Cohesion: 0.14
Nodes (14): argb(), chat_start(), comment_act(), enc(), fetch_hist_more(), fetch_hsearch_more(), fetch_img_sized(), fetch_page_more() (+6 more)

### Community 43 - "Res"
Cohesion: 0.50
Nodes (3): Res, unix_s(), Prev

### Community 44 - "Runnable"
Cohesion: 0.12
Nodes (6): Runnable, Runnable, Runnable, Runnable, Runnable, Runnable

### Community 45 - "android.content.Intent"
Cohesion: 0.12
Nodes (4): Runnable, android.content.BroadcastReceiver, S, Boot

### Community 48 - ".push"
Cohesion: 0.08
Nodes (10): access_flow(), empty_text(), js(), opt_label(), Pin, prefs_of(), remote_dirty(), sbv_in() (+2 more)

### Community 49 - "Src"
Cohesion: 0.13
Nodes (15): Src, Bx, Bx<'a>, esds_asc(), hdr(), Mp4, u32be(), u64be() (+7 more)

### Community 50 - ".slist"
Cohesion: 0.21
Nodes (9): fetch_hsearch(), fetch_search(), fetch_suggest(), norm_q(), q2(), scope_api(), scope_local(), set_find() (+1 more)

### Community 51 - "ffi.rs"
Cohesion: 0.12
Nodes (44): AAudio_createStreamBuilder(), AAudioStream, AAudioStream_close(), AAudioStream_getBufferCapacityInFrames(), AAudioStream_getFramesRead(), AAudioStream_getFramesWritten(), AAudioStream_getTimestamp(), AAudioStream_getXRunCount() (+36 more)

### Community 54 - "Conn"
Cohesion: 0.22
Nodes (5): Conn, POOL, pool_put(), pool_take(), Resp

### Community 55 - "Row"
Cohesion: 0.15
Nodes (14): Launcher, hist_push(), launcher(), parse_home(), refresh_row(), regroup(), Row, split_push() (+6 more)

### Community 56 - ".draw_rail_in"
Cohesion: 0.50
Nodes (3): mix(), rail_y(), sec_browse()

### Community 57 - "net.rs"
Cohesion: 0.08
Nodes (19): AKEY, ALIAS, BASE, CFG, DA, DNS, IP_CHANGED, ORIGIN (+11 more)

### Community 59 - "Mutex"
Cohesion: 0.43
Nodes (4): CACHE, THUMBS, WARM_SEEN, WARM_TX

### Community 60 - "manifest.json"
Cohesion: 0.17
Nodes (11): background, scripts, browser_specific_settings, gecko, content_scripts, description, id, manifest_version (+3 more)

### Community 61 - "yt.rs"
Cohesion: 0.10
Nodes (31): agent(), cc_list(), cc_text(), forget_all(), is_short(), MT_DIR, mt_file(), MT_KEEP_S (+23 more)

### Community 63 - "St"
Cohesion: 0.17
Nodes (9): cfg(), connect_srv(), mdns(), open_srv(), Rw, St, P, T (+1 more)

### Community 64 - "fetch_info"
Cohesion: 0.29
Nodes (6): Adm, ARow, Act, Choice, Info, fetch_info()

### Community 65 - "SetE"
Cohesion: 0.18
Nodes (11): fetch_sbfull(), SetE, Action, Block, Cat, Choice, Info, SbFull (+3 more)

### Community 66 - "pull_prefs"
Cohesion: 0.33
Nodes (7): load_prefs(), parse_prefs(), pref_defaults(), pull_prefs(), push_prefs(), rec_of(), sync_ts()

### Community 68 - ".sb_cfg"
Cohesion: 0.15
Nodes (3): bar_rgba(), sb_cfg_in(), sb_label()

### Community 71 - "Mémoire ut-agent (modules)"
Cohesion: 0.22
Nodes (10): Mémoire ut-agent (modules), Conventions de code, Carte du dépôt (mem:core), Maintenance des mémoires Serena, Mémoire smart-tube (modules), Cache avatars sans limite (gel mémoire), Commandes suggérées (build.sh, cargo check), Ne pas pousser Cargo.lock racine (+2 more)

### Community 74 - "cc_translated"
Cohesion: 0.32
Nodes (13): cc_translated(), mt_chunks(), mt_deepl(), mt_google(), mt_key(), mt_local(), mt_post(), mt_refresh() (+5 more)

### Community 77 - "Gl"
Cohesion: 0.08
Nodes (7): Gl, cover_k(), fetch_sheet(), ink(), local_hm(), png_tex(), SrvEd

### Community 83 - "Ultimate Smart Tube logo (gradient U with play button)"
Cohesion: 0.67
Nodes (4): Ultimate Smart Tube logo (gradient U with play button), Ultimate Smart Tube full logo (U mark + white wordmark), Android TV launcher banner (logo + Ultimate Smart Tube text), App launcher icon (U play logo)

### Community 84 - "build.sh"
Cohesion: 0.50
Nodes (3): PATH, build.sh script, UT_VN

### Community 103 - "Hub"
Cohesion: 0.23
Nodes (3): async_setup_entry(), async_unload_entry(), Hub

### Community 109 - "Player"
Cohesion: 0.24
Nodes (13): local(), atracks(), Caps, fam(), fits(), Fmt, forget(), lang_fr() (+5 more)

### Community 110 - "ultimate_smart_tube/manifest.json"
Cohesion: 0.22
Nodes (8): codeowners, config_flow, documentation, domain, iot_class, name, requirements, version

## Knowledge Gaps
- **101 isolated node(s):** `Ok`, `Missing`, `Revoked`, `Surf`, `Gone` (+96 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 618 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **40 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Gl` connect `Gl` to `Rgba`, `ui_yt.rs`, `.sb_cfg`, `UI : miniatures et abonnements`, `gl.rs`, `.push`, `St`, `.pref`, `.push`, `.draw_rail_in`, `.key_play`?**
  _High betweenness centrality (0.061) - this node is a cross-community bridge._
- **Are the 8 inferred relationships involving `Ev` (e.g. with `Res` and `Chan`) actually correct?**
  _`Ev` has 8 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Ok`, `Missing`, `Revoked` to the rest of the system?**
  _101 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Icônes Material` be split into smaller, more focused modules?**
  _Cohesion score 0.020833333333333332 - nodes in this community are weakly interconnected._
- **Why does `Ev` connect `Démarrage et événements TV` to `Pont JNI Android`, `Rgba`, `ui_yt.rs`, `UI : miniatures et abonnements`, `.push`, `Res`, `St`, `Row`, `ultimate-smart-tube/src/cast.rs`?**
  _High betweenness centrality (0.053) - this node is a cross-community bridge._
- **Are the 61 inferred relationships involving `Cfg` (e.g. with `act()` and `admin_req()`) actually correct?**
  _`Cfg` has 61 INFERRED edges - model-reasoned connections that need verification._
- **Should `history.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.058549931600547195 - nodes in this community are weakly interconnected._