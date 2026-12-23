//! One file per page. A page is a plugin that spawns its own camera and scene.

mod scene;
mod triangle;

use bevy::prelude::*;

/// The name that opens a page, and its plugin.
type Page = (&'static str, fn(&mut App));

/// To register a page, add its line here.
const PAGES: &[Page] = &[
    // Opens when no name is given.
    ("triangle", triangle::plugin),
    ("scene", scene::plugin),
];

/// Adds the page called `name`. An unknown name opens the first page and logs the names that exist.
pub(crate) fn add_page(app: &mut App, name: Option<&str>) {
    let (first, _) = PAGES[0];
    let name = name.unwrap_or(first);
    let page = PAGES.iter().find(|(page, _)| *page == name);
    if page.is_none() {
        let names: Vec<_> = PAGES.iter().map(|(page, _)| *page).collect();
        warn!("No page is called {name:?}. Pages: {}", names.join(", "));
    }
    let (_, plugin) = page.unwrap_or(&PAGES[0]);
    app.add_plugins(*plugin);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_unique() {
        for (index, (name, _)) in PAGES.iter().enumerate() {
            assert!(PAGES[..index].iter().all(|(other, _)| other != name));
        }
    }

    #[test]
    fn triangle_opens_by_default_and_for_an_unknown_name() {
        assert_eq!(PAGES[0].0, "triangle");
        for name in [None, Some("triangle"), Some("no such page")] {
            let mut app = App::new();
            add_page(&mut app, name);
            assert!(
                app.world().contains_resource::<triangle::Pointer>(),
                "{name:?}"
            );
        }
    }
}
