# Ultimate Firefox Tube : Firefox ESR dans un écran virtuel, affiché dans une page web (noVNC), pour lier la session
# YouTube d'un compte au serveur Ultimate Smart Tube et la garder en vie. Fait pour Pelican (Wings) :
# utilisateur non root « container », données dans /home/container, démarrage par la variable STARTUP.
FROM debian:bookworm-slim

ENV DEBIAN_FRONTEND=noninteractive LANG=fr_FR.UTF-8 LC_ALL=fr_FR.UTF-8
RUN apt-get update \
 && apt-get install -y --no-install-recommends \
      firefox-esr firefox-esr-l10n-fr tigervnc-standalone-server tigervnc-tools matchbox-window-manager x11-xserver-utils novnc websockify python3 \
      fonts-dejavu-core fonts-noto-color-emoji ca-certificates locales procps \
 && sed -i 's/^# *fr_FR.UTF-8/fr_FR.UTF-8/' /etc/locale.gen && locale-gen \
 && rm -rf /var/lib/apt/lists/* \
 && useradd -m -d /home/container -s /bin/bash container

COPY start.sh controller.py user.js /opt/ut/
COPY kbd /opt/ut/kbd
COPY ut.html /usr/share/novnc/ut.html
# état du clavier de chaque connexion (écrit par le contrôleur dans /tmp/ut-kb), lu par la vue : /kb/<jeton>.json
RUN ln -s /tmp/ut-kb /usr/share/novnc/kb
COPY entrypoint.sh /entrypoint.sh
RUN chmod 755 /opt/ut/start.sh /entrypoint.sh

USER container
ENV USER=container HOME=/home/container
WORKDIR /home/container
CMD ["/bin/bash", "/entrypoint.sh"]
