use bevy::log::error;
use web_sys::wasm_bindgen::JsValue;

const STYLE: &str = "position:fixed;inset:0;z-index:1;overflow:auto;box-sizing:border-box;\
    padding:max(24px,calc(50vh - 220px)) max(24px,calc(50vw - 300px)) 24px;\
    background:#0d121f;color:#e8ecf4;font:16px/1.5 system-ui,sans-serif";

pub(super) fn show(title: &str, details: &str) {
    if let Err(error) = add_to_page(title, details) {
        error!("Could not show the message on the page: {error:?}");
    }
}

fn add_to_page(title: &str, details: &str) -> Result<(), JsValue> {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return Ok(());
    };
    let Some(body) = document.body() else {
        return Ok(());
    };

    let message = document.create_element("section")?;
    message.set_attribute("role", "alert")?;
    message.set_attribute("style", STYLE)?;
    message.set_inner_html(include_str!("web.html"));

    let heading = document.create_element("h1")?;
    heading.set_text_content(Some(title));
    message.prepend_with_node_1(&heading)?;

    // As text, because a GPU's name comes from outside this program.
    let footer = document.create_element("p")?;
    footer.set_attribute("style", "color:#9aa5bd")?;
    footer.set_text_content(Some(details));
    message.append_child(&footer)?;

    body.append_child(&message)?;
    Ok(())
}
