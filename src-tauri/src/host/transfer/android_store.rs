use std::path::Path;

use jni::objects::{JClass, JObject, JValue};
use jni::JavaVM;

pub fn publish_to_public_downloads(
    temp_path: &Path,
    file_name: &str,
    mime_type: Option<&str>,
) -> Result<(), String> {
    let temp_path_str = temp_path
        .to_str()
        .ok_or_else(|| "Temporary file path is not valid UTF-8".to_string())?;

    let android_ctx = ndk_context::android_context();
    let vm = unsafe { JavaVM::from_raw(android_ctx.vm().cast()) }
        .map_err(|e| format!("Failed to obtain JavaVM: {e}"))?;
    let mut env = vm
        .attach_current_thread()
        .map_err(|e| format!("Failed to attach JNI thread: {e}"))?;

    let context = unsafe { JObject::from_raw(android_ctx.context().cast()) };
    if context.is_null() {
        return Err("Android Context is null".to_string());
    }

    let result = invoke_bridge(&mut env, &context, temp_path_str, file_name, mime_type);
    if matches!(env.exception_check(), Ok(true)) {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }

    match result {
        Ok(true) => Ok(()),
        Ok(false) => Err("AndroidHostBridge.saveToPublicDownloads returned false".to_string()),
        Err(err) => Err(err),
    }
}

fn invoke_bridge(
    env: &mut jni::JNIEnv<'_>,
    context: &JObject<'_>,
    temp_path_str: &str,
    file_name: &str,
    mime_type: Option<&str>,
) -> Result<bool, String> {
    let class_loader = env
        .call_method(context, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])
        .map_err(|e| format!("getClassLoader failed: {e}"))?
        .l()
        .map_err(|e| format!("getClassLoader return value invalid: {e}"))?;

    let bridge_name = env
        .new_string("com.rdesk.remotecontrol.AndroidHostBridge")
        .map_err(|e| format!("Failed to allocate bridge class name: {e}"))?;

    let class_obj = env
        .call_method(
            &class_loader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[JValue::Object(&bridge_name)],
        )
        .map_err(|e| format!("loadClass(AndroidHostBridge) failed: {e}"))?
        .l()
        .map_err(|e| format!("loadClass return value invalid: {e}"))?;

    let bridge_class = JClass::from(class_obj);
    let path_jstr = env
        .new_string(temp_path_str)
        .map_err(|e| format!("Failed to allocate temp_path string: {e}"))?;
    let name_jstr = env
        .new_string(file_name)
        .map_err(|e| format!("Failed to allocate file_name string: {e}"))?;
    let mime_jobj: JObject<'_> = match mime_type.filter(|m| !m.trim().is_empty()) {
        Some(m) => env
            .new_string(m)
            .map_err(|e| format!("Failed to allocate mime_type string: {e}"))?
            .into(),
        None => JObject::null(),
    };

    let saved = env
        .call_static_method(
            &bridge_class,
            "saveToPublicDownloads",
            "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Z",
            &[
                JValue::Object(context),
                JValue::Object(&path_jstr),
                JValue::Object(&name_jstr),
                JValue::Object(&mime_jobj),
            ],
        )
        .map_err(|e| format!("saveToPublicDownloads call failed: {e}"))?
        .z()
        .map_err(|e| format!("saveToPublicDownloads return value invalid: {e}"))?;

    Ok(saved)
}
