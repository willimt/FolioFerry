#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod association;
mod dictionary;
mod find_input;
mod instance;
mod pdf;
mod preferences;
mod reader;
mod session;
mod settings_ui;
mod ui;
mod update;

use gpui::{
    App, AppContext, Application, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size,
};
use std::path::PathBuf;
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
use windows::core::{HSTRING, w};

fn show_error(message: String) {
    eprintln!("{message}");
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(message),
            w!("PaperRipple"),
            MB_OK | MB_ICONERROR,
        );
    }
}

fn main() {
    let paths: Vec<_> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let requests = match instance::connect(&paths, update::launch_active) {
        Ok(Some(requests)) => requests,
        Ok(None) => return,
        Err(error) => {
            show_error(format!("无法连接到阅读窗口：{error}"));
            return;
        }
    };
    Application::new().run(move |cx: &mut App| {
        settings_ui::updates::init(cx);
        cx.on_window_closed(|cx| {
            if !cx
                .windows()
                .iter()
                .any(|w| w.downcast::<ui::Workspace>().is_some())
            {
                cx.quit();
            }
        })
        .detach();
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(1080.), px(760.)),
                cx,
            ))),
            window_min_size: Some(size(px(550.), px(400.))),
            titlebar: Some(TitlebarOptions {
                title: Some("PaperRipple".into()),
                appears_transparent: true,
                ..Default::default()
            }),
            ..Default::default()
        };
        match cx.open_window(options, move |window, cx| {
            cx.new(|cx| ui::Workspace::new(paths, window, cx))
        }) {
            Ok(window) => {
                cx.activate(true);
                cx.spawn(async move |cx| {
                    while let Ok(paths) = requests.recv().await {
                        if window
                            .update(cx, |workspace, window, cx| {
                                if !paths.is_empty() {
                                    workspace.open_paths(paths, window, cx);
                                }
                                window.activate_window();
                            })
                            .is_err()
                        {
                            break;
                        }
                    }
                })
                .detach();
            }
            Err(err) => {
                show_error(format!("无法创建 PaperRipple 窗口：{err}"));
                cx.quit();
            }
        }
    });
}
