"""Ultimate Translate Tube : traduction des sous-titres pour Ultimate Agent Tube.

Moteur : Firefox Translations (bergamot, modèles « tiny » de Mozilla, ~40 Mo par sens, processeur seul).
Les modèles tiny traduisent tous vers ou depuis l'anglais : de, es, it… vers le français passent par l'anglais (deux passes).
API (réseau local) :
  GET  /health                         -> « ok »
  POST /translate?from=de&to=fr        corps : une phrase par ligne (UTF-8) -> autant de lignes traduites
Modèles : téléchargés au démarrage, comme Firefox, depuis le service Remote Settings de Mozilla (empreinte vérifiée),
dans ./models ; en-fr reste chargé, les autres sens se chargent au besoin (~60 ms), MT_LOADED au plus en mémoire.
"""
import hashlib, json, os, shutil, threading, time, urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlparse

import bergamot

PORT = int(os.environ.get("SERVER_PORT", "5000"))
THREADS = max(1, int(os.environ.get("MT_THREADS", "2")))
# langues des vidéos à traduire vers le français (l'anglais est toujours là)
LANGS = ["en"] + [l.strip() for l in os.environ.get("MT_LANGS", "de,es,it,nl,ca,pt").split(",") if l.strip() and l.strip() != "en"]
LOADED = max(1, int(os.environ.get("MT_LOADED", "2")))  # modèles gardés en mémoire en plus de en-fr
ROOT = os.path.abspath("models")
# là où Firefox prend ses modèles de traduction (Remote Settings, public)
RS = "https://firefox.settings.services.mozilla.com/v1/buckets/main/collections/translations-models/records"
CDN = "https://firefox-settings-attachments.cdn.mozilla.net/"
REC = None

svc = bergamot.Service(bergamot.ServiceConfig(numWorkers=THREADS, cacheSize=0, logLevel="off"))
opt = bergamot.ResponseOptions(alignment=False, qualityScores=False, HTML=False)
models, lock = {}, threading.Lock()


def records():
    """Liste des modèles publiés par Mozilla (celle que Firefox lit), lue une fois."""
    global REC
    if REC is None:
        with urllib.request.urlopen(RS, timeout=60) as r:
            REC = json.load(r)["data"]
    return REC


def fetch(src, tgt):
    """Télécharge le modèle src→tgt s'il manque ; renvoie le chemin de sa configuration."""
    d = os.path.join(ROOT, f"{src}{tgt}")
    cfg = os.path.join(d, "config.yml")
    if os.path.exists(cfg):
        return cfg
    print(f"téléchargement du modèle {src}-{tgt}…", flush=True)
    rec = [x for x in records() if x.get("fromLang") == src and x.get("toLang") == tgt and x.get("attachment")]
    # version 1.x : les « tiny » mesurés (17 Mo) ; sinon la plus récente
    ver = lambda x: tuple(int(n) for n in x.get("version", "0").split(".") if n.isdigit())
    v1 = [x for x in rec if ver(x)[:1] == (1,)]
    pick = v1 or rec
    if not pick:
        raise RuntimeError(f"modèle {src}-{tgt} introuvable chez Mozilla")
    best = max(ver(x) for x in pick)
    files = {}
    for x in pick:
        if ver(x) == best:
            files.setdefault(x["fileType"], x)
    if not {"model", "lex"} <= files.keys() or not ({"vocab"} <= files.keys() or {"srcvocab", "trgvocab"} <= files.keys()):
        raise RuntimeError(f"modèle {src}-{tgt} incomplet chez Mozilla ({', '.join(files)})")
    tmp = d + ".part"
    shutil.rmtree(tmp, ignore_errors=True)
    os.makedirs(tmp)
    try:
        for x in files.values():
            a = x["attachment"]
            with urllib.request.urlopen(CDN + a["location"], timeout=120) as r:
                b = r.read()
            if hashlib.sha256(b).hexdigest() != a["hash"]:
                raise RuntimeError(f"{a['filename']} : empreinte incorrecte")
            open(os.path.join(tmp, a["filename"]), "wb").write(b)
    except Exception as e:
        shutil.rmtree(tmp, ignore_errors=True)
        raise RuntimeError(f"modèle {src}-{tgt} indisponible : {e}")
    j = lambda t: os.path.join(d, files[t]["attachment"]["filename"])
    voc = [j("vocab")] * 2 if "vocab" in files else [j("srcvocab"), j("trgvocab")]
    conf = f"""models:
  - {j('model')}
vocabs:
  - {voc[0]}
  - {voc[1]}
shortlist:
  - {j('lex')}
  - false
beam-size: 1
normalize: 1.0
word-penalty: 0
max-length-break: 128
mini-batch-words: 1024
workspace: 128
max-length-factor: 2.0
skip-cost: true
cpu-threads: 0
quiet: true
quiet-translation: true
gemm-precision: int8shiftAlphaAll
alignment: soft
"""
    open(os.path.join(tmp, "config.yml"), "w", encoding="utf-8").write(conf)
    shutil.rmtree(d, ignore_errors=True)
    os.rename(tmp, d)
    print(f"modèle {src}-{tgt} téléchargé (version {'.'.join(map(str, best))})", flush=True)
    return cfg


def model(src, tgt):
    k = f"{src}-{tgt}"
    if k in models:
        models[k] = models.pop(k)  # le plus récent en dernier
    else:
        # ~250 Mo par modèle chargé, ~60 ms pour le recharger : en-fr reste, les autres au plus MT_LOADED
        others = [x for x in models if x != "en-fr"]
        while len(others) >= LOADED:
            del models[others.pop(0)]
        t = time.time()
        models[k] = svc.modelFromConfigPath(fetch(src, tgt))
        print(f"modèle {k} chargé en {(time.time() - t) * 1000:.0f} ms", flush=True)
    return models[k]


def run(src, tgt, lines):
    return [r.target.text for r in svc.translate(model(src, tgt), bergamot.VectorString(lines), opt)]


class H(BaseHTTPRequestHandler):
    def reply(self, code, text):
        b = text.encode("utf-8")
        self.send_response(code)
        self.send_header("Content-Type", "text/plain; charset=utf-8")
        self.send_header("Content-Length", str(len(b)))
        self.end_headers()
        self.wfile.write(b)

    def do_GET(self):
        self.reply(200, "ok\n") if self.path.startswith("/health") else self.reply(404, "introuvable\n")

    def do_POST(self):
        u = urlparse(self.path)
        if u.path != "/translate":
            return self.reply(404, "introuvable\n")
        q = parse_qs(u.query)
        src, tgt = q.get("from", ["en"])[0], q.get("to", ["fr"])[0]
        n = int(self.headers.get("Content-Length", "0"))
        if n > 4 << 20:
            return self.reply(413, "trop long\n")
        lines = self.rfile.read(n).decode("utf-8", "replace").split("\n")
        try:
            with lock:
                t = time.time()
                if src == tgt:
                    res = lines
                elif src == "en" or tgt == "en":
                    res = run(src, tgt, lines)
                else:  # pas de modèle direct : on passe par l'anglais
                    res = run("en", tgt, run(src, "en", lines))
            print(f"{src}-{tgt} : {len(lines)} lignes en {(time.time() - t) * 1000:.0f} ms", flush=True)
            self.reply(200, "\n".join(x.replace("\n", " ") for x in res))
        except Exception as e:  # langue inconnue, téléchargement impossible…
            print(f"{src}-{tgt} : erreur {e}", flush=True)
            self.reply(500, f"{e}\n")

    def log_message(self, *a):
        pass


os.makedirs(ROOT, exist_ok=True)
model("en", "fr")
for l in LANGS[1:]:
    try:
        fetch(l, "en")
    except Exception as e:
        print(e, flush=True)
print(f"Running on http://0.0.0.0:{PORT} ({THREADS} fil(s), langues : {', '.join(LANGS)} → fr)", flush=True)
ThreadingHTTPServer(("0.0.0.0", PORT), H).serve_forever()
