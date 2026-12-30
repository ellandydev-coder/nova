package com.prowave.studio;

import android.app.NativeActivity;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.view.Gravity;
import android.widget.Button;
import android.widget.PopupWindow;
import android.widget.Toast;
import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.net.URL;
import javax.net.ssl.HttpsURLConnection;
import org.json.JSONArray;
import org.json.JSONObject;

public final class ProWaveActivity extends NativeActivity {
    private static native void transport(int request);
    private boolean pending;
    private PopupWindow update;

    @Override protected void onCreate(Bundle state) {
        System.loadLibrary("prowave_android");
        super.onCreate(state);
        pending = state == null;
        if (pending && !allowed()) requestPermissions(new String[]{"android.permission.RECORD_AUDIO"}, 1);
        new Thread(this::checkRelease, "prowave-release").start();
    }

    private boolean allowed() {
        return checkSelfPermission("android.permission.RECORD_AUDIO") == 0;
    }

    @Override protected void onResume() {
        super.onResume();
        if (pending && allowed()) {
            pending = false;
            transport(1);
        }
    }

    @Override public void onRequestPermissionsResult(int id, String[] names, int[] results) {
        super.onRequestPermissionsResult(id, names, results);
        if (id == 1 && !allowed()) {
            pending = false;
            Toast.makeText(this, "Grabación desactivada. Activa el micrófono en Ajustes.",
                Toast.LENGTH_LONG).show();
        }
    }

    @Override protected void onPause() {
        transport(-1);
        super.onPause();
    }

    @Override protected void onDestroy() {
        if (update != null) update.dismiss();
        super.onDestroy();
    }

    private void checkRelease() {
        try {
            String repo = Build.REPO;
            URL url = new URL("https://api.github.com/repos/" + repo + "/releases?per_page=30");
            HttpsURLConnection http = (HttpsURLConnection) url.openConnection();
            http.setConnectTimeout(5000);
            http.setReadTimeout(7000);
            http.setRequestProperty("User-Agent", "ProWave-Android");
            StringBuilder body = new StringBuilder();
            try (BufferedReader in = new BufferedReader(new InputStreamReader(http.getInputStream(), "UTF-8"))) {
                String line;
                while ((line = in.readLine()) != null) body.append(line);
            } finally { http.disconnect(); }
            JSONArray releases = new JSONArray(body.toString());
            long current = getPackageManager().getPackageInfo(getPackageName(), 0).versionCode;
            String tag = latest(releases, current);
            if (tag != null) runOnUiThread(() -> offer(tag));
        } catch (Exception e) {
            android.util.Log.i("ProWave", "Release check unavailable", e);
        }
    }

    static String latest(JSONArray releases, long current) throws Exception {
        String best = null;
        for (int i = 0; i < releases.length(); i++) {
            JSONObject release = releases.getJSONObject(i);
            String tag = release.optString("tag_name");
            if (release.optBoolean("draft") || !tag.matches("v[0-9]{1,3}([.][0-9]{1,3}){2}")) continue;
            String[] n = tag.substring(1).split("[.]");
            long code = Long.parseLong(n[0])*1000000 + Long.parseLong(n[1])*1000 + Long.parseLong(n[2]);
            if (code <= current) continue;
            JSONArray assets = release.getJSONArray("assets");
            for (int j = 0; j < assets.length(); j++) {
                JSONObject asset = assets.getJSONObject(j);
                if ("ProTrack-universal.apk".equals(asset.optString("name"))
                        && "uploaded".equals(asset.optString("state"))) {
                    current = code;
                    best = tag;
                }
            }
        }
        return best;
    }

    private void offer(String tag) {
        if (isFinishing() || isDestroyed()) return;
        Button button = new Button(this);
        button.setText("Descargar " + tag);
        update = new PopupWindow(button, -2, -2, false);
        button.setOnClickListener(v -> {
            update.dismiss();
            Uri apk = Uri.parse("https://github.com/" + Build.REPO + "/releases/download/"
                + tag + "/ProTrack-universal.apk");
            try { startActivity(new Intent(Intent.ACTION_VIEW, apk)); }
            catch (android.content.ActivityNotFoundException e) {
                Toast.makeText(this, "No hay navegador disponible", Toast.LENGTH_LONG).show();
            }
        });
        update.showAtLocation(getWindow().getDecorView(), Gravity.BOTTOM | Gravity.END, 12, 12);
        button.postDelayed(update::dismiss, 20000);
    }
}
