package u.t;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.media.AudioAttributes;
import android.media.AudioFormat;
import android.media.AudioManager;
import android.media.AudioTimestamp;
import android.media.AudioTrack;
import android.os.Bundle;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import java.nio.ByteBuffer;

public final class A extends Activity implements SurfaceHolder.Callback {
    static { System.loadLibrary("ut"); }
    static native void s(Surface s, String v, String a, String srv, String dev, boolean tunnel);
    static native void x();

    static A me;
    static AudioTrack at;

    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        me = this;
        SurfaceView v = new SurfaceView(this);
        v.setKeepScreenOn(true);
        v.getHolder().addCallback(this);
        setContentView(v);
    }
    @Override public void surfaceCreated(SurfaceHolder h) {
        Intent i = getIntent();
        String id = i.getStringExtra("id");
        s(h.getSurface(), id != null ? id : i.getStringExtra("v"), i.getStringExtra("a"), i.getStringExtra("srv"), dev(), !i.getBooleanExtra("nt", false));
    }
    /** Identifiant persistant de cette TV (multi-comptes côté serveur). */
    String dev() {
        android.content.SharedPreferences p = getSharedPreferences("u", MODE_PRIVATE);
        String d = p.getString("dev", null);
        if (d == null) { d = java.util.UUID.randomUUID().toString().replace("-", "").substring(0, 16); p.edit().putString("dev", d).apply(); }
        return d;
    }
    @Override public void surfaceChanged(SurfaceHolder h, int f, int w, int hh) {}
    @Override public void surfaceDestroyed(SurfaceHolder h) { x(); }

    // --- AudioTrack HW_AV_SYNC (lecture tunneled), appelé depuis Rust ---
    static int ao(int rate, int ch) {
        AudioManager am = (AudioManager) me.getSystemService(Context.AUDIO_SERVICE);
        int sid = am.generateAudioSessionId();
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
