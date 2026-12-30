#![cfg(target_os = "android")]

use crate::media_keys::MediaKeyCmd;
use crossbeam_channel::Sender;
use jni::JavaVM;
use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::sys::{jfloat, jint};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

struct AndroidBridge {
    vm: JavaVM,
    activity: GlobalRef,
}

static BRIDGE: OnceLock<AndroidBridge> = OnceLock::new();
static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();
static INSETS: Mutex<(f32, f32)> = Mutex::new((28.0, 16.0)); // (top_dp, bottom_dp)
static MEDIA_TX: OnceLock<Mutex<Option<Sender<MediaKeyCmd>>>> = OnceLock::new();
static KEYBOARD_OPEN: Mutex<bool> = Mutex::new(false);
static IME_STATE: Mutex<(Option<String>, bool)> = Mutex::new((None, false));
static VK_SESSION: Mutex<Option<(String, String)>> = Mutex::new(None);
static YM_TOKEN: Mutex<Option<String>> = Mutex::new(None);
static YTM_SESSION: Mutex<Option<(String, String)>> = Mutex::new(None);

pub fn init_bridge(app: &android_activity::AndroidApp) {
    if let Some(p) = app.internal_data_path() {
        let _ = DATA_DIR.set(p);
    }
    unsafe {
        let vm_ptr = app.vm_as_ptr() as *mut jni::sys::JavaVM;
        let act_ptr = app.activity_as_ptr() as jni::sys::jobject;
        if let Ok(vm) = JavaVM::from_raw(vm_ptr) {
            let global = {
                if let Ok(env) = vm.attach_current_thread() {
                    let obj = JObject::from_raw(act_ptr);
                    let res = env.new_global_ref(&obj).ok();
                    std::mem::forget(obj);
                    res
                } else {
                    None
                }
            };
            if let Some(activity) = global {
                let _ = BRIDGE.set(AndroidBridge { vm, activity });
            }
        }
    }
}

pub fn data_dir() -> Option<PathBuf> {
    DATA_DIR.get().cloned()
}

pub fn register_media_tx(tx: Sender<MediaKeyCmd>) {
    let lock = MEDIA_TX.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = lock.lock() {
        *guard = Some(tx);
    }
}

pub fn safe_insets() -> (f32, f32) {
    INSETS.lock().map(|g| *g).unwrap_or((28.0, 16.0))
}

pub fn set_soft_keyboard(visible: bool, initial_text: &str) {
    let Ok(mut state) = KEYBOARD_OPEN.lock() else {
        return;
    };
    if *state == visible {
        return;
    }
    *state = visible;
    let Some(bridge) = BRIDGE.get() else {
        return;
    };
    if let Ok(mut env) = bridge.vm.attach_current_thread() {
        if let Ok(j_text) = env.new_string(initial_text) {
            let _ = env.call_method(
                bridge.activity.as_obj(),
                "setSoftKeyboard",
                "(ZLjava/lang/String;)V",
                &[JValue::Bool(visible as u8), JValue::Object(&j_text)],
            );
        }
    }
}

pub fn take_ime_events() -> (Option<String>, bool) {
    if let Ok(mut g) = IME_STATE.lock() {
        let text = g.0.take();
        let submit = std::mem::take(&mut g.1);
        (text, submit)
    } else {
        (None, false)
    }
}

pub fn update_media_notification(title: &str, artist: &str, cover_path: Option<&Path>, playing: bool) {
    let Some(bridge) = BRIDGE.get() else {
        return;
    };
    let Ok(mut env) = bridge.vm.attach_current_thread() else {
        return;
    };
    let Ok(j_title) = env.new_string(title) else {
        return;
    };
    let Ok(j_artist) = env.new_string(artist) else {
        return;
    };
    let cover_str = cover_path
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let Ok(j_cover) = env.new_string(&cover_str) else {
        return;
    };
    let _ = env.call_method(
        bridge.activity.as_obj(),
        "updateMediaNotification",
        "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Z)V",
        &[
            JValue::Object(&j_title),
            JValue::Object(&j_artist),
            JValue::Object(&j_cover),
            JValue::Bool(playing as u8),
        ],
    );
}

pub fn install_apk(path: &Path) -> Result<(), String> {
    let bridge = BRIDGE
        .get()
        .ok_or_else(|| "Android bridge не инициализирован".to_string())?;
    let mut env = bridge
        .vm
        .attach_current_thread()
        .map_err(|e| format!("JNI attach: {e}"))?;
    let j_path = env
        .new_string(path.to_string_lossy().as_ref())
        .map_err(|e| format!("JNI string: {e}"))?;
    env.call_method(
        bridge.activity.as_obj(),
        "installApk",
        "(Ljava/lang/String;)V",
        &[JValue::Object(&j_path)],
    )
    .map_err(|e| format!("Не удалось открыть установщик APK: {e}"))?;
    Ok(())
}

pub fn open_url(url: &str) {
    let Some(bridge) = BRIDGE.get() else {
        return;
    };
    let Ok(mut env) = bridge.vm.attach_current_thread() else {
        return;
    };
    let Ok(j_url) = env.new_string(url) else {
        return;
    };
    let _ = env.call_method(
        bridge.activity.as_obj(),
        "openUrl",
        "(Ljava/lang/String;)V",
        &[JValue::Object(&j_url)],
    );
}

pub fn open_vk_login() {
    let Some(bridge) = BRIDGE.get() else {
        return;
    };
    let Ok(mut env) = bridge.vm.attach_current_thread() else {
        return;
    };
    let _ = env.call_method(bridge.activity.as_obj(), "openVkLogin", "()V", &[]);
}

pub fn take_vk_session() -> Option<(String, String)> {
    VK_SESSION.lock().ok()?.take()
}

/// Called from Java VkLoginActivity once WebView captures valid VK cookies and User-Agent.
#[unsafe(no_mangle)]
pub extern "system" fn Java_ru_korsany_aizbik_MainActivity_nativeOnVkCookie(
    mut env: jni::JNIEnv<'_>,
    _cls: JClass<'_>,
    cookie: JString<'_>,
    user_agent: JString<'_>,
) {
    if let Ok(s) = env.get_string(&cookie) {
        let rust_cookie: String = s.into();
        let rust_ua: String = env
            .get_string(&user_agent)
            .map(|u| u.into())
            .unwrap_or_default();
        if let Ok(mut g) = VK_SESSION.lock() {
            *g = Some((rust_cookie, rust_ua));
        }
    }
}

pub fn open_yandex_login() {
    let Some(bridge) = BRIDGE.get() else {
        return;
    };
    let Ok(mut env) = bridge.vm.attach_current_thread() else {
        return;
    };
    let _ = env.call_method(bridge.activity.as_obj(), "openYandexLogin", "()V", &[]);
}

pub fn take_yandex_token() -> Option<String> {
    YM_TOKEN.lock().ok()?.take()
}

/// Called from Java YandexLoginActivity once WebView captures the OAuth access_token.
#[unsafe(no_mangle)]
pub extern "system" fn Java_ru_korsany_aizbik_MainActivity_nativeOnYandexToken(
    mut env: jni::JNIEnv<'_>,
    _cls: JClass<'_>,
    token: JString<'_>,
) {
    if let Ok(s) = env.get_string(&token) {
        let rust_tok: String = s.into();
        if let Ok(mut g) = YM_TOKEN.lock() {
            *g = Some(rust_tok);
        }
    }
}

pub fn open_ytm_login() {
    let Some(bridge) = BRIDGE.get() else {
        return;
    };
    let Ok(mut env) = bridge.vm.attach_current_thread() else {
        return;
    };
    let _ = env.call_method(bridge.activity.as_obj(), "openYtmLogin", "()V", &[]);
}

pub fn take_ytm_session() -> Option<(String, String)> {
    YTM_SESSION.lock().ok()?.take()
}

/// Called from Java YtmLoginActivity once WebView captures Google cookies and clean User-Agent.
#[unsafe(no_mangle)]
pub extern "system" fn Java_ru_korsany_aizbik_MainActivity_nativeOnYtmCookie(
    mut env: jni::JNIEnv<'_>,
    _cls: JClass<'_>,
    cookie: JString<'_>,
    user_agent: JString<'_>,
) {
    if let Ok(s) = env.get_string(&cookie) {
        let rust_cookie: String = s.into();
        let rust_ua: String = env
            .get_string(&user_agent)
            .map(|u| u.into())
            .unwrap_or_default();
        if let Ok(mut g) = YTM_SESSION.lock() {
            *g = Some((rust_cookie, rust_ua));
        }
    }
}

/// Called from Java MainActivity when system bar insets change (values in dp).
#[unsafe(no_mangle)]
pub extern "system" fn Java_ru_korsany_aizbik_MainActivity_nativeSetInsets(
    _env: jni::JNIEnv<'_>,
    _cls: JClass<'_>,
    top_dp: jfloat,
    bottom_dp: jfloat,
) {
    if let Ok(mut g) = INSETS.lock() {
        *g = (top_dp.max(0.0), bottom_dp.max(0.0));
    }
}

/// Called from Java MainActivity hidden EditText whenever soft keyboard text changes.
#[unsafe(no_mangle)]
pub extern "system" fn Java_ru_korsany_aizbik_MainActivity_nativeOnTextChanged(
    mut env: jni::JNIEnv<'_>,
    _cls: JClass<'_>,
    text: JString<'_>,
) {
    if let Ok(s) = env.get_string(&text) {
        let rust_s: String = s.into();
        if let Ok(mut g) = IME_STATE.lock() {
            g.0 = Some(rust_s);
        }
    }
}

/// Called from Java MainActivity hidden EditText when user presses Search/Done/Enter.
#[unsafe(no_mangle)]
pub extern "system" fn Java_ru_korsany_aizbik_MainActivity_nativeOnTextSubmit(
    _env: jni::JNIEnv<'_>,
    _cls: JClass<'_>,
) {
    if let Ok(mut g) = IME_STATE.lock() {
        g.1 = true;
    }
    if let Ok(mut k) = KEYBOARD_OPEN.lock() {
        *k = false;
    }
}

/// Called from Java PlaybackService when user taps notification/headset controls.
/// 0 = Toggle, 1 = Play, 2 = Pause, 3 = Next, 4 = Prev, 5 = Stop
#[unsafe(no_mangle)]
pub extern "system" fn Java_ru_korsany_aizbik_PlaybackService_nativeMediaAction(
    _env: jni::JNIEnv<'_>,
    _cls: JClass<'_>,
    action: jint,
) {
    let cmd = match action {
        0 => MediaKeyCmd::Toggle,
        1 => MediaKeyCmd::Play,
        2 => MediaKeyCmd::Pause,
        3 => MediaKeyCmd::Next,
        4 => MediaKeyCmd::Prev,
        5 => MediaKeyCmd::Stop,
        _ => return,
    };
    if let Some(lock) = MEDIA_TX.get()
        && let Ok(guard) = lock.lock()
        && let Some(tx) = guard.as_ref()
    {
        let _ = tx.send(cmd);
    }
}
