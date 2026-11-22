#!/bin/bash
# Au repos : websockify (vue web noVNC, un seul port pour toutes les connexions, choisies par jeton) et le contrôleur,
# qui ouvre un Firefox temporaire par liaison demandée et le ferme une fois la session récupérée.
set -u
cd /home/container
P="${SERVER_PORT:-5800}"
trap 'echo "Arrêt…"; kill 0; exit 0' INT TERM

if [ -z "${UT_TOKEN:-}" ]; then
  echo "UT_TOKEN manquant : renseignez le jeton du pont (console du serveur Ultimate Smart Tube)." >&2
  exit 1
fi
mkdir -p /tmp/ut-tokens
rm -f /tmp/ut-tokens/* /tmp/.X*-lock
rm -rf /tmp/ff-* /home/container/sessions

websockify --web /usr/share/novnc --token-plugin TokenFile --token-source /tmp/ut-tokens "${P}" >websockify.log 2>&1 &
echo "Ultimate Firefox Tube prêt (port ${P}) : en attente des connexions demandées sur la page de liaison"
# contrôleur relancé s'il s'arrête
while true; do
  python3 -u /opt/ut/controller.py
  echo "contrôleur arrêté : redémarrage dans 3 s"
  sleep 3
done &
wait
