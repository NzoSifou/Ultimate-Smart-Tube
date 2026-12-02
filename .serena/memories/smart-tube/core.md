# ultimate-smart-tube
- `src/lib.rs` : JNI (`Java_fr_nzosifou_ultimatesmarttube_A_*`), touches, démarrage. Package Android `fr.nzosifou.ultimatesmarttube` (classes Java dans `java/fr/nzosifou/ultimatesmarttube/`).
- `src/ui.rs` (état, boucle `run`, dessin accueil) + `src/ui_yt.rs` (tout le reste de l'UI, très gros fichier).
- `src/gl.rs` : rendu (lots de quads, atlas de glyphes 2048, polices système Roboto — Android 14 : Roboto variable réglée en wght 500/700).
- `src/play.rs` : lecteur (téléchargeurs parallèles, démux mp4/webm, MediaCodec, AAudio ; horloge = son ; recherche sur place via nouveaux tuyaux par génération ; sortie son recréée à chaque saut).
- `src/net.rs` : HTTP vers le serveur et googlevideo.
- Cache `avatars` (grandes images) sans limite : cause probable d'un gel mémoire (voir A_FAIRE.md).
