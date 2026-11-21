#!/bin/bash
# Comme les images « yolks » de Pelican : la commande de démarrage vient de la variable STARTUP de l'egg.
cd /home/container || exit 1
MODIFIED_STARTUP=$(echo -e "${STARTUP:-/opt/ut/start.sh}" | sed -e 's/{{/${/g' -e 's/}}/}/g')
echo "container@pelican~ ${MODIFIED_STARTUP}"
eval "${MODIFIED_STARTUP}"
