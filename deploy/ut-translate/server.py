"""Ultimate Translate Tube : traduction des sous-titres pour Ultimate Agent Tube.

Moteur : Firefox Translations (bergamot, modèles « tiny » de Mozilla, ~40 Mo par paire de langues, processeur seul).
API (réseau local) :
  GET  /health                         -> « ok »
  POST /translate?from=en&to=fr        corps : une phrase par ligne (UTF-8) -> autant de lignes traduites
Les modèles sont téléchargés au premier besoin (« bergamot download »), dans ~/.local/share/bergamot.
"""
import glob, os, subprocess, sys, threading, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlparse

import bergamot

PORT = int(os.environ.get("SERVER_PORT", "5000"))
THREADS = max(1, int(os.environ.get("MT_THREADS", "2")))
PAIRS = [p.strip() for p in os.environ.get("MT_PAIRS", "en-fr").split(",") if p.strip()]
ROOT = os.path.expanduser("~/.local/share/bergamot/models/browsermt")
# réglages que « bergamot download » devrait ajouter (son extraction va dans un autre dossier que celui qu'il lit ensuite)
EXTRA = {"max-length-break": "128", "mini-batch-words": "1024", "workspace": "128", "skip-cost": "true", "cpu-threads": "0",
         "quiet": "true", "quiet-translation": "true", "gemm-precision": "int8shiftAlphaAll", "alignment": "soft"}

svc = bergamot.Service(bergamot.ServiceConfig(numWorkers=THREADS, cacheSize=0, logLevel="off"))
opt = bergamot.ResponseOptions(alignment=False, qualityScores=False, HTML=False)
models, lock = {}, threading.Lock()


def config_of(src, tgt):
    found = sorted(glob.glob(f"{ROOT}/{src}{tgt}.student.tiny*/config.intgemm8bitalpha.yml"))
    return found[-1] if found else None


def load(pair):
    src, tgt = pair.split("-")
    cfg = config_of(src, tgt)
    if not cfg:
        print(f"téléchargement du modèle {pair}…", flush=True)
        subprocess.run([os.path.join(os.path.dirname(sys.executable), "bergamot"), "download", "-m", f"{pair}-tiny"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        cfg = config_of(src, tgt)
        if not cfg:
            raise RuntimeError(f"modèle {pair}-tiny introuvable")
    lines = [l for l in open(cfg, encoding="utf-8").read().splitlines() if l.split(":")[0].strip() not in EXTRA]
    out = cfg.replace(".yml", ".ut.yml")
    with open(out, "w", encoding="utf-8") as f:
        f.write("\n".join(lines + [f"{k}: {v}" for k, v in EXTRA.items()]) + "\n")
    models[pair] = svc.modelFromConfigPath(out)
    print(f"modèle {pair} prêt", flush=True)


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
        pair = f"{q.get('from', ['en'])[0]}-{q.get('to', ['fr'])[0]}"
        n = int(self.headers.get("Content-Length", "0"))
        if n > 4 << 20:
            return self.reply(413, "trop long\n")
        lines = self.rfile.read(n).decode("utf-8", "replace").split("\n")
        try:
            with lock:
                if pair not in models:
                    load(pair)
                t = time.time()
                res = [r.target.text for r in svc.translate(models[pair], bergamot.VectorString(lines), opt)]
            print(f"{pair} : {len(lines)} lignes en {(time.time() - t) * 1000:.0f} ms", flush=True)
            self.reply(200, "\n".join(x.replace("\n", " ") for x in res))
        except Exception as e:  # paire inconnue, modèle absent…
            self.reply(500, f"{e}\n")

    def log_message(self, *a):
        pass


for p in PAIRS:
    load(p)
print(f"Running on http://0.0.0.0:{PORT} ({THREADS} fil(s), paires : {', '.join(PAIRS)})", flush=True)
ThreadingHTTPServer(("0.0.0.0", PORT), H).serve_forever()
