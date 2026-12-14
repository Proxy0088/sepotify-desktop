use js_sys::Promise;
use serde::de::DeserializeOwned;
use serde::Serialize;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], js_name = invoke)]
    fn tauri_invoke(cmd: &str, args: JsValue) -> Promise;
}

pub async fn invoke<A: Serialize, R: DeserializeOwned>(cmd: &str, args: &A) -> Result<R, String> {
    let js_args = serde_json::to_string(args)
        .and_then(|s| Ok(js_sys::JSON::parse(&s).map_err(|e| format!("{e:?}"))))
        .map_err(|e| e.to_string())?
        .map_err(|e| e)?;

    let promise = tauri_invoke(cmd, js_args);
    let val = JsFuture::from(promise)
        .await
        .map_err(|e| format!("{e:?}"))?;

    let json_str = js_sys::JSON::stringify(&val)
        .map_err(|e| format!("{e:?}"))?
        .as_string()
        .unwrap_or_else(|| "null".to_string());

    serde_json::from_str::<R>(&json_str).map_err(|e| format!("Decode error for {cmd}: {e}"))
}

pub async fn invoke_void<A: Serialize>(cmd: &str, args: &A) -> Result<(), String> {
    let js_args = serde_json::to_string(args)
        .map_err(|e| e.to_string())?;
    let parsed = js_sys::JSON::parse(&js_args).map_err(|e| format!("{e:?}"))?;
    let promise = tauri_invoke(cmd, parsed);
    JsFuture::from(promise)
        .await
        .map(|_| ())
        .map_err(|e| format!("{e:?}"))
}
