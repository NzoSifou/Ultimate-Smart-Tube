package fr.nzosifou.ultimatesmarttube;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.Service;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.os.IBinder;

/**
 * Service de premier plan : garde l'appli en vie quand elle est fermée ou en arrière-plan, pour que le cast
 * (vidéos envoyées depuis un téléphone) reste à l'écoute. Démarré à l'ouverture de l'appli et au démarrage de la TV
 * (le cœur Rust est alors lancé sans écran ; une vidéo reçue ramène l'appli au premier plan).
 */
public final class S extends Service {
    static S me;

    @Override public IBinder onBind(Intent i) { return null; }

    @Override public int onStartCommand(Intent i, int flags, int id) {
        me = this;
        if (android.os.Build.VERSION.SDK_INT >= 26) {
            NotificationManager nm = (NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE);
            nm.createNotificationChannel(new NotificationChannel("cast", "Cast", NotificationManager.IMPORTANCE_MIN));
            Notification n = new Notification.Builder(this, "cast")
                .setContentTitle("Ultimate Smart Tube")
                .setContentText("Prêt à recevoir les vidéos du téléphone")
                .setSmallIcon(getApplicationInfo().icon)
                .build();
            startForeground(1, n);
        }
        // TV qui vient de démarrer (appli pas encore ouverte) : cœur Rust lancé sans écran, le cast écoute
        if (A.me == null) A.boot(this);
        return START_STICKY;
    }

    /** Démarrage du service (ouverture de l'appli, démarrage de la TV). */
    static void start(Context c) {
        try {
            Intent i = new Intent(c, S.class);
            if (android.os.Build.VERSION.SDK_INT >= 26) c.startForegroundService(i); else c.startService(i);
        } catch (Exception e) {
            android.util.Log.w("ut", "service du cast : " + e);
        }
    }

    /** Démarrage de la TV : service du cast. */
    public static final class Boot extends BroadcastReceiver {
        @Override public void onReceive(Context c, Intent i) {
            if (Intent.ACTION_BOOT_COMPLETED.equals(i.getAction())) start(c);
        }
    }
}
