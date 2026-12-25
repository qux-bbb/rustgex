#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod doc;
mod raster;
mod theme;

use app::{
    CopySnippet, OpenCheatsheet, OpenDocument, OpenLibrary, OpenLink, RustgexApp, SaveDocument,
};
use doc::Document;
use gpui_kit::*;
use rustgex_core::Language;

fn main() {
    let initial = Document::initial();
    let window_title = match initial.language.unwrap_or_default() {
        Language::English => "Debuggex — Visual Regex Tester",
        Language::Chinese => "Debuggex — 可视化正则测试器",
    };
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            cx.bind_keys([
                KeyBinding::new("f1", OpenCheatsheet, None),
                KeyBinding::new("ctrl-alt-h", OpenCheatsheet, None),
                KeyBinding::new("ctrl-l", OpenLibrary, None),
                KeyBinding::new("ctrl-s", SaveDocument, None),
                KeyBinding::new("ctrl-o", OpenDocument, None),
                KeyBinding::new("ctrl-shift-o", OpenLink, None),
                KeyBinding::new("ctrl-shift-c", CopySnippet, None),
            ]);
            gpui_kit::component::Theme::change(gpui_kit::component::ThemeMode::Light, None, cx);
            gpui_kit::component::Theme::update(cx, |theme| {
                theme.colors.selection = gpui_kit::rgb(theme::SELECTION).into();
            });
            let bounds = Bounds::centered(None, size(px(1400.), px(930.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some(window_title.into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            let doc = initial.clone();
            gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| RustgexApp::new(window, cx, doc.clone()))
            })
            .detach_and_log_err(cx);
        });
}
