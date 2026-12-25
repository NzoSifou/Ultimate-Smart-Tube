package fr.nzosifou.ultimatesmarttube;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.graphics.PixelFormat;
import android.media.AudioAttributes;
import android.media.AudioFormat;
import android.media.AudioManager;
import android.media.AudioTimestamp;
import android.media.AudioTrack;
import android.os.Bundle;
import android.view.KeyEvent;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.widget.FrameLayout;
import java.nio.ByteBuffer;

/**
 * Coquille minimale : deux SurfaceView superposées.
 *  - dessous : la vidéo (MediaCodec tunneled, plan vidéo matériel) ;
 *  - dessus  : l'interface (EGL/GLES depuis Rust), translucide, transparente pendant la lecture.
 * Tout le reste (réseau, rendu, lecture) est en Rust.
 */
public final class A extends Activity {
    static { System.loadLibrary("ut"); }
    static native void i(String files, String srv, String dev, String auto, String caps);
    /** nom de la TV (réglages Android) et marque + modèle, « nom|Marque Modèle » : montré sur la page de liaison */
    static native void nm(String n);
    /** Capacités détectées (« codec=av01;h=2160;fps=60;hdr=0 ») : choix recommandés des Paramètres. */
    static native void hw(String caps);
    static native void us(Surface s, int w, int h);
    static native void ug();
    static native void vs(Surface s);
    static native void vg();
    static native boolean k(int code, boolean down, int repeat);
    static native void x();
    /** Recherche vocale : état (1 prêt, 2 parole, 3 texte partiel, 4 texte final, 5 fin, 6 niveau, -1 erreur, -2 permission demandée). */
    static native void vo(int st, String t, float lvl);
    /** Recherche reçue de l'extérieur (Assistant Google, recherche Android). */
    static native void vq(String q);
    /** Clavier TV (clavier du système) : texte saisi, puis 1 = Rechercher, 0 = clavier fermé. */
    static native void kt(String t);
    static native void ks(int pos);
    static native void kd(int st);

    /** Champ invisible qui reçoit le clavier du système (« clavier TV »), texte renvoyé à chaque frappe. */
    android.widget.EditText et;
    boolean etQuiet;

    static A me;
    static AudioTrack at;
    SurfaceView vid;

    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        me = this;
        FrameLayout f = new FrameLayout(this);
        vid = new SurfaceView(this);
        vid.getHolder().addCallback(new SurfaceHolder.Callback() {
            public void surfaceCreated(SurfaceHolder h) { vs(h.getSurface()); }
            public void surfaceChanged(SurfaceHolder h, int fm, int w, int hh) {}
            public void surfaceDestroyed(SurfaceHolder h) { vg(); }
        });
        SurfaceView ui = new SurfaceView(this);
        ui.setZOrderMediaOverlay(true);
        ui.getHolder().setFormat(PixelFormat.TRANSLUCENT);
        ui.getHolder().addCallback(new SurfaceHolder.Callback() {
            public void surfaceCreated(SurfaceHolder h) {}
            public void surfaceChanged(SurfaceHolder h, int fm, int w, int hh) { us(h.getSurface(), w, hh); }
            public void surfaceDestroyed(SurfaceHolder h) { ug(); }
        });
        f.addView(vid);
        f.addView(ui);
        et = new android.widget.EditText(this) {
            // curseur déplacé (flèches du clavier) : sa position, pour le dessiner au bon endroit
            @Override protected void onSelectionChanged(int a, int b) {
                super.onSelectionChanged(a, b);
                if (!etQuiet) ks(b);
            }
            @Override public boolean onKeyPreIme(int code, KeyEvent e) {
                // Retour : le clavier se ferme, la saisie continue dans l'appli
                if (code == KeyEvent.KEYCODE_BACK && e.getAction() == KeyEvent.ACTION_UP) imeClosed(0);
                return super.onKeyPreIme(code, e);
            }
        };
        et.setSingleLine(true);
        et.setInputType(android.text.InputType.TYPE_CLASS_TEXT | android.text.InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        et.setImeOptions(android.view.inputmethod.EditorInfo.IME_ACTION_SEARCH | android.view.inputmethod.EditorInfo.IME_FLAG_NO_EXTRACT_UI | android.view.inputmethod.EditorInfo.IME_FLAG_NO_FULLSCREEN);
        et.setAlpha(0f);
        et.setFocusable(false);
        et.addTextChangedListener(new android.text.TextWatcher() {
            public void beforeTextChanged(CharSequence s, int a, int b, int c) {}
            public void onTextChanged(CharSequence s, int a, int b, int c) {}
            public void afterTextChanged(android.text.Editable s) { if (!etQuiet) kt(s.toString()); }
        });
        et.setOnEditorActionListener(new android.widget.TextView.OnEditorActionListener() {
            public boolean onEditorAction(android.widget.TextView v, int id, KeyEvent e) {
                imeClosed(1);
                return true;
            }
        });
        f.addView(et, new FrameLayout.LayoutParams(2, 2));
        setContentView(f);
        Intent it = getIntent();
        String srv = it.getStringExtra("srv");
        String tn = null;
        try { tn = android.provider.Settings.Global.getString(getContentResolver(), "device_name"); } catch (Exception e) {}
        nm((tn == null ? "" : tn) + "|" + android.os.Build.MANUFACTURER + " " + android.os.Build.MODEL);
        getExternalFilesDir(null); // crée le dossier du journal gardé sur disque (ut.log, lisible par adb)
        hw(hwCaps(getFilesDir().getPath()));
        i(getFilesDir().getPath(), srv, dev(), it.getStringExtra("id"), it.getStringExtra("caps"));
        open(it);
        // cast à l'écoute même appli fermée ou en arrière-plan
        S.start(this);
        // résultat de l'installation d'une mise à jour : Android demande la confirmation de l'utilisateur
        registerReceiver(new android.content.BroadcastReceiver() {
            public void onReceive(Context c, Intent r) {
                int st = r.getIntExtra(android.content.pm.PackageInstaller.EXTRA_STATUS, -999);
                if (st == android.content.pm.PackageInstaller.STATUS_PENDING_USER_ACTION) {
                    Intent conf = (Intent) r.getParcelableExtra(Intent.EXTRA_INTENT);
                    if (conf != null) { conf.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK); startActivity(conf); }
                } else if (st != android.content.pm.PackageInstaller.STATUS_SUCCESS) {
                    String m = r.getStringExtra(android.content.pm.PackageInstaller.EXTRA_STATUS_MESSAGE);
                    android.util.Log.i("ut", "mise à jour : échec " + st + " " + m);
                    android.widget.Toast.makeText(c, "Mise à jour impossible : " + m, android.widget.Toast.LENGTH_LONG).show();
                }
            }
        }, new android.content.IntentFilter("fr.nzosifou.ultimatesmarttube.INSTALL"));
        query(it);
    }

    /** Appli déjà ouverte (singleTask) : nouvelle recherche transmise par l'Assistant. */
    @Override protected void onNewIntent(Intent i) {
        super.onNewIntent(i);
        setIntent(i);
        query(i);
        open(i);
    }

    static native void op(String id);

    /** Meilleur format vidéo décodé en matériel (AV1, sinon VP9, sinon H.264), sa définition et sa cadence
     *  maximales, et l'écran HDR ou non. Résultat gardé par version du système (hw.txt : la liste des décodeurs
     *  ne change qu'avec une mise à jour) : la recherche ne se fait qu'au premier lancement. */
    String hwCaps(String files) {
        java.io.File f = new java.io.File(files, "hw.txt");
        String fp = android.os.Build.FINGERPRINT;
        try {
            java.io.BufferedReader r = new java.io.BufferedReader(new java.io.FileReader(f));
            String a = r.readLine(), b = r.readLine();
            r.close();
            if (fp.equals(a) && b != null) return b;
        } catch (Exception e) {}
        String codec = "avc1";
        int h = 1080, fps = 30;
        boolean hdr = false;
        try {
            android.media.MediaCodecInfo[] all = new android.media.MediaCodecList(android.media.MediaCodecList.REGULAR_CODECS).getCodecInfos();
            String[][] ms = {{"video/av01", "av01"}, {"video/x-vnd.on2.vp9", "vp9"}, {"video/avc", "avc1"}};
            int[][] sz = {{3840, 2160}, {2560, 1440}, {1920, 1080}, {1280, 720}};
            search:
            for (String[] m : ms) {
                int bh = 0, bf = 0;
                for (android.media.MediaCodecInfo ci : all) {
                    if (ci.isEncoder()) continue;
                    // décodeurs logiciels (Google / Android) : trop lents pour la 4K, pas recommandés
                    String n = ci.getName().toLowerCase(java.util.Locale.ROOT);
                    if (n.startsWith("omx.google.") || n.startsWith("c2.android.") || n.contains(".sw.") || n.endsWith(".sw")) continue;
                    for (String t : ci.getSupportedTypes()) {
                        if (!t.equalsIgnoreCase(m[0])) continue;
                        android.media.MediaCodecInfo.VideoCapabilities v = ci.getCapabilitiesForType(t).getVideoCapabilities();
                        if (v == null) continue;
                        for (int[] z : sz) {
                            if (!v.isSizeSupported(z[0], z[1])) continue;
                            int fr = v.areSizeAndRateSupported(z[0], z[1], 60) ? 60 : v.areSizeAndRateSupported(z[0], z[1], 30) ? 30 : 0;
                            if (fr > 0 && (z[1] > bh || (z[1] == bh && fr > bf))) { bh = z[1]; bf = fr; }
                            if (fr > 0) break;
                        }
                    }
                }
                if (bh > 0) { codec = m[1]; h = bh; fps = bf; break search; }
            }
            android.view.Display d = getWindowManager().getDefaultDisplay();
            android.view.Display.HdrCapabilities hc = d.getHdrCapabilities();
            hdr = hc != null && hc.getSupportedHdrTypes().length > 0;
        } catch (Throwable e) {}
        String res = "codec=" + codec + ";h=" + h + ";fps=" + fps + ";hdr=" + (hdr ? 1 : 0);
        try {
            java.io.FileWriter w = new java.io.FileWriter(f);
            w.write(fp + "\n" + res + "\n");
            w.close();
        } catch (Exception e) {}
        return res;
    }

    /** Vidéo demandée par Android TV (« Continuer à regarder », notification) : extra « wn ». */
    static void open(Intent i) {
        String w = i == null ? null : i.getStringExtra("wn");
        if (w != null) {
            i.removeExtra("wn");
            op(w);
        }
    }

    /** Rangée « Continuer à regarder » de l'accueil d'Android TV (Watch Next) : lignes « id TAB titre TAB
     *  position_ms TAB durée_ms TAB date_ms ». Les anciennes entrées de l'appli sont remplacées. */
    static void wn(final String data) {
        final Context c = me != null ? me : S.me;
        if (c == null || android.os.Build.VERSION.SDK_INT < 26) return;
        new Thread(new Runnable() {
            public void run() {
                try {
                    android.content.ContentResolver cr = c.getContentResolver();
                    android.net.Uri u = android.media.tv.TvContract.WatchNextPrograms.CONTENT_URI;
                    cr.delete(u, null, null);
                    for (String l : data.split("\n")) {
                        String[] f = l.split("\t");
                        if (f.length < 5) continue;
                        android.content.ContentValues v = new android.content.ContentValues();
                        v.put(android.media.tv.TvContract.WatchNextPrograms.COLUMN_TYPE, android.media.tv.TvContract.WatchNextPrograms.TYPE_CLIP);
                        v.put(android.media.tv.TvContract.WatchNextPrograms.COLUMN_WATCH_NEXT_TYPE, android.media.tv.TvContract.WatchNextPrograms.WATCH_NEXT_TYPE_CONTINUE);
                        v.put(android.media.tv.TvContract.WatchNextPrograms.COLUMN_TITLE, f[1]);
                        v.put(android.media.tv.TvContract.WatchNextPrograms.COLUMN_POSTER_ART_URI, "https://i.ytimg.com/vi/" + f[0] + "/hqdefault.jpg");
                        v.put(android.media.tv.TvContract.WatchNextPrograms.COLUMN_POSTER_ART_ASPECT_RATIO, android.media.tv.TvContract.WatchNextPrograms.ASPECT_RATIO_16_9);
                        v.put(android.media.tv.TvContract.WatchNextPrograms.COLUMN_LAST_PLAYBACK_POSITION_MILLIS, Integer.parseInt(f[2]));
                        v.put(android.media.tv.TvContract.WatchNextPrograms.COLUMN_DURATION_MILLIS, Integer.parseInt(f[3]));
                        v.put(android.media.tv.TvContract.WatchNextPrograms.COLUMN_LAST_ENGAGEMENT_TIME_UTC_MILLIS, Long.parseLong(f[4]));
                        v.put(android.media.tv.TvContract.WatchNextPrograms.COLUMN_INTERNAL_PROVIDER_ID, f[0]);
                        Intent i = new Intent(c, A.class);
                        i.putExtra("wn", f[0]);
                        v.put(android.media.tv.TvContract.WatchNextPrograms.COLUMN_INTENT_URI, i.toUri(Intent.URI_INTENT_SCHEME));
                        cr.insert(u, v);
                    }
                } catch (Exception e) {
                    android.util.Log.w("ut", "Continuer à regarder : " + e);
                }
            }
        }).start();
    }

    /** Chaînes de l'appli sur l'écran d'accueil d'Android TV (« Continuer à regarder », « Recommandations »…) :
     *  blocs « #clé TAB nom » puis les vidéos « id TAB titre TAB durée_ms TAB position_ms ». Chaque chaîne est
     *  créée une fois (identifiant gardé), ses vidéos sont remplacées à chaque envoi. */
    static void ch(final String data) {
        final Context c = me != null ? me : S.me;
        if (c == null || android.os.Build.VERSION.SDK_INT < 26) return;
        new Thread(new Runnable() {
            public void run() {
                synchronized (A.class) {
                    try {
                        chRun(c, data);
                    } catch (Exception e) {
                        android.util.Log.w("ut", "chaînes de l'accueil : " + e);
                    }
                }
            }
        }).start();
    }

    static void chRun(Context c, String data) throws Exception {
        android.content.ContentResolver cr = c.getContentResolver();
        android.content.SharedPreferences sp = c.getSharedPreferences("ch", 0);
        long id = -1;
        for (String l : data.split("\n")) {
            if (l.startsWith("#")) {
                String[] f = l.substring(1).split("\t");
                if (f.length < 2) { id = -1; continue; }
                String key = f[0];
                id = sp.getLong(key, -1);
                if (id >= 0) {
                    android.database.Cursor q = cr.query(android.media.tv.TvContract.buildChannelUri(id), new String[]{"_id"}, null, null, null);
                    boolean ok = q != null && q.moveToFirst();
                    if (q != null) q.close();
                    if (!ok) id = -1;
                }
                android.content.ContentValues v = new android.content.ContentValues();
                v.put(android.media.tv.TvContract.Channels.COLUMN_TYPE, android.media.tv.TvContract.Channels.TYPE_PREVIEW);
                v.put(android.media.tv.TvContract.Channels.COLUMN_DISPLAY_NAME, f[1]);
                v.put(android.media.tv.TvContract.Channels.COLUMN_INTERNAL_PROVIDER_ID, key);
                Intent i = new Intent(c, A.class);
                i.putExtra("wn", "sec:" + key);
                v.put(android.media.tv.TvContract.Channels.COLUMN_APP_LINK_INTENT_URI, i.toUri(Intent.URI_INTENT_SCHEME));
                if (id < 0) {
                    android.net.Uri u = cr.insert(android.media.tv.TvContract.Channels.CONTENT_URI, v);
                    if (u == null) continue;
                    id = android.content.ContentUris.parseId(u);
                    sp.edit().putLong(key, id).apply();
                    logo(c, id);
                    try {
                        android.media.tv.TvContract.requestChannelBrowsable(c, id);
                    } catch (Exception e) {
                        android.util.Log.w("ut", "chaîne « " + f[1] + " » : " + e);
                    }
                } else {
                    cr.update(android.media.tv.TvContract.buildChannelUri(id), v, null, null);
                }
                cr.delete(android.media.tv.TvContract.buildPreviewProgramsUriForChannel(id), null, null);
                continue;
            }
            String[] f = l.split("\t");
            if (id < 0 || f.length < 4) continue;
            android.content.ContentValues v = new android.content.ContentValues();
            v.put(android.media.tv.TvContract.PreviewPrograms.COLUMN_CHANNEL_ID, id);
            v.put(android.media.tv.TvContract.PreviewPrograms.COLUMN_TYPE, android.media.tv.TvContract.PreviewPrograms.TYPE_CLIP);
            v.put(android.media.tv.TvContract.PreviewPrograms.COLUMN_TITLE, f[1]);
            v.put(android.media.tv.TvContract.PreviewPrograms.COLUMN_POSTER_ART_URI, "https://i.ytimg.com/vi/" + f[0] + "/hqdefault.jpg");
            v.put(android.media.tv.TvContract.PreviewPrograms.COLUMN_POSTER_ART_ASPECT_RATIO, android.media.tv.TvContract.PreviewPrograms.ASPECT_RATIO_16_9);
            v.put(android.media.tv.TvContract.PreviewPrograms.COLUMN_INTERNAL_PROVIDER_ID, f[0]);
            long d = Long.parseLong(f[2]), p = Long.parseLong(f[3]);
            if (d > 0) v.put(android.media.tv.TvContract.PreviewPrograms.COLUMN_DURATION_MILLIS, (int) d);
            if (p > 0) v.put(android.media.tv.TvContract.PreviewPrograms.COLUMN_LAST_PLAYBACK_POSITION_MILLIS, (int) p);
            Intent i = new Intent(c, A.class);
            i.putExtra("wn", f[0]);
            v.put(android.media.tv.TvContract.PreviewPrograms.COLUMN_INTENT_URI, i.toUri(Intent.URI_INTENT_SCHEME));
            cr.insert(android.media.tv.TvContract.PreviewPrograms.CONTENT_URI, v);
        }
    }

    /** Logo d'une chaîne : l'icône de l'appli. */
    static void logo(Context c, long id) {
        try {
            android.graphics.drawable.Drawable d = c.getPackageManager().getApplicationIcon(c.getPackageName());
            android.graphics.Bitmap b = android.graphics.Bitmap.createBitmap(192, 192, android.graphics.Bitmap.Config.ARGB_8888);
            android.graphics.Canvas cv = new android.graphics.Canvas(b);
            d.setBounds(0, 0, 192, 192);
            d.draw(cv);
            java.io.OutputStream os = c.getContentResolver().openOutputStream(android.media.tv.TvContract.buildChannelLogoUri(id));
            b.compress(android.graphics.Bitmap.CompressFormat.PNG, 100, os);
            os.close();
        } catch (Exception e) {
            android.util.Log.w("ut", "logo de chaîne : " + e);
        }
    }

    /** Notification d'une nouvelle vidéo des abonnements (OK : la vidéo s'ouvre dans l'appli). */
    static void notif(String id, String title, String text) {
        Context c = me != null ? me : S.me;
        if (c == null || android.os.Build.VERSION.SDK_INT < 26) return;
        try {
            android.app.NotificationManager nm = (android.app.NotificationManager) c.getSystemService(Context.NOTIFICATION_SERVICE);
            nm.createNotificationChannel(new android.app.NotificationChannel("new", "Nouvelles vidéos", android.app.NotificationManager.IMPORTANCE_HIGH));
            Intent i = new Intent(c, A.class);
            i.putExtra("wn", id);
            i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_SINGLE_TOP);
            android.app.PendingIntent pi = android.app.PendingIntent.getActivity(c, id.hashCode(), i, android.app.PendingIntent.FLAG_UPDATE_CURRENT | 0x04000000);
            android.app.Notification n = new android.app.Notification.Builder(c, "new")
                .setContentTitle(title)
                .setContentText(text)
                .setStyle(new android.app.Notification.BigTextStyle().bigText(text))
                .setSmallIcon(c.getApplicationInfo().icon)
                .setContentIntent(pi)
                .setAutoCancel(true)
                .build();
            nm.notify(id.hashCode(), n);
        } catch (Exception e) {
            android.util.Log.w("ut", "notification : " + e);
        }
    }

    static void query(Intent i) {
        if (i == null) return;
        String a = i.getAction();
        if (Intent.ACTION_SEARCH.equals(a) || "com.google.android.gms.actions.SEARCH_ACTION".equals(a)) {
            String q = i.getStringExtra(android.app.SearchManager.QUERY);
            if (q != null && !q.trim().isEmpty()) vq(q.trim());
        }
    }

    /** Ouvre (texte actuel de la recherche) ou ferme le clavier du système. */
    static void ime(final int on, final String t) {
        final A a = me;
        if (a == null) return;
        a.runOnUiThread(new Runnable() {
            public void run() {
                android.view.inputmethod.InputMethodManager im = (android.view.inputmethod.InputMethodManager) a.getSystemService(Context.INPUT_METHOD_SERVICE);
                if (on >= 1) {
                    // 2 : saisie d'une adresse (serveur) : clavier d'adresse, touche « OK » ; 1 : recherche
                    // 3 : saisie libre (mot-clé de la liste noire) : clavier texte, touche « OK »
                    // 4 : phrase de passe (clavier de mot de passe, rien de proposé ni retenu)
                    int ty = android.text.InputType.TYPE_CLASS_TEXT | (on == 2 ? android.text.InputType.TYPE_TEXT_VARIATION_URI : on == 3 ? android.text.InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS : on == 4 ? android.text.InputType.TYPE_TEXT_VARIATION_PASSWORD : android.text.InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
                    int act = on >= 2 ? android.view.inputmethod.EditorInfo.IME_ACTION_DONE : android.view.inputmethod.EditorInfo.IME_ACTION_SEARCH;
                    if (a.et.getInputType() != ty) a.et.setInputType(ty);
                    a.et.setImeOptions(act | android.view.inputmethod.EditorInfo.IME_FLAG_NO_EXTRACT_UI | android.view.inputmethod.EditorInfo.IME_FLAG_NO_FULLSCREEN);
                    im.restartInput(a.et);
                    a.etQuiet = true;
                    a.et.setText(t == null ? "" : t);
                    a.et.setSelection(a.et.getText().length());
                    a.etQuiet = false;
                    a.et.setFocusable(true);
                    a.et.setFocusableInTouchMode(true);
                    a.et.requestFocus();
                    im.showSoftInput(a.et, android.view.inputmethod.InputMethodManager.SHOW_FORCED);
                } else {
                    im.hideSoftInputFromWindow(a.et.getWindowToken(), 0);
                    a.et.clearFocus();
                    a.et.setFocusable(false);
                }
            }
        });
    }

    /** Clavier fermé (1 : Rechercher, 0 : Retour) : les touches reviennent à l'appli. */
    void imeClosed(int st) {
        android.view.inputmethod.InputMethodManager im = (android.view.inputmethod.InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
        im.hideSoftInputFromWindow(et.getWindowToken(), 0);
        et.clearFocus();
        et.setFocusable(false);
        kd(st);
    }

    /** Touche Rechercher d'Android : notre recherche vocale. */
    @Override public boolean onSearchRequested() {
        vo(-3, "", 0f);
        return true;
    }

    static android.speech.SpeechRecognizer sr;

    /** Démarre (1) ou arrête (0) l'écoute : reconnaissance de la TV (Google), en français, textes partiels. */
    static void voice(final int on) {
        final A a = me;
        if (a == null) return;
        a.runOnUiThread(new Runnable() {
            public void run() {
                if (on == 0) {
                    if (sr != null) sr.cancel();
                    return;
                }
                if (a.checkSelfPermission(android.Manifest.permission.RECORD_AUDIO) != android.content.pm.PackageManager.PERMISSION_GRANTED) {
                    vo(-2, "", 0f);
                    a.requestPermissions(new String[] { android.Manifest.permission.RECORD_AUDIO }, 7);
                    return;
                }
                if (!android.speech.SpeechRecognizer.isRecognitionAvailable(a)) {
                    vo(-1, "indisponible", 0f);
                    return;
                }
                if (sr == null) {
                    sr = android.speech.SpeechRecognizer.createSpeechRecognizer(a);
                    sr.setRecognitionListener(new android.speech.RecognitionListener() {
                        public void onReadyForSpeech(Bundle p) { vo(1, "", 0f); }
                        public void onBeginningOfSpeech() { vo(2, "", 0f); }
                        public void onRmsChanged(float db) { vo(6, "", db); }
                        public void onBufferReceived(byte[] b) {}
                        public void onEndOfSpeech() { vo(5, "", 0f); }
                        public void onError(int e) { vo(-1, String.valueOf(e), 0f); }
                        public void onResults(Bundle r) { vo(4, first(r), 0f); }
                        public void onPartialResults(Bundle r) { vo(3, first(r), 0f); }
                        public void onEvent(int t, Bundle p) {}
                    });
                }
                Intent i = new Intent(android.speech.RecognizerIntent.ACTION_RECOGNIZE_SPEECH);
                i.putExtra(android.speech.RecognizerIntent.EXTRA_LANGUAGE_MODEL, android.speech.RecognizerIntent.LANGUAGE_MODEL_WEB_SEARCH);
                i.putExtra(android.speech.RecognizerIntent.EXTRA_LANGUAGE, "fr-FR");
                i.putExtra(android.speech.RecognizerIntent.EXTRA_PARTIAL_RESULTS, true);
                i.putExtra(android.speech.RecognizerIntent.EXTRA_MAX_RESULTS, 1);
                i.putExtra(android.speech.RecognizerIntent.EXTRA_CALLING_PACKAGE, a.getPackageName());
                sr.startListening(i);
            }
        });
    }

    static String first(Bundle r) {
        java.util.ArrayList<String> l = r == null ? null : r.getStringArrayList(android.speech.SpeechRecognizer.RESULTS_RECOGNITION);
        return l == null || l.isEmpty() ? "" : l.get(0);
    }

    @Override public void onRequestPermissionsResult(int code, String[] p, int[] res) {
        // micro autorisé : on lance l'écoute demandée
        if (code == 7 && res.length > 0 && res[0] == android.content.pm.PackageManager.PERMISSION_GRANTED) voice(1);
        else if (code == 7) vo(-1, "permission", 0f);
    }

    /** Version installée (versionCode). */
    static int ver() {
        try { return me.getPackageManager().getPackageInfo(me.getPackageName(), 0).versionCode; } catch (Exception e) { return 0; }
    }

    /** Installe l'APK `path` (même signature exigée par Android) ; Android affiche sa confirmation. */
    static void inst(final String path) {
        final A a = me;
        if (a == null) return;
        try {
            android.content.pm.PackageInstaller pi = a.getPackageManager().getPackageInstaller();
            android.content.pm.PackageInstaller.SessionParams sp = new android.content.pm.PackageInstaller.SessionParams(android.content.pm.PackageInstaller.SessionParams.MODE_FULL_INSTALL);
            sp.setAppPackageName(a.getPackageName());
            int id = pi.createSession(sp);
            android.content.pm.PackageInstaller.Session s = pi.openSession(id);
            java.io.File f = new java.io.File(path);
            java.io.OutputStream o = s.openWrite("ut", 0, f.length());
            java.io.InputStream in = new java.io.FileInputStream(f);
            byte[] buf = new byte[1 << 16];
            int n;
            while ((n = in.read(buf)) > 0) o.write(buf, 0, n);
            in.close();
            s.fsync(o);
            o.close();
            Intent r = new Intent("fr.nzosifou.ultimatesmarttube.INSTALL").setPackage(a.getPackageName());
            android.app.PendingIntent pend = android.app.PendingIntent.getBroadcast(a, 2, r, android.app.PendingIntent.FLAG_UPDATE_CURRENT);
            s.commit(pend.getIntentSender());
            s.close();
        } catch (Exception e) {
            android.util.Log.i("ut", "mise à jour : " + e);
        }
    }

    @Override public boolean onKeyDown(int code, KeyEvent e) {
        return k(code, true, e.getRepeatCount()) || super.onKeyDown(code, e);
    }
    @Override public boolean onKeyUp(int code, KeyEvent e) {
        return k(code, false, 0) || super.onKeyUp(code, e);
    }

    @Override protected void onStop() { x(); super.onStop(); }

    /** Identifiant persistant de cette TV (multi-comptes côté serveur). */
    String dev() { return devOf(this); }

    /** Cœur Rust lancé sans écran (service du cast, au démarrage de la TV). */
    static void boot(Context c) {
        String tn = null;
        try { tn = android.provider.Settings.Global.getString(c.getContentResolver(), "device_name"); } catch (Exception e) {}
        nm((tn == null ? "" : tn) + "|" + android.os.Build.MANUFACTURER + " " + android.os.Build.MODEL);
        i(c.getFilesDir().getPath(), null, devOf(c), null, null);
    }

    /** Appli au premier plan (vidéo reçue d'un téléphone). Android 10 : permission « par-dessus d'autres applis ». */
    static void front() {
        Context c = me != null ? me : S.me;
        if (c == null) return;
        try {
            Intent i = new Intent(c, A.class);
            i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_REORDER_TO_FRONT | Intent.FLAG_ACTIVITY_SINGLE_TOP);
            c.startActivity(i);
        } catch (Exception e) {
            android.util.Log.w("ut", "premier plan : " + e);
        }
    }

    static String devOf(Context c) {
        android.content.SharedPreferences p = c.getSharedPreferences("u", MODE_PRIVATE);
        String d = p.getString("dev", null);
        if (d == null) { d = java.util.UUID.randomUUID().toString().replace("-", "").substring(0, 16); p.edit().putString("dev", d).apply(); }
        return d;
    }

    /** Écran gardé allumé pendant la lecture (sinon l'économiseur d'Android se lance en pleine vidéo). */
    static void keep(final int on) {
        final A a = me;
        if (a == null) return;
        a.runOnUiThread(new Runnable() {
            public void run() {
                if (on != 0) a.getWindow().addFlags(android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                else a.getWindow().clearFlags(android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
            }
        });
    }

    /** Volume de la TV (son multimédia) en % : réglé depuis le téléphone pendant un cast, barre de volume d'Android. */
    static void vol(final int pct) {
        final A a = me;
        if (a == null) return;
        android.media.AudioManager am = (android.media.AudioManager) a.getSystemService(Context.AUDIO_SERVICE);
        int max = am.getStreamMaxVolume(android.media.AudioManager.STREAM_MUSIC);
        am.setStreamVolume(android.media.AudioManager.STREAM_MUSIC, Math.round(pct * max / 100f), android.media.AudioManager.FLAG_SHOW_UI);
    }

    /** Volume multimédia de la TV en % (pour le téléphone pendant un cast). */
    static int gv() {
        Context c = me != null ? me : S.me;
        if (c == null) return -1;
        android.media.AudioManager am = (android.media.AudioManager) c.getSystemService(Context.AUDIO_SERVICE);
        int max = am.getStreamMaxVolume(android.media.AudioManager.STREAM_MUSIC);
        return max <= 0 ? -1 : Math.round(am.getStreamVolume(android.media.AudioManager.STREAM_MUSIC) * 100f / max);
    }

    /** Écran gardé allumé pendant la lecture uniquement (la veille de la TV reste possible sur l'accueil). */
    static void ko(final int on) {
        final A a = me;
        if (a != null) a.runOnUiThread(new Runnable() {
            public void run() { if (a.vid != null) a.vid.setKeepScreenOn(on == 1); }
        });
    }

    /** Vidéo réduite / plein écran (fiche, commentaires) : translation + échelle animées par le compositeur,
     *  courbe DecelerateInterpolator(1.5) = 1-(1-t)^3, reproduite côté Rust pour le masque arrondi. */
    static void vr(final int x, final int y, final int w, final int h, final int ms) {
        final A a = me;
        if (a != null) a.runOnUiThread(new Runnable() {
            public void run() {
                SurfaceView v = a.vid;
                int W = v.getWidth(), H = v.getHeight();
                if (W == 0 || H == 0) return;
                // coordonnées reçues dans le repère 1920×1080 de l'interface
                float kx = W / 1920f, ky = H / 1080f;
                v.setPivotX(0f);
                v.setPivotY(0f);
                if (anim != null) anim.cancel();
                // ViewPropertyAnimator ne déplace la surface vidéo qu'à la fin sur Android 10 :
                // on pose les propriétés à chaque image (chaque appel relance le placement de la surface)
                final float tx0 = v.getTranslationX(), ty0 = v.getTranslationY(), sx0 = v.getScaleX(), sy0 = v.getScaleY();
                final float tx1 = x * kx, ty1 = y * ky, sx1 = w / 1920f, sy1 = h / 1080f;
                if (ms <= 0) {
                    v.setTranslationX(tx1); v.setTranslationY(ty1); v.setScaleX(sx1); v.setScaleY(sy1);
                    return;
                }
                final SurfaceView vv = v;
                anim = android.animation.ValueAnimator.ofFloat(0f, 1f);
                anim.setDuration(ms);
                anim.setInterpolator(new android.view.animation.DecelerateInterpolator(1.5f));
                anim.addUpdateListener(new android.animation.ValueAnimator.AnimatorUpdateListener() {
                    public void onAnimationUpdate(android.animation.ValueAnimator va) {
                        float f = (Float) va.getAnimatedValue();
                        vv.setTranslationX(tx0 + (tx1 - tx0) * f);
                        vv.setTranslationY(ty0 + (ty1 - ty0) * f);
                        vv.setScaleX(sx0 + (sx1 - sx0) * f);
                        vv.setScaleY(sy0 + (sy1 - sy0) * f);
                    }
                });
                anim.start();
            }
        });
    }

    static android.animation.ValueAnimator anim;

    /** Redémarre l'appli (après déconnexion : écran de connexion). */
    static void rs() {
        final A a = me;
        if (a == null) return;
        Intent i = a.getPackageManager().getLaunchIntentForPackage(a.getPackageName());
        if (i == null) i = new Intent(a, A.class);
        i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TASK);
        android.app.PendingIntent pi = android.app.PendingIntent.getActivity(a, 1, i, android.app.PendingIntent.FLAG_CANCEL_CURRENT);
        ((android.app.AlarmManager) a.getSystemService(Context.ALARM_SERVICE)).set(android.app.AlarmManager.RTC, System.currentTimeMillis() + 400, pi);
        System.exit(0);
    }

    /** Recrée la surface vidéo (sa file de tampons garde parfois la mémoire 4K d'un décodeur qui a échoué). */
    static void vre() {
        final A a = me;
        if (a != null) a.runOnUiThread(new Runnable() {
            public void run() {
                a.vid.setVisibility(android.view.View.GONE);
                a.vid.postDelayed(new Runnable() {
                    public void run() { a.vid.setVisibility(android.view.View.VISIBLE); }
                }, 150);
            }
        });
    }

    // --- AudioTrack HW_AV_SYNC (lecture tunneled), appelé depuis Rust ---
    static int sid() {
        return ((AudioManager) me.getSystemService(Context.AUDIO_SERVICE)).generateAudioSessionId();
    }
    static int ao(int rate, int ch, int sid) {
        int mask = ch == 1 ? AudioFormat.CHANNEL_OUT_MONO : AudioFormat.CHANNEL_OUT_STEREO;
        AudioAttributes aa = new AudioAttributes.Builder()
            .setUsage(AudioAttributes.USAGE_MEDIA)
            .setContentType(AudioAttributes.CONTENT_TYPE_MOVIE)
            .setFlags(AudioAttributes.FLAG_HW_AV_SYNC).build();
        AudioFormat af = new AudioFormat.Builder().setSampleRate(rate).setChannelMask(mask)
            .setEncoding(AudioFormat.ENCODING_PCM_16BIT).build();
        int bs = AudioTrack.getMinBufferSize(rate, mask, AudioFormat.ENCODING_PCM_16BIT) * 4;
        at = new AudioTrack(aa, af, bs, AudioTrack.MODE_STREAM, sid);
        return sid;
    }
    static int aw(ByteBuffer b, int n, long tsNs, int blocking) {
        return at.write(b, n, blocking == 1 ? AudioTrack.WRITE_BLOCKING : AudioTrack.WRITE_NON_BLOCKING, tsNs);
    }
    static void ap(int play) { if (play == 1) at.play(); else at.pause(); }
    static long apos() {
        AudioTimestamp t = new AudioTimestamp();
        return at != null && at.getTimestamp(t) ? t.framePosition : -1;
    }
    static void ar() {
        if (at != null) { at.pause(); at.flush(); at.release(); at = null; }
    }
}
