package app.aerimusic.android;

import android.app.*;
import android.content.*;
import android.media.*;
import android.media.session.*;
import android.os.*;
import org.json.*;

public final class PlayerService extends Service {
    private static native void command(int action, long position);
    private static final String CHANNEL = "playback";
    private static PlayerService active;
    private static String title = "", artist = "", album = "";
    private static long duration, position;
    private static boolean playing;
    private MediaSession session;
    private AudioFocusRequest focus;
    private AudioManager manager;
    private boolean focused;
    private final BroadcastReceiver unplug = new BroadcastReceiver() {
        public void onReceive(Context c, Intent i) {
            if (playing && AudioManager.ACTION_AUDIO_BECOMING_NOISY.equals(i.getAction())) command(0, 0);
        }
    };

    static void update(Context context, String data) {
        if (data.isEmpty()) {
            playing = false;
            title = "";
            context.stopService(new Intent(context, PlayerService.class));
            return;
        }
        try {
            JSONObject state = new JSONObject(data);
            if (state.has("title")) {
                title = state.getString("title");
                artist = state.optString("artist");
                album = state.optString("album", "");
                duration = state.optLong("duration", -1);
            } else {
                playing = state.getBoolean("playing");
                position = state.getLong("position");
            }
            if (active != null) active.refresh();
            else if (playing) context.startForegroundService(new Intent(context, PlayerService.class));
        } catch (JSONException | RuntimeException e) {
            android.util.Log.w(CHANNEL, "Media session unavailable", e);
        }
    }

    @Override public void onCreate() {
        super.onCreate();
        active = this;
        manager = getSystemService(AudioManager.class);
        focus = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
            .setAudioAttributes(new AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA)
                .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build())
            .setOnAudioFocusChangeListener(change -> {
                if (change < 0 && playing) { command(0, 0); paused(); }
            }).build();
        session = new MediaSession(this, "Aeri");
        session.setCallback(new MediaSession.Callback() {
            @Override public void onPause() { command(0, 0); paused(); }
            @Override public void onPlay() { command(1, 0); playing = true; refresh(); }
            @Override public void onSkipToNext() { command(2, 0); }
            @Override public void onSkipToPrevious() { command(3, 0); }
            @Override public void onSeekTo(long ms) { command(4, ms); }
        });
        session.setActive(true);
        getSystemService(NotificationManager.class).createNotificationChannel(
            new NotificationChannel(CHANNEL, "Aeri", NotificationManager.IMPORTANCE_LOW));
        IntentFilter filter = new IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY);
        if (Build.VERSION.SDK_INT >= 33) registerReceiver(unplug, filter, RECEIVER_NOT_EXPORTED);
        else registerReceiver(unplug, filter);
    }

    private void paused() {
        playing = false;
        refresh();
    }

    @Override public int onStartCommand(Intent intent, int flags, int id) {
        refresh();
        return START_NOT_STICKY;
    }

    private void refresh() {
        session.setMetadata(new MediaMetadata.Builder()
            .putString(MediaMetadata.METADATA_KEY_TITLE, title)
            .putString(MediaMetadata.METADATA_KEY_ARTIST, artist)
            .putString(MediaMetadata.METADATA_KEY_ALBUM, album)
            .putLong(MediaMetadata.METADATA_KEY_DURATION, duration).build());
        session.setPlaybackState(new PlaybackState.Builder()
            .setActions(PlaybackState.ACTION_PLAY | PlaybackState.ACTION_PAUSE | PlaybackState.ACTION_PLAY_PAUSE |
                PlaybackState.ACTION_SKIP_TO_NEXT | PlaybackState.ACTION_SKIP_TO_PREVIOUS | PlaybackState.ACTION_SEEK_TO)
            .setState(playing ? PlaybackState.STATE_PLAYING : PlaybackState.STATE_PAUSED, position, playing ? 1f : 0f).build());
        PendingIntent open = PendingIntent.getActivity(this, 0, new Intent(this, AeriActivity.class), PendingIntent.FLAG_IMMUTABLE);
        startForeground(1, new Notification.Builder(this, CHANNEL).setSmallIcon(R.drawable.icon)
            .setContentTitle(title).setContentText(artist).setContentIntent(open)
            .setStyle(new Notification.MediaStyle().setMediaSession(session.getSessionToken())).build());
        if (playing && !focused) {
            focused = manager.requestAudioFocus(focus) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED;
            if (!focused) { command(0, 0); paused(); }
        } else if (!playing && focused) {
            manager.abandonAudioFocusRequest(focus);
            focused = false;
        }
    }

    @Override public IBinder onBind(Intent intent) { return null; }

    @Override public void onDestroy() {
        active = null;
        unregisterReceiver(unplug);
        if (focused) manager.abandonAudioFocusRequest(focus);
        session.release();
        super.onDestroy();
    }
}
