//! Platform file bridge: open dialogs, drag-and-drop reads, and saving exports.
//! Native uses `rfd` and the filesystem; the web build reads browser `File`s and
//! downloads exports through a temporary object URL.

use egui::DroppedFileHandle;

#[cfg(target_arch = "wasm32")]
use std::cell::RefCell;

#[cfg(target_arch = "wasm32")]
thread_local! {
    static INCOMING: RefCell<Vec<(String, Vec<u8>)>> = const { RefCell::new(Vec::new()) };
}

/// Files that finished loading asynchronously (web drag-and-drop / picker).
pub fn take_async_files() -> Vec<(String, Vec<u8>)> {
    #[cfg(target_arch = "wasm32")]
    {
        INCOMING.with(|q| std::mem::take(&mut *q.borrow_mut()))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        Vec::new()
    }
}

/// Start reading dropped files. Native reads them synchronously into `sync_out`;
/// web reads them asynchronously and makes them available through
/// [`take_async_files`] on a later frame.
pub fn read_dropped(
    files: Vec<DroppedFileHandle>,
    ctx: &egui::Context,
    sync_out: &mut Vec<(String, Vec<u8>)>,
) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = ctx;
        for file in files {
            let name = file
                .path()
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "dropped".into());
            match file.bytes() {
                Ok(bytes) => sync_out.push((name, bytes)),
                Err(e) => eprintln!("scadcraft: could not read dropped file {name}: {e}"),
            }
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = sync_out;
        for file in files {
            let name = file
                .path()
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "dropped".into());
            let ctx = ctx.clone();
            wasm_bindgen_futures::spawn_local(async move {
                if let Ok(bytes) = file.bytes_async().await {
                    INCOMING.with(|q| q.borrow_mut().push((name, bytes)));
                    ctx.request_repaint();
                }
            });
        }
    }
}

/// Ask the user for `.scad` (and importable) files. Native returns them directly;
/// web opens the browser picker and delivers the selection through
/// [`take_async_files`].
pub fn pick_files(ctx: &egui::Context) -> Vec<(String, Vec<u8>)> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = ctx;
        let Some(paths) = rfd::FileDialog::new()
            .add_filter(
                "OpenSCAD and supported assets",
                &["scad", "stl", "svg", "dxf", "json", "txt"],
            )
            .pick_files()
        else {
            return Vec::new();
        };
        paths
            .into_iter()
            .filter_map(|p| {
                std::fs::read(&p).ok().map(|bytes| {
                    (
                        p.file_name()
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_else(|| "file".into()),
                        bytes,
                    )
                })
            })
            .collect()
    }
    #[cfg(target_arch = "wasm32")]
    {
        web_pick_files(ctx);
        Vec::new()
    }
}

#[cfg(target_arch = "wasm32")]
fn web_pick_files(ctx: &egui::Context) {
    use wasm_bindgen::JsCast;
    use wasm_bindgen::closure::Closure;

    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let Ok(element) = document.create_element("input") else {
        return;
    };
    let Ok(input) = element.dyn_into::<web_sys::HtmlInputElement>() else {
        return;
    };
    input.set_type("file");
    input.set_multiple(true);
    input.set_accept(".scad,.stl,.svg,.dxf,.json,.txt");

    let input_for_cb = input.clone();
    let ctx = ctx.clone();
    let on_change = Closure::<dyn FnMut()>::new(move || {
        let Some(files) = input_for_cb.files() else {
            return;
        };
        for i in 0..files.length() {
            let Some(file) = files.get(i) else { continue };
            let name = file.name();
            let ctx = ctx.clone();
            wasm_bindgen_futures::spawn_local(async move {
                if let Ok(buffer) = wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await
                {
                    let bytes = js_sys::Uint8Array::new(&buffer).to_vec();
                    INCOMING.with(|q| q.borrow_mut().push((name, bytes)));
                    ctx.request_repaint();
                }
            });
        }
    });
    input.set_onchange(Some(on_change.as_ref().unchecked_ref()));
    on_change.forget();
    input.click();
}

/// Write an export and return a human-readable destination for the toast.
pub fn save_export(
    default_name: &str,
    filter_name: &str,
    ext: &str,
    mime: &str,
    bytes: &[u8],
) -> Result<String, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = mime;
        let Some(path) = rfd::FileDialog::new()
            .add_filter(filter_name, &[ext])
            .set_file_name(default_name)
            .save_file()
        else {
            return Err(String::new()); // cancelled
        };
        std::fs::write(&path, bytes)
            .map_err(|e| format!("could not write {}: {e}", path.display()))?;
        Ok(path.display().to_string())
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (filter_name, ext);
        web_download(default_name, mime, bytes)?;
        Ok(format!("Downloads/{default_name}"))
    }
}

#[cfg(target_arch = "wasm32")]
fn web_download(name: &str, mime: &str, bytes: &[u8]) -> Result<(), String> {
    use wasm_bindgen::JsCast;
    let window = web_sys::window().ok_or("no window")?;
    let document = window.document().ok_or("no document")?;
    let array = js_sys::Uint8Array::from(bytes);
    let parts = js_sys::Array::new();
    parts.push(&array);
    let opts = web_sys::BlobPropertyBag::new();
    opts.set_type(mime);
    let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &opts)
        .map_err(|e| format!("{e:?}"))?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(|e| format!("{e:?}"))?;
    let anchor = document
        .create_element("a")
        .map_err(|e| format!("{e:?}"))?
        .dyn_into::<web_sys::HtmlAnchorElement>()
        .map_err(|_| "anchor")?;
    anchor.set_href(&url);
    anchor.set_download(name);
    anchor.click();
    let _ = web_sys::Url::revoke_object_url(&url);
    Ok(())
}
