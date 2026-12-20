package app.aerimusic.android;

import android.app.*;
import android.content.*;
import android.database.Cursor;
import android.net.Uri;
import android.os.*;
import android.provider.OpenableColumns;
import android.system.Os;
import android.view.*;
import android.webkit.*;
import android.widget.*;
import java.io.*;
import java.util.concurrent.*;
import org.json.*;

public final class AeriActivity extends NativeActivity {
    private final Object serial = new Object();
    private volatile ArrayBlockingQueue<String> pending;
    private Dialog browser;
    private final ExecutorService copies = Executors.newSingleThreadExecutor();

    @Override public void onCreate(Bundle state) {
        try {
            Os.setenv("HOME", getFilesDir().getAbsolutePath(), true);
            Os.setenv("YTM_DATA_DIR", getFilesDir().getAbsolutePath(), true);
            Os.setenv("TMPDIR", getCacheDir().getAbsolutePath(), true);
            Os.setenv("RUST_MIN_STACK", "16777216", true);
            File music = getExternalFilesDir(Environment.DIRECTORY_MUSIC);
            if (music != null) Os.setenv("YTM_MUSIC_DIR", music.getAbsolutePath(), true);
        } catch (android.system.ErrnoException e) { throw new IllegalStateException(e); }
        System.loadLibrary("aeri");
        super.onCreate(state);
    }

    @Override public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if (focused) getWindow().getDecorView().setSystemUiVisibility(
            View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY | View.SYSTEM_UI_FLAG_FULLSCREEN | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION);
    }

    // Only the app's native threads call this. Blocking operations are dispatched
    // by Aeri on worker threads and the Android main looper stays responsive.
    public String aeriRequest(String op, String value) {
        switch (op) {
            case "accent":
                if (Build.VERSION.SDK_INT < 31) return "";
                return getColor(android.R.color.system_accent1_200) + "," +
                    getColor(android.R.color.system_accent1_700);
            case "background":
                runOnUiThread(() -> moveTaskToBack(true));
                return "";
            case "display":
                runOnUiThread(() -> {
                    if ("on".equals(value)) getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                    else getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                });
                return "";
            case "error":
                runOnUiThread(() -> Toast.makeText(this, value, Toast.LENGTH_LONG).show());
                return "";
            case "open":
                runOnUiThread(() -> {
                    Uri uri = Uri.parse(value);
                    if ("https".equals(uri.getScheme()) || "http".equals(uri.getScheme())) {
                        try { startActivity(new Intent(Intent.ACTION_VIEW, uri)); }
                        catch (ActivityNotFoundException ignored) {}
                    }
                });
                return "";
            case "signout":
                runOnUiThread(() -> CookieManager.getInstance().removeAllCookies(null));
                return "";
            case "media":
                runOnUiThread(() -> PlayerService.update(this, value));
                return "";
        }
        synchronized (serial) {
            ArrayBlockingQueue<String> queue = new ArrayBlockingQueue<>(1);
            pending = queue;
            runOnUiThread(() -> {
                if (isFinishing() || isDestroyed()) { queue.offer(""); return; }
                try {
                    if (op.equals("youtube") || op.equals("spotify") || op.equals("lyrics"))
                        webDialog(op, queue);
                    else files(op, new JSONObject(value), queue);
                } catch (Exception e) {
                    queue.offer("");
                    Toast.makeText(this, e.toString(), Toast.LENGTH_LONG).show();
                }
            });
            try { return queue.take(); }
            catch (InterruptedException e) { Thread.currentThread().interrupt(); return ""; }
            finally { pending = null; }
        }
    }

    private void files(String op, JSONObject args, ArrayBlockingQueue<String> queue) throws Exception {
        if (op.equals("save") || op.equals("folder")) {
            boolean save = op.equals("save");
            File dir = getExternalFilesDir(save ? Environment.DIRECTORY_DOCUMENTS : Environment.DIRECTORY_MUSIC);
            if (dir == null) { queue.offer(""); return; }
            File target = save ? new File(dir, new File(args.getString("name")).getName()) : dir;
            new AlertDialog.Builder(this).setTitle(args.getString("title")).setMessage(target.getPath())
                .setPositiveButton(android.R.string.ok, (d, w) -> queue.offer(new JSONArray().put(target.getPath()).toString()))
                .setNegativeButton(android.R.string.cancel, (d, w) -> queue.offer(""))
                .setOnCancelListener(d -> queue.offer("")).show();
            return;
        }
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE);
        intent.setType(op.equals("files") ? "audio/*" : args.getJSONArray("extensions").toString().contains("png") ? "image/*" : "*/*");
        intent.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, op.equals("files"));
        startActivityForResult(intent, 42);
    }

    @Override protected void onActivityResult(int request, int code, Intent intent) {
        super.onActivityResult(request, code, intent);
        ArrayBlockingQueue<String> queue = pending;
        if (request != 42 || queue == null) return;
        if (code != RESULT_OK || intent == null) { queue.offer(""); return; }
        copies.execute(() -> {
            JSONArray paths = new JSONArray();
            ClipData items = intent.getClipData();
            try {
                for (int i = 0; i < (items == null ? 1 : items.getItemCount()); i++) {
                    Uri uri = items == null ? intent.getData() : items.getItemAt(i).getUri();
                    if (uri == null || !"content".equals(uri.getScheme())) continue;
                    ContentResolver resolver = getContentResolver();
                    try (Cursor cursor = resolver.query(uri, new String[]{OpenableColumns.DISPLAY_NAME}, null, null, null)) {
                        if (cursor == null || !cursor.moveToFirst()) continue;
                        String name = new File(cursor.getString(0)).getName();
                        if (name.isEmpty() || name.equals(".") || name.equals("..")) continue;
                        File dir = new File(getCacheDir(), java.util.UUID.randomUUID().toString());
                        if (!dir.mkdir()) continue;
                        File file = new File(dir, name);
                        try (InputStream in = resolver.openInputStream(uri); OutputStream out = new FileOutputStream(file)) {
                            byte[] buf = new byte[65536];
                            int n;
                            while ((n = in.read(buf)) != -1) out.write(buf, 0, n);
                        }
                        paths.put(file.getPath());
                    }
                }
            } catch (Exception e) { aeriRequest("error", e.toString()); }
            finally { queue.offer(paths.toString()); }
        });
    }

    private void webDialog(String op, ArrayBlockingQueue<String> queue) {
        boolean google = op.equals("youtube"), lyrics = op.equals("lyrics");
        String home = google ? "https://music.youtube.com/" : "https://open.spotify.com/";
        String challenge = "https://lyrics.api.dacubeking.com/challenge";
        Dialog dialog = new Dialog(this, android.R.style.Theme_Material_NoActionBar);
        browser = dialog;
        WebView view = new WebView(this);
        view.getSettings().setJavaScriptEnabled(true);
        view.getSettings().setDomStorageEnabled(true);
        view.getSettings().setAllowFileAccess(false);
        view.getSettings().setAllowContentAccess(false);
        view.setWebViewClient(new WebViewClient() {
            @Override public boolean shouldOverrideUrlLoading(WebView v, WebResourceRequest req) {
                return !"https".equals(req.getUrl().getScheme());
            }
            @Override public void onPageFinished(WebView v, String url) {
                if (lyrics && challenge.equals(url)) {
                    v.evaluateJavascript("window.addEventListener('message',e=>{if(e.origin===location.origin && e.data && e.data.type==='turnstile-token')window.aeriToken=e.data.token})", null);
                    v.postDelayed(new Runnable() {
                        public void run() {
                            if (!dialog.isShowing() || !challenge.equals(v.getUrl())) return;
                            v.evaluateJavascript("window.aeriToken || null", value -> {
                                if (value == null || value.equals("null")) { v.postDelayed(this, 500); return; }
                                try { queue.offer(new JSONArray("[" + value + "]").getString(0)); }
                                catch (JSONException ignored) {}
                                dialog.dismiss();
                            });
                        }
                    }, 500);
                } else if (!lyrics && url.startsWith(home)) {
                    String cookies = CookieManager.getInstance().getCookie(home);
                    if (cookies == null) return;
                    for (String part : cookies.split(";")) {
                        if (part.trim().startsWith(google ? "SAPISID=" : "sp_dc=")) {
                            queue.offer(google ? cookies : part.trim().substring(6));
                            dialog.dismiss();
                            return;
                        }
                    }
                }
            }
        });
        dialog.setContentView(view);
        dialog.setOnDismissListener(d -> { queue.offer(""); view.destroy(); browser = null; });
        dialog.show();
        view.loadUrl(lyrics ? challenge : google ?
            "https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fmusic.youtube.com%2F" :
            "https://accounts.spotify.com/en/login?continue=https%3A%2F%2Fopen.spotify.com%2F");
    }

    @Override protected void onDestroy() {
        if (browser != null) browser.dismiss();
        if (pending != null) pending.offer("");
        copies.shutdownNow();
        stopService(new Intent(this, PlayerService.class));
        super.onDestroy();
    }
}
