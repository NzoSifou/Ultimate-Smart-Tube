#!/usr/bin/env bash
# Construit l'APK sans Gradle : cargo -> javac -> d8 -> aapt2 -> zipalign -> apksigner
set -euo pipefail
cd "$(dirname "$0")"
SDK=/c/Users/nzosi/AppData/Local/Android/Sdk
BT=$SDK/build-tools/36.1.0
JAR=$SDK/platforms/android-29/android.jar
# Java compilé avec Android 8 (version minimale) : refuse toute fonction plus récente appelée sans test de version
JAR_MIN=$SDK/platforms/android-26/android.jar
export PATH="$HOME/.cargo/bin:$PATH"
O=build
rm -rf $O && mkdir -p $O/c $O/dex
# versionCode = minutes depuis 1970 (toujours croissant : c'est lui qui déclenche la mise à jour des TV).
# Nom de version sur 4 chiffres (fichier VERSION, ex. 1.0.0.0) : « ./build.sh release » = version officielle
# (release GitHub vX) ; sinon version de développement « X-dev.MMJJ.HHMM » (« ./build.sh publish » : TV seulement).
VC=$(( $(date +%s) / 60 ))
VER=$(tr -d ' \r\n' < VERSION)
case "$VER" in
    [0-9]*.[0-9]*.[0-9]*.[0-9]*) ;;
    *) echo "VERSION invalide : « $VER » (attendu A.B.C.D)" >&2; exit 1 ;;
esac
if [ "${1:-}" = release ]; then
    VN="$VER"
    if git rev-parse -q --verify "refs/tags/v$VN" >/dev/null || gh release view "v$VN" -R NzoSifou/Ultimate-Smart-Tube >/dev/null 2>&1; then
        echo "la version v$VN existe déjà : changer VERSION avant la release" >&2
        exit 1
    fi
else
    VN="$VER-dev.$(date +%m%d.%H%M)"
fi

export UT_VN="$VN"
# clés de l'appli pour l'accès public (en-tête du WAF, signature HMAC) : hors du dépôt
if [ -f ../secrets/app_keys.txt ]; then
    export UT_APP_HDR="$(sed -n 's/^hdr=//p' ../secrets/app_keys.txt)" UT_APP_HMAC="$(sed -n 's/^hmac=//p' ../secrets/app_keys.txt)"
else
    echo "ATTENTION : secrets/app_keys.txt absent : appli sans signature (accès public refusé)"
fi
# version officielle : APK universel (ARM 32 et 64 bits, x86, x86_64) ; développement : ARM 32 bits (la TV) ;
# « ./build.sh all » : APK universel sans rien publier (essais sur l'émulateur x86)
if [ "${1:-}" = release ] || [ "${1:-}" = all ]; then
    ABIS="armv7-linux-androideabi=armeabi-v7a aarch64-linux-android=arm64-v8a x86_64-linux-android=x86_64 i686-linux-android=x86"
else
    ABIS="armv7-linux-androideabi=armeabi-v7a"
fi
LIBS=""
for t in $ABIS; do
    tr=${t%%=*}
    cargo build --release --target "$tr"
    LIBS="$LIBS ${t#*=}=target/$tr/release/libut.so"
done
SO=target/armv7-linux-androideabi/release/libut.so

javac -nowarn -source 8 -target 8 -bootclasspath "$JAR_MIN" -d $O/c java/fr/nzosifou/ultimatesmarttube/*.java 2>&1 | grep -v "warning" || true
"$BT/d8.bat" --release --min-api 26 --lib "$JAR" --output $O/dex $O/c/fr/nzosifou/ultimatesmarttube/*.class
"$BT/aapt2.exe" compile --dir res -o $O/res.zip
"$BT/aapt2.exe" link -o $O/base.apk --manifest AndroidManifest.xml -I "$JAR" -R $O/res.zip --auto-add-overlay --min-sdk-version 26 --target-sdk-version 29 --version-code $VC --version-name $VN --replace-version
python -I tools/pack.py $O/base.apk $O/u.apk $O/dex/classes.dex $LIBS
"$BT/zipalign.exe" -f -P 16 4 $O/u.apk $O/a.apk
"$BT/apksigner.bat" sign --ks ~/.android/debug.keystore --ks-pass pass:android --key-pass pass:android --ks-key-alias androiddebugkey --out $O/ut.apk $O/a.apk
ls -la $O/ut.apk $SO
if [ "${1:-}" = publish ] || [ "${1:-}" = release ]; then
    mkdir -p ../dist
    cp $O/ut.apk ../dist/ut.apk
    printf '%s %s\n' "$VC" "$VN" > ../dist/version.txt
    # notes de version (changelog affiché par la TV, description de la release GitHub) : NOTES.md s'il existe
    # (puis vidé), sinon les messages des commits depuis la dernière release
    if [ -s NOTES.md ]; then
        cp NOTES.md ../dist/changelog.txt
        : > NOTES.md
    else
        last=$(git describe --tags --abbrev=0 --match 'v*' 2>/dev/null || true)
        git log --no-merges --format='- %s' ${last:+$last..}HEAD -- . ../ultimate-agent-tube 2>/dev/null | head -40 > ../dist/changelog.txt
        [ -s ../dist/changelog.txt ] || echo "- Corrections et améliorations" > ../dist/changelog.txt
    fi
    if [ "${1:-}" = release ] && command -v gh >/dev/null; then
        # nom de fichier fixe : https://github.com/NzoSifou/Ultimate-Smart-Tube/releases/latest/download/UltimateSmartTube.apk
        # pointe toujours vers l'APK de la dernière release (Downloader, liens de téléchargement)
        cp $O/ut.apk $O/UltimateSmartTube.apk
        gh release create "v$VN" $O/UltimateSmartTube.apk -R NzoSifou/Ultimate-Smart-Tube -t "Ultimate Smart Tube $VN" -F ../dist/changelog.txt --latest \
            && echo "release GitHub v$VN créée" || echo "release GitHub v$VN : échec (changelog gardé dans dist/)"
    fi
    echo "publiée : version $VN ($VC) dans dist/ (à pousser, puis redémarrer le serveur)"
fi
