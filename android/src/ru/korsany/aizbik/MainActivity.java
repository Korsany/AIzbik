package ru.korsany.aizbik;

import android.Manifest;
import android.app.NativeActivity;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Color;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.text.Editable;
import android.text.InputType;
import android.text.TextWatcher;
import android.view.KeyEvent;
import android.view.View;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;
import android.widget.FrameLayout;

import java.util.ArrayList;
import java.util.List;

public class MainActivity extends NativeActivity {
    static {
        System.loadLibrary("aizbik");
    }

    private EditText hiddenInput;
    private boolean suppressWatcher = false;

    private static native void nativeSetInsets(float topDp, float bottomDp);
    private static native void nativeOnTextChanged(String text);
    private static native void nativeOnTextSubmit();
    public static native void nativeOnVkCookie(String cookie, String userAgent);
    public static native void nativeOnYandexToken(String token);
    public static native void nativeOnYtmCookie(String cookie, String userAgent);

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);

        Window w = getWindow();
        w.addFlags(WindowManager.LayoutParams.FLAG_DRAWS_SYSTEM_BAR_BACKGROUNDS);
        w.setStatusBarColor(Color.TRANSPARENT);
        w.setNavigationBarColor(Color.TRANSPARENT);

        View decor = w.getDecorView();
        decor.setSystemUiVisibility(
            View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
        );

        decor.setOnApplyWindowInsetsListener((v, insets) -> {
            float density = getResources().getDisplayMetrics().density;
            if (density <= 0f) density = 1f;
            float topDp;
            float botDp;
            if (Build.VERSION.SDK_INT >= 30) {
                android.graphics.Insets sys = insets.getInsets(
                    WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout()
                );
                topDp = sys.top / density;
                botDp = sys.bottom / density;
            } else {
                topDp = insets.getSystemWindowInsetTop() / density;
                botDp = insets.getSystemWindowInsetBottom() / density;
            }
            nativeSetInsets(topDp, botDp);
            return v.onApplyWindowInsets(insets);
        });
        decor.requestApplyInsets();

        setupHiddenImeInput();
        requestRuntimePermissions();
    }

    private void setupHiddenImeInput() {
        hiddenInput = new EditText(this);
        hiddenInput.setAlpha(0f);
        hiddenInput.setBackground(null);
        hiddenInput.setSingleLine(true);
        hiddenInput.setImeOptions(EditorInfo.IME_ACTION_SEARCH | EditorInfo.IME_FLAG_NO_EXTRACT_UI);
        hiddenInput.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_NORMAL);

        hiddenInput.addTextChangedListener(new TextWatcher() {
            @Override
            public void beforeTextChanged(CharSequence s, int start, int count, int after) {}

            @Override
            public void onTextChanged(CharSequence s, int start, int before, int count) {}

            @Override
            public void afterTextChanged(Editable s) {
                if (!suppressWatcher) {
                    nativeOnTextChanged(s.toString());
                }
            }
        });

        hiddenInput.setOnEditorActionListener((v, actionId, event) -> {
            if (actionId == EditorInfo.IME_ACTION_SEARCH
                || actionId == EditorInfo.IME_ACTION_DONE
                || actionId == EditorInfo.IME_ACTION_GO
                || (event != null && event.getKeyCode() == KeyEvent.KEYCODE_ENTER && event.getAction() == KeyEvent.ACTION_DOWN)) {
                nativeOnTextSubmit();
                InputMethodManager imm = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
                if (imm != null) {
                    imm.hideSoftInputFromWindow(hiddenInput.getWindowToken(), 0);
                }
                hiddenInput.clearFocus();
                return true;
            }
            return false;
        });

        FrameLayout.LayoutParams lp = new FrameLayout.LayoutParams(1, 1);
        addContentView(hiddenInput, lp);
    }

    private void requestRuntimePermissions() {
        List<String> perms = new ArrayList<>();
        if (Build.VERSION.SDK_INT >= 33) {
            if (checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
                perms.add(Manifest.permission.POST_NOTIFICATIONS);
            }
            if (checkSelfPermission(Manifest.permission.READ_MEDIA_AUDIO) != PackageManager.PERMISSION_GRANTED) {
                perms.add(Manifest.permission.READ_MEDIA_AUDIO);
            }
        } else {
            if (checkSelfPermission(Manifest.permission.READ_EXTERNAL_STORAGE) != PackageManager.PERMISSION_GRANTED) {
                perms.add(Manifest.permission.READ_EXTERNAL_STORAGE);
            }
        }
        if (!perms.isEmpty()) {
            requestPermissions(perms.toArray(new String[0]), 1001);
        }
    }

    public void setSoftKeyboard(final boolean visible, final String initialText) {
        runOnUiThread(() -> {
            if (hiddenInput == null) return;
            InputMethodManager imm = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
            if (imm == null) return;
            if (visible) {
                suppressWatcher = true;
                String safe = initialText != null ? initialText : "";
                hiddenInput.setText(safe);
                hiddenInput.setSelection(safe.length());
                suppressWatcher = false;
                hiddenInput.requestFocus();
                imm.showSoftInput(hiddenInput, InputMethodManager.SHOW_IMPLICIT);
            } else {
                hiddenInput.clearFocus();
                imm.hideSoftInputFromWindow(hiddenInput.getWindowToken(), 0);
            }
        });
    }

    public void updateMediaNotification(
        final String title,
        final String artist,
        final String coverPath,
        final boolean playing
    ) {
        Intent i = new Intent(this, PlaybackService.class);
        i.setAction(PlaybackService.ACTION_UPDATE);
        i.putExtra("title", title);
        i.putExtra("artist", artist);
        i.putExtra("coverPath", coverPath);
        i.putExtra("playing", playing);
        try {
            if (Build.VERSION.SDK_INT >= 26) {
                startForegroundService(i);
            } else {
                startService(i);
            }
        } catch (Exception ignored) {
        }
    }

    public void installApk(final String path) {
        runOnUiThread(() -> {
            try {
                Uri uri = Uri.parse("content://ru.korsany.aizbik.apkprovider/update.apk");
                Intent intent = new Intent(Intent.ACTION_VIEW);
                intent.setDataAndType(uri, "application/vnd.android.package-archive");
                intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_ACTIVITY_NEW_TASK);
                startActivity(intent);
            } catch (Exception ignored) {
            }
        });
    }

    public void openUrl(final String url) {
        runOnUiThread(() -> {
            try {
                Intent intent = new Intent(Intent.ACTION_VIEW, Uri.parse(url));
                intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                startActivity(intent);
            } catch (Exception ignored) {
            }
        });
    }

    public void openVkLogin() {
        runOnUiThread(() -> {
            try {
                Intent intent = new Intent(this, VkLoginActivity.class);
                startActivity(intent);
            } catch (Exception ignored) {
            }
        });
    }

    public void openYandexLogin() {
        runOnUiThread(() -> {
            try {
                Intent intent = new Intent(this, YandexLoginActivity.class);
                startActivity(intent);
            } catch (Exception ignored) {
            }
        });
    }

    public void openYtmLogin() {
        runOnUiThread(() -> {
            try {
                Intent intent = new Intent(this, YtmLoginActivity.class);
                startActivity(intent);
            } catch (Exception ignored) {
            }
        });
    }
}
