package ru.korsany.aizbik;

import android.app.Activity;
import android.graphics.Color;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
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

public class VkLoginActivity extends Activity {
    private WebView webView;
    private boolean done = false;
    private final Handler handler = new Handler(Looper.getMainLooper());
    private final Runnable pollCookie = new Runnable() {
        @Override
        public void run() {
            if (!done) {
                checkCookie();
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
        title.setText("Вход в VK (AIzbik)");
        title.setTextColor(Color.WHITE);
        title.setTextSize(16f);
        LinearLayout.LayoutParams titleLp = new LinearLayout.LayoutParams(
            0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f
        );
        bar.addView(title, titleLp);

        Button closeBtn = new Button(this);
        closeBtn.setText("Закрыть");
        closeBtn.setTextColor(Color.WHITE);
        closeBtn.setBackgroundColor(Color.parseColor("#333333"));
        closeBtn.setOnClickListener(v -> {
            checkCookie();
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

        CookieManager cm = CookieManager.getInstance();
        cm.setAcceptCookie(true);
        cm.setAcceptThirdPartyCookies(webView, true);

        webView.setWebChromeClient(new WebChromeClient());
        webView.setWebViewClient(new WebViewClient() {
            @Override
            public void onPageFinished(WebView view, String url) {
                super.onPageFinished(view, url);
                checkCookie();
            }

            @Override
            public void doUpdateVisitedHistory(WebView view, String url, boolean isReload) {
                super.doUpdateVisitedHistory(view, url, isReload);
                checkCookie();
            }
        });

        root.addView(webView, new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f
        ));

        setContentView(root);
        webView.loadUrl("https://m.vk.ru/login");
        handler.postDelayed(pollCookie, 1200);
    }

    private void checkCookie() {
        if (done) return;
        CookieManager cm = CookieManager.getInstance();
        String[] origins = new String[] {
            "https://vk.ru", "https://m.vk.ru", "https://vk.com", "https://m.vk.com"
        };
        for (String origin : origins) {
            String cookies = cm.getCookie(origin);
            if (cookies != null && hasValidRemixSid(cookies)) {
                done = true;
                handler.removeCallbacksAndMessages(null);
                cm.flush();
                MainActivity.nativeOnVkCookie(cookies);
                finish();
                return;
            }
        }
    }

    private boolean hasValidRemixSid(String cookies) {
        String[] pairs = cookies.split(";");
        for (String pair : pairs) {
            String p = pair.trim();
            if (p.startsWith("remixsid=")) {
                String val = p.substring("remixsid=".length()).trim();
                if (!val.isEmpty() && !"DELETED".equals(val) && val.length() >= 16) {
                    return true;
                }
            }
        }
        return false;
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
