"""Pont des cookies : toutes les 60 s, lit les cookies youtube.com du profil Firefox et les envoie au serveur
Ultimate Smart Tube (/v1/web/push, jeton X-UT-Token). Sans session connectée, envoie seulement un signal de vie
(le serveur sait alors que la connexion par ce navigateur est disponible, et à quelle adresse)."""
import os
import shutil
import sqlite3
import tempfile
import time
import urllib.request

SRV = os.environ.get("UT_SERVER", "http://192.168.1.124:47820").rstrip("/")
TOKEN = os.environ.get("UT_TOKEN", "")
VIEW = os.environ.get("UT_VIEW", "")
PROFILE = "/home/container/profile"


def cookies():
    src = os.path.join(PROFILE, "cookies.sqlite")
    if not os.path.exists(src):
        return ""
    d = tempfile.mkdtemp()
    try:
        # copie (base verrouillée par Firefox) avec son journal WAL, qui contient les écritures récentes
        for ext in ("", "-wal", "-shm"):
            if os.path.exists(src + ext):
                shutil.copy(src + ext, os.path.join(d, "c.sqlite" + ext))
        con = sqlite3.connect(os.path.join(d, "c.sqlite"))
        rows = con.execute(
            "SELECT name, value FROM moz_cookies WHERE host = 'youtube.com' OR host LIKE '%.youtube.com' "
            "ORDER BY host DESC, lastAccessed"
        ).fetchall()
        con.close()
    finally:
        shutil.rmtree(d, ignore_errors=True)
    kv = {}
    for n, v in rows:
        if n and ";" not in v and "\n" not in v:
            kv[n] = v
    c = "; ".join(f"{n}={v}" for n, v in kv.items())
    return c if "SAPISID" in c else ""


def main():
    last = None
    while True:
        try:
            c = cookies()
            req = urllib.request.Request(
                SRV + "/v1/web/push",
                data=c.encode(),
                method="POST",
                headers={"X-UT-Token": TOKEN, "X-UT-View": VIEW, "Content-Type": "text/plain"},
            )
            r = urllib.request.urlopen(req, timeout=20).read().decode().strip()
            if r != last:
                print("pont :", r.replace("\n", " | "))
                last = r
        except Exception as e:  # serveur arrêté, jeton faux… : on réessaie à la minute suivante
            msg = f"pont : {e}"
            if msg != last:
                print(msg)
                last = msg
        time.sleep(60)


if __name__ == "__main__":
    main()
