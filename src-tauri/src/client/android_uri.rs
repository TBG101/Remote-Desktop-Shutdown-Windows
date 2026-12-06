use std::path::Path;

use jni::objects::{JObject, JString, JValue};
use jni::{JNIEnv, JavaVM};

pub struct ContentUriMetadata {
    pub display_name: Option<String>,
    pub mime_type: Option<String>,
    pub extension: Option<String>,
}

/// Queries Android's `ContentResolver` for a `content://` URI's
/// `OpenableColumns.DISPLAY_NAME`, MIME type, and `MimeTypeMap` extension.
pub fn resolve_content_uri_metadata(raw_uri: &str) -> Option<ContentUriMetadata> {
    let android_ctx = ndk_context::android_context();
    let vm = unsafe { JavaVM::from_raw(android_ctx.vm().cast()) }.ok()?;
    let mut env = vm.attach_current_thread().ok()?;

    let context = unsafe { JObject::from_raw(android_ctx.context().cast()) };
    if context.is_null() {
        return None;
    }

    let result = query_content_metadata(&mut env, &context, raw_uri);
    clear_exception(&mut env);
    result
}

fn clear_exception(env: &mut JNIEnv<'_>) {
    if matches!(env.exception_check(), Ok(true)) {
        let _ = env.exception_clear();
    }
}

fn jstring_to_option(env: &mut JNIEnv<'_>, obj: JObject<'_>) -> Option<String> {
    if obj.is_null() {
        return None;
    }
    let jstr = JString::from(obj);
    let value: String = env.get_string(&jstr).ok()?.into();
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn query_content_metadata(
    env: &mut JNIEnv<'_>,
    context: &JObject<'_>,
    raw_uri: &str,
) -> Option<ContentUriMetadata> {
    let uri_jstr = env.new_string(raw_uri).ok()?;
    let uri = env
        .call_static_method(
            "android/net/Uri",
            "parse",
            "(Ljava/lang/String;)Landroid/net/Uri;",
            &[JValue::Object(&uri_jstr)],
        )
        .ok()?
        .l()
        .ok()?;
    if uri.is_null() {
        return None;
    }

    let resolver = env
        .call_method(
            context,
            "getContentResolver",
            "()Landroid/content/ContentResolver;",
            &[],
        )
        .ok()?
        .l()
        .ok()?;
    if resolver.is_null() {
        return None;
    }

    let display_name = query_display_name(env, &resolver, &uri);
    clear_exception(env);

    let mime_type = env
        .call_method(
            &resolver,
            "getType",
            "(Landroid/net/Uri;)Ljava/lang/String;",
            &[JValue::Object(&uri)],
        )
        .ok()
        .and_then(|v| v.l().ok())
        .and_then(|obj| jstring_to_option(env, obj));
    clear_exception(env);

    let needs_extension = display_name
        .as_deref()
        .and_then(|name| Path::new(name).extension())
        .is_none();

    let extension = if needs_extension {
        mime_type
            .as_deref()
            .and_then(|mime| extension_from_mime_type(env, mime))
    } else {
        None
    };
    clear_exception(env);

    Some(ContentUriMetadata {
        display_name,
        mime_type,
        extension,
    })
}

fn query_display_name(
    env: &mut JNIEnv<'_>,
    resolver: &JObject<'_>,
    uri: &JObject<'_>,
) -> Option<String> {
    let col_name = env.new_string("_display_name").ok()?;
    let projection = env
        .new_object_array(1, "java/lang/String", &col_name)
        .ok()?;
    let projection_obj: JObject<'_> = projection.into();
    let null_obj = JObject::null();

    let cursor = env
        .call_method(
            resolver,
            "query",
            "(Landroid/net/Uri;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;",
            &[
                JValue::Object(uri),
                JValue::Object(&projection_obj),
                JValue::Object(&null_obj),
                JValue::Object(&null_obj),
                JValue::Object(&null_obj),
            ],
        )
        .ok()?
        .l()
        .ok()?;

    if cursor.is_null() {
        return None;
    }

    let mut result = None;
    let moved = env
        .call_method(&cursor, "moveToFirst", "()Z", &[])
        .ok()
        .and_then(|v| v.z().ok())
        .unwrap_or(false);

    if moved {
        let idx = env
            .call_method(
                &cursor,
                "getColumnIndex",
                "(Ljava/lang/String;)I",
                &[JValue::Object(&col_name)],
            )
            .ok()
            .and_then(|v| v.i().ok())
            .unwrap_or(-1);

        if idx >= 0 {
            result = env
                .call_method(
                    &cursor,
                    "getString",
                    "(I)Ljava/lang/String;",
                    &[JValue::Int(idx)],
                )
                .ok()
                .and_then(|v| v.l().ok())
                .and_then(|obj| jstring_to_option(env, obj));
        }
    }

    clear_exception(env);
    let _ = env.call_method(&cursor, "close", "()V", &[]);
    clear_exception(env);

    result
}

fn extension_from_mime_type(env: &mut JNIEnv<'_>, mime: &str) -> Option<String> {
    let singleton = env
        .call_static_method(
            "android/webkit/MimeTypeMap",
            "getSingleton",
            "()Landroid/webkit/MimeTypeMap;",
            &[],
        )
        .ok()?
        .l()
        .ok()?;
    if singleton.is_null() {
        return None;
    }

    let mime_jstr = env.new_string(mime).ok()?;
    let ext_obj = env
        .call_method(
            &singleton,
            "getExtensionFromMimeType",
            "(Ljava/lang/String;)Ljava/lang/String;",
            &[JValue::Object(&mime_jstr)],
        )
        .ok()?
        .l()
        .ok()?;

    jstring_to_option(env, ext_obj)
}
