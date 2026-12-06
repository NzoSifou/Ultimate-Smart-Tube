"""Contrôleur Ultimate Firefox Tube : un Firefox temporaire par liaison demandée sur la page du serveur.

Toutes les 2 s, demande au serveur Ultimate Smart Tube (/v1/web/ff/poll) les connexions à ouvrir ou fermer.
Pour chacune : écran virtuel, Firefox sur un profil neuf (comme une navigation privée), VNC local avec un mot de
passe propre à la session, et une entrée dans le dossier des jetons de websockify (un seul port pour toutes).
Dès que les cookies youtube.com d'un compte connecté apparaissent, ils sont envoyés au serveur (/v1/web/push),
puis Firefox est fermé et son profil effacé : le serveur garde la session et la renouvelle lui-même.
Au repos, rien d'autre que ce script et websockify ne tourne."""
import http.server as hsrv
import json
import os
import shutil
import sqlite3
import subprocess
import tempfile
import threading
import time
import urllib.parse
import urllib.request

SRV = os.environ.get("UT_SERVER", "http://192.168.1.124:47820").rstrip("/")
TOKEN = os.environ.get("UT_TOKEN", "")
VIEW = os.environ.get("UT_VIEW", "").rstrip("/")
SCREEN = os.environ.get("SCREEN", "1280x800")
TOKENS = "/tmp/ut-tokens"
# état du clavier de chaque connexion : envoyé par l'extension de Firefox (kbd/), servi à la vue par websockify
KB = "/tmp/ut-kb"
KB_PORT = 47899
KBD = "/opt/ut/kbd"
# profils et copies sur le disque du serveur : le /tmp donné par Pelican est un petit tmpfs (100 Mo)
WORK = "/home/container/sessions"
USERJS = "/opt/ut/user.js"
START = "https://accounts.google.com/ServiceLogin?service=youtube&hl=fr&continue=https%3A%2F%2Fwww.youtube.com%2F"
MAX_AGE = 15 * 60
# après l'arrivée sur YouTube : délai pour récupérer une session complète, sinon échec (la page revient à l'étape 2)
YT_WAIT = 40

sessions = {}  # jeton -> dict(n, procs, profile, at, last)

# Firefox sans largeur minimale de fenêtre (sinon ~450 px : la page dépasse de l'écran d'un téléphone)
USERCHROME = ":root, #main-window { min-width: 0 !important; min-height: 0 !important; }\n"


def ff_major():
    try:
        v = subprocess.run(["firefox-esr", "--version"], capture_output=True, text=True, timeout=20).stdout
        return v.split()[2].split(".")[0]
    except Exception:
        return "128"


FF_MAJOR = ff_major()


def http(path, body=None, extra=None):
    h = {"X-UT-Token": TOKEN, "X-UT-View": VIEW, "Content-Type": "text/plain"}
    h.update(extra or {})
    req = urllib.request.Request(SRV + path, data=None if body is None else body.encode(), method="GET" if body is None else "POST", headers=h)
    try:
        return urllib.request.urlopen(req, timeout=20).read().decode()
    except urllib.error.HTTPError as e:
        return e.read().decode(errors="replace")


def start(tok, pw, mob="", email=""):
    used = {s["n"] for s in sessions.values()}
    n = next(i for i in range(40) if i not in used)
    disp, port = f":{10 + n}", 5910 + n
    w, h = SCREEN.split("x")
    prof = tempfile.mkdtemp(prefix="ff-", dir=WORK)
    shutil.copy(USERJS, os.path.join(prof, "user.js"))
    os.makedirs(os.path.join(prof, "chrome"), exist_ok=True)
    with open(os.path.join(prof, "chrome", "userChrome.css"), "w") as f:
        f.write(USERCHROME)
    extra = ['user_pref("toolkit.legacyUserProfileCustomizations.stylesheets", true);']
    if mob:
        # téléphone : les sites voient Firefox pour Android, à la densité de l'écran du téléphone (l'écran virtuel a
        # sa taille en pixels réels, la page garde la largeur CSS du téléphone : mise en page mobile, texte net)
        ua = f"Mozilla/5.0 (Android 14; Mobile; rv:{FF_MAJOR}.0) Gecko/{FF_MAJOR}.0 Firefox/{FF_MAJOR}.0"
        extra += [f'user_pref("general.useragent.override", "{ua}");', f'user_pref("layout.css.devPixelsPerPx", "{float(mob):.2f}");',
                  'user_pref("dom.w3c_touch_events.enabled", 1);',
                  # défilement au doigt envoyé en crans de molette : crans fins (≈ 17 px) et sans animation
                  'user_pref("mousewheel.default.delta_multiplier_y", 30);',
                  'user_pref("mousewheel.default.delta_multiplier_x", 30);',
                  'user_pref("mousewheel.system_scroll_override.enabled", false);',
                  'user_pref("general.smoothScroll", false);',
                  # pas de zoom de la page (Ctrl + molette)
                  'user_pref("mousewheel.with_control.action", 1);']
    if True:
        # extension : champs de saisie et focus (-> la vue du téléphone ouvre le clavier), et « Suivant » appuyé une
        # fois sur la page de Google quand l'e-mail du compte de la TV est déjà saisi (on arrive sur le mot de passe)
        ext = os.path.join(prof, "extensions", "ut-kbd@ultimate-smart-tube")
        shutil.copytree(KBD, ext)
        with open(os.path.join(ext, "cfg.js"), "w") as f:
            f.write(f"var UT_TOK = {json.dumps(tok)};\nvar UT_EMAIL = {json.dumps(email)};\n")
        extra += ['user_pref("xpinstall.signatures.required", false);', 'user_pref("extensions.autoDisableScopes", 0);',
                  'user_pref("extensions.enabledScopes", 15);', 'user_pref("extensions.startupScanScopes", 1);']
    with open(os.path.join(prof, "user.js"), "a") as f:
        f.write("\n".join(extra) + "\n")
    env = dict(os.environ, DISPLAY=disp, TMPDIR=WORK)
    # mot de passe VNC de cette connexion (format TigerVNC)
    pwf = os.path.join(prof, "vncpass")
    with open(pwf, "wb") as f:
        subprocess.run(["tigervncpasswd", "-f"], input=(pw + "\n").encode(), stdout=f, stderr=subprocess.DEVNULL)
    # TigerVNC : écran virtuel et serveur VNC en un ; accepte le redimensionnement demandé par la vue
    # (la taille de l'écran suit celle de l'onglet du navigateur, sans zoom)
    procs = [subprocess.Popen(
        ["Xtigervnc", disp, "-geometry", SCREEN, "-depth", "24", "-rfbport", str(port), "-localhost",
         "-SecurityTypes", "VncAuth", "-rfbauth", pwf, "-AlwaysShared", "-AcceptSetDesktopSize", "-nolisten", "tcp",
         "-Log", "Connections:stderr:100"],
        stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)]
    time.sleep(1)
    # gestionnaire de fenêtres minimal : Firefox occupe tout l'écran et suit ses changements de taille
    procs.append(subprocess.Popen(["matchbox-window-manager", "-use_titlebar", "no", "-use_cursor", "yes"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL))
    # e-mail du compte de la TV connu : Google s'ouvre directement sur le mot de passe (e-mail déjà saisi)
    url = START + ("&Email=" + urllib.parse.quote(email) + "&login_hint=" + urllib.parse.quote(email) if email else "")
    procs.append(subprocess.Popen(["firefox-esr", "--kiosk", "--profile", prof, "--no-remote", "--width", w, "--height", h, url], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL))
    with open(os.path.join(TOKENS, tok), "w") as f:
        f.write(f"{tok}: localhost:{port}\n")
    sessions[tok] = {"n": n, "procs": procs, "profile": prof, "at": time.time(), "last": "", "clients": 0, "closed_at": None}
    threading.Thread(target=vnc_log, args=(tok, procs[0].stderr), daemon=True).start()
    print(f"connexion {tok[:4]}… ouverte (écran {disp}{', téléphone ×' + mob if mob else ''}, {len(sessions)} en cours)", flush=True)


def vnc_log(tok, pipe):
    """Journal de TigerVNC : la vue (onglet du navigateur) se connecte / se déconnecte. Onglet fermé à la main
    avant la fin de la connexion Google : plus aucun client -> la connexion est annulée quelques secondes après."""
    for raw in iter(pipe.readline, b""):
        line = raw.decode(errors="replace")
        s = sessions.get(tok)
        if s is None:
            break
        if "Connections: accepted" in line:
            s["clients"] += 1
            s["closed_at"] = None
        elif "Connections: closed" in line:
            s["clients"] = max(0, s["clients"] - 1)
            if s["clients"] == 0:
                s["closed_at"] = time.time()


def stop(tok, why):
    s = sessions.pop(tok, None)
    if not s:
        return
    for p in reversed(s["procs"]):
        p.terminate()
    for p in s["procs"]:
        try:
            p.wait(5)
        except subprocess.TimeoutExpired:
            p.kill()
    shutil.rmtree(s["profile"], ignore_errors=True)
    for f in (os.path.join(TOKENS, tok), os.path.join(KB, tok + ".json"), os.path.join(KB, tok + ".yt")):
        try:
            os.remove(f)
        except OSError:
            pass
    print(f"connexion {tok[:4]}… fermée ({why})", flush=True)


def cookies(prof):
    src = os.path.join(prof, "cookies.sqlite")
    if not os.path.exists(src):
        return ""
    d = tempfile.mkdtemp(dir=WORK)
    try:
        for ext in ("", "-wal", "-shm"):
            if os.path.exists(src + ext):
                shutil.copy(src + ext, os.path.join(d, "c.sqlite" + ext))
        con = sqlite3.connect(os.path.join(d, "c.sqlite"))
        rows = con.execute(
            "SELECT name, value FROM moz_cookies WHERE host = 'youtube.com' OR host LIKE '%.youtube.com' ORDER BY host DESC, lastAccessed"
        ).fetchall()
        con.close()
    except (sqlite3.Error, OSError):
        return ""
    finally:
        shutil.rmtree(d, ignore_errors=True)
    kv = {}
    for n, v in rows:
        if n and ";" not in v and "\n" not in v:
            kv[n] = v
    c = "; ".join(f"{n}={v}" for n, v in kv.items())
    return c if "SAPISID" in c and "__Secure-3PSID=" in c else ""


class KbHandler(hsrv.BaseHTTPRequestHandler):
    """POST /kb?s=<jeton> depuis l'extension de Firefox (localhost) : état écrit pour la vue."""

    def do_POST(self):
        tok = self.path.partition("s=")[2].split("&")[0]
        if self.path.startswith("/yt?"):
            s = sessions.get(tok)
            if s is not None and not s.get("yt"):
                s["yt"] = time.time()
                print(f"connexion {tok[:4]}… : arrivée sur YouTube, récupération de la session", flush=True)
                # serveur prévenu d'abord (la page de liaison affiche « Récupération… »), puis la vue se ferme
                # (kb/<jeton>.yt) : sinon la page voit l'onglet fermé avant et annule la connexion
                def notify(tok=tok):
                    http(f"/v1/web/ff/yt?t={tok}")
                    try:
                        with open(os.path.join(KB, tok + ".yt"), "w") as f:
                            f.write("1")
                    except OSError:
                        pass
                threading.Thread(target=notify, daemon=True).start()
            self.send_response(204)
            self.end_headers()
            return
        n = min(int(self.headers.get("Content-Length") or 0), 8192)
        body = self.rfile.read(n)
        if tok in sessions and tok.isalnum():
            try:
                json.loads(body)
                tmp = os.path.join(KB, f".{tok}.tmp")
                with open(tmp, "wb") as f:
                    f.write(body)
                os.replace(tmp, os.path.join(KB, tok + ".json"))
            except (ValueError, OSError):
                pass
        self.send_response(204)
        self.end_headers()

    def log_message(self, *a):
        pass


def kb_server():
    os.makedirs(KB, exist_ok=True)
    for f in os.listdir(KB):
        os.remove(os.path.join(KB, f))
    srv = hsrv.ThreadingHTTPServer(("127.0.0.1", KB_PORT), KbHandler)
    threading.Thread(target=srv.serve_forever, daemon=True).start()


def main():
    os.makedirs(TOKENS, exist_ok=True)
    try:
        kb_server()
    except OSError as e:
        print(f"clavier du téléphone indisponible : {e}", flush=True)
    shutil.rmtree(WORK, ignore_errors=True)
    os.makedirs(WORK, exist_ok=True)
    ready = None
    while True:
        try:
            r = http("/v1/web/ff/poll")
            ok = not r.startswith("e ")
            if ok != ready:
                print("serveur joint : en attente des connexions" if ok else f"serveur : {r.strip()}", flush=True)
                ready = ok
            for line in r.splitlines():
                f = line.split()
                if 3 <= len(f) <= 5 and f[0] == "s" and f[1] not in sessions:
                    mob = f[3] if len(f) >= 4 and f[3] != "-" else ""
                    email = f[4] if len(f) == 5 and f[4] != "-" and "@" in f[4] else ""
                    try:
                        float(mob or "0")
                    except ValueError:
                        mob = ""
                    start(f[1], f[2], mob, email)
                elif len(f) == 2 and f[0] == "k":
                    stop(f[1], "annulée ou expirée")
        except Exception as e:  # serveur arrêté : on réessaie
            if ready is not False:
                print(f"serveur injoignable : {e}", flush=True)
                ready = False
        try:
            watch()
        except Exception as e:  # une erreur sur une connexion ne doit jamais arrêter le contrôleur
            print(f"contrôleur : {e}", flush=True)
        # une connexion arrivée sur YouTube : session lue plus souvent
        time.sleep(0.5 if any(s.get("yt") for s in sessions.values()) else 2)


def watch():
    now = time.time()
    if True:
        for tok, s in list(sessions.items()):
            if now - s["at"] > MAX_AGE:
                stop(tok, "délai dépassé")
                continue
            yt = s.get("yt")
            if yt and now - yt > YT_WAIT:
                http(f"/v1/web/ff/fail?t={tok}")
                stop(tok, "session introuvable après la connexion")
                continue
            # onglet fermé (plus de vue connectée depuis 6 s) avant l'envoi de la session : annulée
            # (sauf une fois sur YouTube : la vue se ferme d'elle-même, la session est récupérée en arrière-plan)
            if not yt and s.get("closed_at") and now - s["closed_at"] > 6:
                http(f"/v1/web/ff/cancel?t={tok}")
                stop(tok, "onglet fermé avant la fin de la connexion")
                continue
            c = cookies(s["profile"])
            if c and c != s["last"]:
                s["last"] = c
                # laisser les redirections de la connexion se terminer (cookies complets) ; déjà sur YouTube : court
                time.sleep(1 if yt else 4)
                c = cookies(s["profile"]) or c
                r = http("/v1/web/push", c, {"X-UT-Session": tok})
                if r.startswith("ok"):
                    stop(tok, "session envoyée au serveur")
                else:
                    print(f"connexion {tok[:4]}… : {r.strip()}", flush=True)


if __name__ == "__main__":
    main()
