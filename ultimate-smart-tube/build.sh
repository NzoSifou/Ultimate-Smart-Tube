#!/usr/bin/env bash
# Construit l'APK sans Gradle : cargo -> javac -> d8 -> aapt2 -> zipalign -> apksigner
set -euo pipefail
cd "$(dirname "$0")"
SDK=/c/Users/nzosi/AppData/Local/Android/Sdk
BT=$SDK/build-tools/36.1.0
JAR=$SDK/platforms/android-29/android.jar
export PATH="$HOME/.cargo/bin:$PATH"
O=build
rm -rf $O && mkdir -p $O/c $O/dex
# version = minutes depuis 1970 (toujours croissante) ; « ./build.sh publish » la met à disposition des TV
VC=$(( $(date +%s) / 60 ))
VN=$(date +%Y.%m.%d-%H%M)

export UT_VN="$VN"
cargo build --release
SO=target/armv7-linux-androideabi/release/libut.so

javac -nowarn -source 8 -target 8 -bootclasspath "$JAR" -d $O/c java/u/t/*.java 2>&1 | grep -v "warning" || true
"$BT/d8.bat" --release --min-api 29 --lib "$JAR" --output $O/dex $O/c/u/t/*.class
"$BT/aapt2.exe" compile --dir res -o $O/res.zip
"$BT/aapt2.exe" link -o $O/base.apk --manifest AndroidManifest.xml -I "$JAR" -R $O/res.zip --auto-add-overlay --min-sdk-version 29 --target-sdk-version 29 --version-code $VC --version-name $VN --replace-version
python -I tools/pack.py $O/base.apk $O/u.apk $O/dex/classes.dex $SO
"$BT/zipalign.exe" -f -P 16 4 $O/u.apk $O/a.apk
"$BT/apksigner.bat" sign --ks ~/.android/debug.keystore --ks-pass pass:android --key-pass pass:android --ks-key-alias androiddebugkey --out $O/ut.apk $O/a.apk
ls -la $O/ut.apk $SO
if [ "${1:-}" = publish ]; then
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
    if command -v gh >/dev/null; then
        gh release create "v$VN" ../dist/ut.apk -R NzoSifou/Ultimate-Smart-Tube -t "Version $VN" -F ../dist/changelog.txt >/dev/null 2>&1 \
            && echo "release GitHub v$VN créée" || echo "release GitHub v$VN : échec (changelog gardé dans dist/)"
    fi
    echo "publiée : version $VN ($VC) dans dist/ (à pousser, puis redémarrer le serveur)"
fi
