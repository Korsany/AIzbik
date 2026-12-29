package ru.korsany.aizbik;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.media.MediaMetadata;
import android.media.session.MediaSession;
import android.media.session.PlaybackState;
import android.os.Build;
import android.os.IBinder;

import java.io.File;

public class PlaybackService extends Service {
    public static final String CHANNEL_ID = "aizbik_playback";
    public static final int NOTIF_ID = 101;
    public static final String ACTION_UPDATE = "ru.korsany.aizbik.UPDATE";
    public static final String ACTION_PREV = "ru.korsany.aizbik.PREV";
    public static final String ACTION_TOGGLE = "ru.korsany.aizbik.TOGGLE";
    public static final String ACTION_NEXT = "ru.korsany.aizbik.NEXT";

    private MediaSession mediaSession;
    private String lastTitle = "AIzbik";
    private String lastArtist = "";
    private String lastCover = "";
    private boolean lastPlaying = false;

    private static native void nativeMediaAction(int action);

    @Override
    public void onCreate() {
        super.onCreate();
        createChannel();
        mediaSession = new MediaSession(this, "AIzbikSession");
        mediaSession.setCallback(new MediaSession.Callback() {
            @Override
            public void onPlay() {
                nativeMediaAction(1);
            }

            @Override
            public void onPause() {
                nativeMediaAction(2);
            }

            @Override
            public void onSkipToNext() {
                nativeMediaAction(3);
            }

            @Override
            public void onSkipToPrevious() {
                nativeMediaAction(4);
            }

            @Override
            public void onStop() {
                nativeMediaAction(5);
            }
        });
        mediaSession.setActive(true);
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        if (intent != null && intent.getAction() != null) {
            switch (intent.getAction()) {
                case ACTION_PREV:
                    nativeMediaAction(4);
                    break;
                case ACTION_TOGGLE:
                    nativeMediaAction(0);
                    break;
                case ACTION_NEXT:
                    nativeMediaAction(3);
                    break;
                case ACTION_UPDATE:
                    String t = intent.getStringExtra("title");
                    String a = intent.getStringExtra("artist");
                    String c = intent.getStringExtra("coverPath");
                    lastTitle = (t != null && !t.isEmpty()) ? t : "AIzbik";
                    lastArtist = (a != null) ? a : "";
                    lastCover = (c != null) ? c : "";
                    lastPlaying = intent.getBooleanExtra("playing", false);
                    refreshNotification();
                    break;
            }
        }
        return START_STICKY;
    }

    private void createChannel() {
        if (Build.VERSION.SDK_INT >= 26) {
            NotificationChannel ch = new NotificationChannel(
                CHANNEL_ID,
                "Воспроизведение AIzbik",
                NotificationManager.IMPORTANCE_LOW
            );
            ch.setShowBadge(false);
            ch.setLockscreenVisibility(Notification.VISIBILITY_PUBLIC);
            NotificationManager nm = getSystemService(NotificationManager.class);
            if (nm != null) {
                nm.createNotificationChannel(ch);
            }
        }
    }

    private PendingIntent actionIntent(String action, int reqCode) {
        Intent i = new Intent(this, PlaybackService.class);
        i.setAction(action);
        int flags = PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE;
        return PendingIntent.getService(this, reqCode, i, flags);
    }

    private void refreshNotification() {
        Bitmap cover = null;
        if (!lastCover.isEmpty()) {
            File f = new File(lastCover);
            if (f.exists()) {
                cover = BitmapFactory.decodeFile(lastCover);
            }
        }

        MediaMetadata.Builder meta = new MediaMetadata.Builder()
            .putString(MediaMetadata.METADATA_KEY_TITLE, lastTitle)
            .putString(MediaMetadata.METADATA_KEY_ARTIST, lastArtist);
        if (cover != null) {
            meta.putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, cover);
        }
        mediaSession.setMetadata(meta.build());

        long actions = PlaybackState.ACTION_PLAY
            | PlaybackState.ACTION_PAUSE
            | PlaybackState.ACTION_PLAY_PAUSE
            | PlaybackState.ACTION_SKIP_TO_NEXT
            | PlaybackState.ACTION_SKIP_TO_PREVIOUS
            | PlaybackState.ACTION_STOP;
        int state = lastPlaying ? PlaybackState.STATE_PLAYING : PlaybackState.STATE_PAUSED;
        mediaSession.setPlaybackState(
            new PlaybackState.Builder()
                .setActions(actions)
                .setState(state, PlaybackState.PLAYBACK_POSITION_UNKNOWN, lastPlaying ? 1.0f : 0.0f)
                .build()
        );

        Intent openIntent = new Intent(this, MainActivity.class);
        openIntent.setFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP | Intent.FLAG_ACTIVITY_CLEAR_TOP);
        PendingIntent contentPi = PendingIntent.getActivity(
            this, 0, openIntent, PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE
        );

        int playIcon = lastPlaying ? android.R.drawable.ic_media_pause : android.R.drawable.ic_media_play;
        String playLabel = lastPlaying ? "Пауза" : "Играть";

        Notification.Builder nb = (Build.VERSION.SDK_INT >= 26)
            ? new Notification.Builder(this, CHANNEL_ID)
            : new Notification.Builder(this);

        nb.setContentTitle(lastTitle)
            .setContentText(lastArtist)
            .setSmallIcon(android.R.drawable.ic_media_play)
            .setContentIntent(contentPi)
            .setOngoing(lastPlaying)
            .setVisibility(Notification.VISIBILITY_PUBLIC)
            .addAction(android.R.drawable.ic_media_previous, "Назад", actionIntent(ACTION_PREV, 1))
            .addAction(playIcon, playLabel, actionIntent(ACTION_TOGGLE, 2))
            .addAction(android.R.drawable.ic_media_next, "Вперёд", actionIntent(ACTION_NEXT, 3))
            .setStyle(new Notification.MediaStyle()
                .setMediaSession(mediaSession.getSessionToken())
                .setShowActionsInCompactView(0, 1, 2));

        if (cover != null) {
            nb.setLargeIcon(cover);
        }

        Notification notif = nb.build();
        try {
            startForeground(NOTIF_ID, notif);
        } catch (Exception e) {
            NotificationManager nm = getSystemService(NotificationManager.class);
            if (nm != null) {
                nm.notify(NOTIF_ID, notif);
            }
        }
    }

    @Override
    public void onDestroy() {
        if (mediaSession != null) {
            mediaSession.setActive(false);
            mediaSession.release();
        }
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
