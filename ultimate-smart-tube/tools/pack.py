"""Ajoute classes.dex (compressé) et lib/<abi>/*.so (stockés, non compressés -> mmap direct) dans l'APK.

pack.py entrée.apk sortie.apk classes.dex abi=lib.so [abi=lib.so…] (APK universel : une bibliothèque par ABI)."""
import sys, zipfile, os

src, out, dex = sys.argv[1:4]
libs = [a.split("=", 1) if "=" in a else ("armeabi-v7a", a) for a in sys.argv[4:]]
with zipfile.ZipFile(src) as zi, zipfile.ZipFile(out, "w") as zo:
    for it in zi.infolist():
        zo.writestr(it, zi.read(it.filename))
    zo.write(dex, "classes.dex", zipfile.ZIP_DEFLATED)
    for abi, so in libs:
        zo.write(so, "lib/" + abi + "/" + os.path.basename(so), zipfile.ZIP_STORED)
