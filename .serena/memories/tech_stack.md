# Stack
- Rust édition 2024, toolchain stable (pas de nightly).
- smart-tube : sans Gradle ; cargo -> javac (source/target 8, android-29.jar) -> d8 -> aapt2 -> zipalign -> apksigner (clé debug). SDK build-tools 36.1.0, NDK 30 (chemins dans `ultimate-smart-tube/.cargo/config.toml`), minSdk/targetSdk 29. Crates : rustls(ring), webpki-roots, jni-sys, libc, ab_glyph, zune-jpeg, png. Rendu GLES3 maison, lecteur AMediaCodec + AAudio.
  - Cibles : armv7-linux-androideabi (dev), + aarch64/x86_64/i686 pour la release universelle. ARMv7 en `+neon` générique (pas de target-cpu).
- ut-agent : ureq 3 (rustls, gzip), serde_json, qrcodegen, ring, image. Serveur TCP maison (pas de framework), protocole texte ligne par ligne (pas de JSON côté TV).
- Profil release : opt 3, lto fat, codegen-units 1, panic abort, strip.
