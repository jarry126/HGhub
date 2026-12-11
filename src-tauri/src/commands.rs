use serde_json::{json, Value};
use tauri::Manager;
use tauri_plugin_opener::OpenerExt;

#[cfg(target_os = "android")]
pub struct OrientationPlugin(pub tauri::plugin::PluginHandle<tauri::Wry>);

#[cfg(target_os = "android")]
#[tauri::command]
pub async fn set_orientation(landscape: bool, plugin: tauri::State<'_, OrientationPlugin>) -> Result<(), String> {
    plugin.0.run_mobile_plugin_async::<()>("setOrientation", serde_json::json!({"landscape": landscape})).await
        .map_err(|error| error.to_string())
}

#[cfg(target_os = "ios")]
#[tauri::command]
pub fn set_orientation(app: tauri::AppHandle, landscape: bool) -> Result<(), String> {
    app.run_on_main_thread(move || {
        use objc2::msg_send;
        use objc2::rc::Retained;
        use objc2::runtime::{AnyClass, AnyObject, Bool};
        use std::ffi::c_void;

        // SAFETY: Runs on the main thread; all ObjC classes and selectors are standard UIKit APIs (iOS 16+).
        unsafe {
            let Some(app_cls) = AnyClass::get(c"UIApplication") else { return };
            let Some(scene_cls) = AnyClass::get(c"UIWindowScene") else { return };
            let Some(prefs_cls) = AnyClass::get(c"UIWindowSceneGeometryPreferencesIOS") else { return };

            let shared_app: *mut AnyObject = msg_send![app_cls, sharedApplication];
            if shared_app.is_null() {
                return;
            }
            let scenes: *mut AnyObject = msg_send![shared_app, connectedScenes];
            if scenes.is_null() {
                return;
            }
            let all_scenes: *mut AnyObject = msg_send![scenes, allObjects];
            if all_scenes.is_null() {
                return;
            }
            let count: usize = msg_send![all_scenes, count];

            // UIInterfaceOrientationMaskPortrait = 1 << 1 (2)
            // UIInterfaceOrientationMaskLandscape = (1 << 3) | (1 << 4) (24)
            let mask: usize = if landscape {
                (1usize << 3) | (1usize << 4)
            } else {
                1usize << 1
            };

            for i in 0..count {
                let scene: *mut AnyObject = msg_send![all_scenes, objectAtIndex: i];
                if scene.is_null() {
                    continue;
                }
                let is_window_scene: Bool = msg_send![scene, isKindOfClass: scene_cls];
                if !is_window_scene.as_bool() {
                    continue;
                }
                let alloc: *mut AnyObject = msg_send![prefs_cls, alloc];
                if alloc.is_null() {
                    continue;
                }
                let prefs: *mut AnyObject = msg_send![alloc, initWithInterfaceOrientations: mask];
                let Some(prefs) = Retained::from_raw(prefs) else {
                    continue;
                };
                let nil_handler: *const c_void = std::ptr::null();
                let _: () = msg_send![
                    scene,
                    requestGeometryUpdateWithPreferences: &*prefs,
                    errorHandler: nil_handler
                ];
            }
        }
    })
    .map_err(|e| e.to_string())
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[tauri::command]
pub fn set_orientation(landscape: bool) -> Result<(), String> {
    let _ = landscape;
    Err("当前平台不支持原生屏幕方向切换".into())
}

#[tauri::command]
pub fn app_boot() -> Value {
    json!({"strict_security":crate::network_policy::strict_security()})
}
#[tauri::command]
pub fn security_set(strict: bool) -> Result<bool, String> {
    crate::network_policy::set_strict_security(strict)?;
    Ok(crate::network_policy::strict_security())
}
#[tauri::command]
pub fn debug_log(app: tauri::AppHandle, msg: String) -> Result<(), String> {
    crate::logging::append_debug(&app.path().app_data_dir().map_err(|e| e.to_string())?, &msg)
}
#[tauri::command]
pub fn open_url(app: tauri::AppHandle, url: String) -> Result<(), String> {
    let target = crate::network_policy::parse_target(&url)?;
    app.opener()
        .open_url(target.as_str(), None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_external_media(app: tauri::AppHandle, url: String) -> Result<(), String> {
    hghub_hpp::model::url(&url, true, true).map_err(|e| e.message)?;
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}
