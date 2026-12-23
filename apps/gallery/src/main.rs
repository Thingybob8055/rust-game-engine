//! The desktop and web shell.

fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    gallery::main();
    #[cfg(target_arch = "wasm32")]
    gallery::run(page_from_url());
}

/// The page name in `?page=name`.
#[cfg(target_arch = "wasm32")]
fn page_from_url() -> Option<String> {
    let query = web_sys::window()?.location().search().ok()?;
    web_sys::UrlSearchParams::new_with_str(&query)
        .ok()?
        .get("page")
}
