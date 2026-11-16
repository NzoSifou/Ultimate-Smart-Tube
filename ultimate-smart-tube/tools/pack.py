"""Ajoute classes.dex (compressé) et lib/*.so (stocké, non compressé -> mmap direct) dans l'APK."""
import sys, zipfile, os

src, out, dex, so = sys.argv[1:5]
with zipfile.ZipFile(src) as zi, zipfile.ZipFile(out, "w") as zo:
    for it in zi.infolist():
        zo.writestr(it, zi.read(it.filename))
    zo.write(dex, "classes.dex", zipfile.ZIP_DEFLATED)
    zo.write(so, "lib/armeabi-v7a/" + os.path.basename(so), zipfile.ZIP_STORED)
