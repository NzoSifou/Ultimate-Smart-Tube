#!/bin/bash
# Écran virtuel + Firefox + VNC (local) + noVNC (port de l'allocation) + pont des cookies vers le serveur.
set -u
cd /home/container
P="${SERVER_PORT:-5800}"
SCREEN="${SCREEN:-1280x800}"
W="${SCREEN%x*}"
H="${SCREEN#*x}"
export DISPLAY=:1

trap 'echo "Arrêt…"; kill 0; exit 0' INT TERM

if [ -z "${VNC_PASSWORD:-}" ]; then
  echo "VNC_PASSWORD manquant : renseignez le mot de passe de la vue dans l'onglet Démarrage." >&2
  exit 1
fi

mkdir -p profile .vnc
cp /opt/ut/user.js profile/user.js
# Firefox arrêté brutalement : son verrou empêcherait le redémarrage
rm -f profile/lock profile/.parentlock /tmp/.X1-lock

Xvfb :1 -screen 0 "${SCREEN}x24" -nolisten tcp >/dev/null 2>&1 &
sleep 1
x11vnc -storepasswd "${VNC_PASSWORD}" .vnc/pass >/dev/null 2>&1
x11vnc -display :1 -rfbport 5900 -localhost -forever -shared -rfbauth .vnc/pass -quiet -bg -o x11vnc.log
websockify --web /usr/share/novnc "${P}" localhost:5900 >novnc.log 2>&1 &
python3 -u /opt/ut/bridge.py &

echo "Ultimate Firefox prêt : ouvrez ${UT_VIEW:-http://<ip>:${P}/vnc.html} (mot de passe de la vue)"
# Firefox relancé s'il se ferme (fenêtre fermée par erreur, plantage)
while true; do
  firefox-esr --profile /home/container/profile --no-remote --width "$W" --height "$H" "https://www.youtube.com/" >/dev/null 2>&1
  echo "Firefox fermé : redémarrage dans 3 s"
  sleep 3
done
