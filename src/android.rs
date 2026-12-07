#[cfg(target_os = "android")]
mod imp {
    use jni::objects::{JObject, JString, JValue};
    use jni::JavaVM;
    use std::path::PathBuf;

    fn with_context<F: FnOnce(&mut jni::JNIEnv, &JObject)>(f: F) {
        let ctx = ndk_context::android_context();
        let Ok(vm) = (unsafe { JavaVM::from_raw(ctx.vm() as *mut _) }) else {
            return;
        };
        let Ok(mut env) = vm.attach_current_thread() else {
            return;
        };
        let context = unsafe { JObject::from_raw(ctx.context() as jni::sys::jobject) };
        f(&mut env, &context);
        // A pending Java exception must never survive into the next JNI call:
        // it would abort the whole process (audit bug 3).
        let _ = env.exception_clear();
    }

    pub fn request_media_permission() {
        with_context(|env, context| {
            let sdk = sdk_int(env);
            let perms: &[&str] = if sdk >= 33 {
                &[
                    "android.permission.READ_MEDIA_AUDIO",
                    "android.permission.POST_NOTIFICATIONS",
                ]
            } else {
                &["android.permission.READ_EXTERNAL_STORAGE"]
            };
            for perm in perms {
                let Ok(name) = env.new_string(perm) else { continue };
                let granted = env
                    .call_method(
                        context,
                        "checkSelfPermission",
                        "(Ljava/lang/String;)I",
                        &[JValue::Object(&name)],
                    )
                    .and_then(|v| v.i())
                    .unwrap_or(-1);
                if granted == 0 {
                    continue;
                }
                let Ok(arr) = env.new_object_array(1, "java/lang/String", JObject::null())
                else {
                    continue;
                };
                let _ = env.set_object_array_element(&arr, 0, &name);
                let _ = env.call_method(
                    context,
                    "requestPermissions",
                    "([Ljava/lang/String;I)V",
                    &[JValue::Object(&JObject::from(arr)), JValue::Int(1001)],
                );
            }
        });
    }

    fn sdk_int(env: &mut jni::JNIEnv) -> i32 {
        env.get_static_field("android/os/Build$VERSION", "SDK_INT", "I")
            .and_then(|v| v.i())
            .unwrap_or(33)
    }

    /// Read the intent that launched (or shared into) Rift. Returns a URL or
    /// a `content://` URI from ACTION_SEND / ACTION_VIEW.
    pub fn incoming_share() -> Option<String> {
        let mut result = None;
        with_context(|env, context| {
            let Ok(intent) = env
                .call_method(context, "getIntent", "()Landroid/content/Intent;", &[])
                .and_then(|v| v.l())
            else {
                return;
            };
            if intent.is_null() {
                return;
            }
            let action = env
                .call_method(&intent, "getAction", "()Ljava/lang/String;", &[])
                .and_then(|v| v.l())
                .ok()
                .and_then(|s| {
                    let js = JString::from(s);
                    env.get_string(&js).ok().map(String::from)
                })
                .unwrap_or_default();
            let read_extra = |env: &mut jni::JNIEnv, key: &str| -> Option<String> {
                let k = env.new_string(key).ok()?;
                let value = env
                    .call_method(
                        &intent,
                        "getStringExtra",
                        "(Ljava/lang/String;)Ljava/lang/String;",
                        &[JValue::Object(&k)],
                    )
                    .ok()?
                    .l()
                    .ok()?;
                if value.is_null() {
                    return None;
                }
                let jv = JString::from(value);
                env.get_string(&jv).ok().map(String::from)
            };
            if action.contains("SEND") {
                result = read_extra(env, "android.intent.extra.TEXT")
                    .or_else(|| read_extra(env, "android.intent.extra.SUBJECT"));
                if result.is_none() {
                    if let Ok(key) = env.new_string("android.intent.extra.STREAM") {
                        if let Ok(parcel) = env
                            .call_method(
                                &intent,
                                "getParcelableExtra",
                                "(Ljava/lang/String;)Landroid/os/Parcelable;",
                                &[JValue::Object(&key)],
                            )
                            .and_then(|v| v.l())
                        {
                            if !parcel.is_null() {
                                if let Ok(s) = env
                                    .call_method(&parcel, "toString", "()Ljava/lang/String;", &[])
                                    .and_then(|v| v.l())
                                {
                                    let js = JString::from(s);
                                    result = env.get_string(&js).ok().map(String::from);
                                }
                            }
                        }
                    }
                }
            } else if action.contains("VIEW") {
                if let Ok(s) = env
                    .call_method(&intent, "getDataString", "()Ljava/lang/String;", &[])
                    .and_then(|v| v.l())
                {
                    if !s.is_null() {
                        let js = JString::from(s);
                        result = env.get_string(&js).ok().map(String::from);
                    }
                }
            }
        });
        result
    }

    /// Copy a shared `content://` audio URI into Rift's private clips folder.
    pub fn copy_shared_uri(uri: &str) -> Option<PathBuf> {
        let mut out = None;
        with_context(|env, context| {
            let Ok(u) = env.new_string(uri) else { return };
            let Ok(parsed) = env.call_static_method(
                "android/net/Uri",
                "parse",
                "(Ljava/lang/String;)Landroid/net/Uri;",
                &[JValue::Object(&u)],
            ) else {
                return;
            };
            let Ok(parsed) = parsed.l() else { return };
            let Ok(resolver) = env
                .call_method(
                    context,
                    "getContentResolver",
                    "()Landroid/content/ContentResolver;",
                    &[],
                )
                .and_then(|v| v.l())
            else {
                return;
            };
            let Ok(stream) = env
                .call_method(
                    &resolver,
                    "openInputStream",
                    "(Landroid/net/Uri;)Ljava/io/InputStream;",
                    &[JValue::Object(&parsed)],
                )
                .and_then(|v| v.l())
            else {
                return;
            };
            let Ok(buf) = env.new_byte_array(16384) else { return };
            let mut bytes: Vec<u8> = Vec::new();
            loop {
                let Ok(n) = env
                    .call_method(&stream, "read", "([B)I", &[JValue::Object(&buf)])
                    .and_then(|v| v.i())
                else {
                    break;
                };
                if n <= 0 {
                    break;
                }
                let Ok(chunk) = env.convert_byte_array(&buf) else { break };
                bytes.extend_from_slice(&chunk[..n as usize]);
                if bytes.len() > 80 * 1024 * 1024 {
                    break;
                }
            }
            let _ = env.call_method(&stream, "close", "()V", &[]);
            if bytes.len() < 4096 {
                return;
            }
            let dir = crate::paths::paths().root.join("clips");
            let _ = std::fs::create_dir_all(&dir);
            let path = dir.join(format!("shared-{}.m4a", crate::model::now()));
            if std::fs::write(&path, bytes).is_ok() {
                out = Some(path);
            }
        });
        out
    }

    pub fn external_files_dir() -> Option<PathBuf> {
        let mut result = None;
        with_context(|env, context| {
            let Ok(obj) = env.call_method(
                context,
                "getExternalFilesDir",
                "(Ljava/lang/String;)Ljava/io/File;",
                &[JValue::Object(&JObject::null())],
            ) else {
                return;
            };
            let Ok(file) = obj.l() else { return };
            let Ok(path) = env
                .call_method(&file, "getAbsolutePath", "()Ljava/lang/String;", &[])
                .and_then(|v| v.l())
            else {
                return;
            };
            let jstr = JString::from(path);
            match env.get_string(&jstr) {
                Ok(s) => {
                    result = Some(PathBuf::from(String::from(s)));
                }
                Err(_) => {}
            };
        });
        result
    }

    pub fn open_url(url: &str) {
        with_context(|env, context| {
            let Ok(u) = env.new_string(url) else { return };
            let Ok(uri) = env.call_static_method(
                "android/net/Uri",
                "parse",
                "(Ljava/lang/String;)Landroid/net/Uri;",
                &[JValue::Object(&u)],
            ) else {
                return;
            };
            let Ok(uri_obj) = uri.l() else { return };
            let Ok(action) = env.new_string("android.intent.action.VIEW") else {
                return;
            };
            let Ok(intent) = env.new_object(
                "android/content/Intent",
                "(Ljava/lang/String;)V",
                &[JValue::Object(&action)],
            ) else {
                return;
            };
            let _ = env.call_method(
                &intent,
                "setData",
                "(Landroid/net/Uri;)Landroid/content/Intent;",
                &[JValue::Object(&uri_obj)],
            );
            let _ = env.call_method(
                &intent,
                "addFlags",
                "(I)Landroid/content/Intent;",
                &[JValue::Int(0x10000000)],
            );
            let _ = env.call_method(
                context,
                "startActivity",
                "(Landroid/content/Intent;)V",
                &[JValue::Object(&intent)],
            );
        });
    }

    pub fn local_hour() -> Option<u32> {
        let mut result = None;
        with_context(|env, _context| {
            if let Ok(cal) = env
                .call_static_method("java/util/Calendar", "getInstance", "()Ljava/util/Calendar;", &[])
                .and_then(|v| v.l())
            {
                if let Ok(h) = env
                    .call_method(&cal, "get", "(I)I", &[JValue::Int(11)])
                    .and_then(|v| v.i())
                {
                    if (0..24).contains(&h) {
                        result = Some(h as u32);
                    }
                }
            }
        });
        result
    }

    pub fn restart_app() {
        with_context(|env, context| {
            // Ask the launcher for the normal launch intent, then close this
            // task. The new process loads the saved theme from disk.
            if let Ok(pkg) = env
                .call_method(context, "getPackageName", "()Ljava/lang/String;", &[])
                .and_then(|v| v.l())
            {
                if let Ok(pm) = env
                    .call_method(context, "getPackageManager", "()Landroid/content/pm/PackageManager;", &[])
                    .and_then(|v| v.l())
                {
                    if let Ok(intent) = env
                        .call_method(
                            &pm,
                            "getLaunchIntentForPackage",
                            "(Ljava/lang/String;)Landroid/content/Intent;",
                            &[JValue::Object(&JObject::from(pkg))],
                        )
                        .and_then(|v| v.l())
                    {
                        if !intent.is_null() {
                            let _ = env.call_method(&intent, "addFlags", "(I)Landroid/content/Intent;", &[JValue::Int(0x10000000 | 0x04000000 | 0x00200000)]);
                            let _ = env.call_method(context, "startActivity", "(Landroid/content/Intent;)V", &[JValue::Object(&intent)]);
                        }
                    }
                }
            }
            let _ = env.call_method(context, "finishAffinity", "()V", &[]);
        });
        std::thread::sleep(std::time::Duration::from_millis(320));
        std::process::exit(0);
    }

    pub fn keep_screen_on(on: bool) {
        with_context(|env, context| {
            if let Ok(window) = env
                .call_method(context, "getWindow", "()Landroid/view/Window;", &[])
                .and_then(|v| v.l())
            {
                if on {
                    let _ = env.call_method(
                        &window,
                        "addFlags",
                        "(I)V",
                        &[JValue::Int(0x00000080)],
                    );
                } else {
                    let _ = env.call_method(
                        &window,
                        "clearFlags",
                        "(I)V",
                        &[JValue::Int(0x00000080)],
                    );
                }
            }
        });
    }
}

#[cfg(not(target_os = "android"))]
mod imp {
    use std::path::PathBuf;
    pub fn request_media_permission() {}
    pub fn incoming_share() -> Option<String> {
        None
    }
    pub fn copy_shared_uri(_uri: &str) -> Option<PathBuf> {
        None
    }
    pub fn external_files_dir() -> Option<PathBuf> {
        None
    }
    pub fn open_url(url: &str) {
        log::info!("open url: {url}");
    }
    pub fn keep_screen_on(_on: bool) {}
    pub fn local_hour() -> Option<u32> {
        None
    }
    pub fn restart_app() {}
}

pub use imp::*;
