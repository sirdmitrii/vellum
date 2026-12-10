#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod command_palette;
mod diff_view;
mod global_search;
mod io;
mod line_filter;
mod session;
mod sidebar;
mod syntax;
mod text_tools;
mod updater;
mod win_integration;

use std::path::PathBuf;

use gpui::{AppContext as _, Bounds, WindowBounds, WindowOptions, px, size};
use gpui_component::{Root, TitleBar};
use gpui_kit_assets::AllAssets;

use crate::app::{VellumApp, register_keybindings};

fn main() {
    updater::cleanup_old_binary();
    let cli_files: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();

    let app = gpui_platform::application().with_assets(AllAssets);
    app.run(move |cx| {
        gpui_component::init(cx);
        register_keybindings(cx);

        let bounds = Bounds::centered(None, size(px(1100.), px(720.)), cx);
        let mut options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(480.), px(320.))),
            ..TitleBar::window_options()
        };
        if let Some(titlebar) = options.titlebar.as_mut() {
            titlebar.title = Some("Vellum".into());
        }

        cx.spawn(async move |cx| {
            if let Err(err) = cx
                .open_window(options, |window, cx| {
                    let view = cx.new(|cx| VellumApp::new(cli_files, window, cx));
                    cx.new(|cx| Root::new(view, window, cx))
                })
                .await
            {
                eprintln!("Failed to open window: {err:?}");
            }
        })
        .detach();
        cx.activate(true);
    });
}
