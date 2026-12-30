package ru.korsany.aizbik;

import android.app.Activity;
import android.graphics.Color;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.view.Gravity;
import android.view.ViewGroup;
import android.webkit.CookieManager;
import android.webkit.WebChromeClient;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;
import java.util.LinkedHashMap;
import java.util.Map;

public class YtmLoginActivity extends Activity {
    private static final String LOGIN_URL =
        "https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fmusic.youtube.com%2F";

    private WebView webView;
    private boolean done = false;
    private long firstSidAtMs = 0L;
    private String lastUrl = "";
    private String cleanUa = "";
    private final Handler handler = new Handler(Looper.getMainLooper());
    private final Runnable pollCookie = new Runnable() {
        @Override
        public void run() {
            if (!done) {
                checkCookie(false);
                if (!done) {
                    handler.postDelayed(this, 700);
                }
            }
        }
    };

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(Color.parseColor("#121212"));

        LinearLayout bar = new LinearLayout(this);
        bar.setOrientation(LinearLayout.HORIZONTAL);
        bar.setGravity(Gravity.CENTER_VERTICAL);
        bar.setBackgroundColor(Color.parseColor("#1C1C1C"));
        int pad = (int) (12 * getResources().getDisplayMetrics().density);
        bar.setPadding(pad, pad, pad, pad);

        TextView title = new TextView(this);
        title.setText("Вход в Google / YT Music");
        title.setTextColor(Color.WHITE);
        title.setTextSize(16f);
        bar.addView(title, new LinearLayout.LayoutParams(
            0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f
        ));

        Button closeBtn = new Button(this);
        closeBtn.setText("Закрыть");
        closeBtn.setTextColor(Color.WHITE);
        closeBtn.setBackgroundColor(Color.parseColor("#333333"));
        closeBtn.setOnClickListener(v -> {
            checkCookie(true);
            if (!done) finish();
        });
        bar.addView(closeBtn);

        root.addView(bar, new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
        ));

        webView = new WebView(this);
        WebSettings ws = webView.getSettings();
        ws.setJavaScriptEnabled(true);
        ws.setDomStorageEnabled(true);
        ws.setDatabaseEnabled(true);
        ws.setMixedContentMode(WebSettings.MIXED_CONTENT_COMPATIBILITY_MODE);
        // Strip "; wv" and "Version/4.0 " so Google doesn't block WebView with 403 disallowed_useragent
        String rawUa = ws.getUserAgentString();
        cleanUa = rawUa.replace("; wv", "").replace("Version/4.0 ", "");
        ws.setUserAgentString(cleanUa);

        CookieManager cm = CookieManager.getInstance();
        cm.setAcceptCookie(true);
        cm.setAcceptThirdPartyCookies(webView, true);

        webView.setWebChromeClient(new WebChromeClient());
        webView.setWebViewClient(new WebViewClient() {
            @Override
            public void onPageFinished(WebView view, String url) {
                super.onPageFinished(view, url);
                if (url != null) lastUrl = url;
                checkCookie(false);
            }

            @Override
            public void doUpdateVisitedHistory(WebView view, String url, boolean isReload) {
                super.doUpdateVisitedHistory(view, url, isReload);
                if (url != null) lastUrl = url;
                checkCookie(false);
            }
        });

        root.addView(webView, new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f
        ));

        setContentView(root);
        webView.loadUrl(LOGIN_URL);
        handler.postDelayed(pollCookie, 1200);
    }

    private String mergeCookies(CookieManager cm) {
        String[] origins = new String[] {
            "https://music.youtube.com",
            "https://www.youtube.com",
            "https://youtube.com",
            "https://accounts.google.com"
        };
        Map<String, String> map = new LinkedHashMap<>();
        for (String origin : origins) {
            String cookies = cm.getCookie(origin);
            if (cookies == null || cookies.isEmpty()) continue;
            for (String pair : cookies.split(";")) {
                int eq = pair.indexOf('=');
                if (eq <= 0) continue;
                String k = pair.substring(0, eq).trim();
                String v = pair.substring(eq + 1).trim();
                if (k.isEmpty() || v.isEmpty() || "DELETED".equals(v)) continue;
                if (!map.containsKey(k)) {
                    map.put(k, v);
                }
            }
        }
        StringBuilder sb = new StringBuilder();
        for (Map.Entry<String, String> e : map.entrySet()) {
            if (sb.length() > 0) sb.append("; ");
            sb.append(e.getKey()).append('=').append(e.getValue());
        }
        return sb.toString();
    }

    private boolean hasAuthCookie(String cookies) {
        for (String pair : cookies.split(";")) {
            String p = pair.trim();
            if (p.startsWith("SAPISID=") || p.startsWith("__Secure-3PAPISID=")) {
                int eq = p.indexOf('=');
                if (eq > 0 && p.length() - eq - 1 >= 10) {
                    return true;
                }
            }
        }
        return false;
    }

    private void checkCookie(boolean force) {
        if (done) return;
        if (webView != null && webView.getUrl() != null) {
            lastUrl = webView.getUrl();
        }
        CookieManager cm = CookieManager.getInstance();
        String merged = mergeCookies(cm);
        if (!hasAuthCookie(merged)) {
            firstSidAtMs = 0L;
            return;
        }
        long now = SystemClock.elapsedRealtime();
        if (firstSidAtMs == 0L) {
            firstSidAtMs = now;
        }
        if (!force) {
            boolean onYtm = lastUrl != null && lastUrl.contains("music.youtube.com");
            if (!onYtm || (now - firstSidAtMs) < 900L) {
                return;
            }
        }
        done = true;
        handler.removeCallbacksAndMessages(null);
        cm.flush();
        MainActivity.nativeOnYtmCookie(merged, cleanUa != null ? cleanUa : "");
        finish();
    }

    @Override
    protected void onDestroy() {
        handler.removeCallbacksAndMessages(null);
        if (webView != null) {
            webView.destroy();
            webView = null;
        }
        super.onDestroy();
    }
}
