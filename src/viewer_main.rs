#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Display Viewer — desktop viewer client for HKM DISPLAY CONSOLE.
//!
//! Discovers HKM DISPLAY CONSOLE hosts on the LAN (UDP 29453, TCP 29452),
//! authenticates with an optional 8-character access code, and renders the
//! streamed desktop frames in real time.

mod audio;
mod backend;
mod protocol;
mod theme;
mod viewer;
mod widgets;

use eframe::egui;
use std::path::PathBuf;
use viewer::ViewerApp;

struct Options {
    screenshot: Option<PathBuf>,
    connect: Option<String>,
    password: Option<String>,
}

fn parse_options() -> Options {
    let mut screenshot = None;
    let mut connect = None;
    let mut password = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == "--screenshot" {
            if let Some(p) = args.next() {
                screenshot = Some(PathBuf::from(p));
            }
        } else if let Some(rest) = a.strip_prefix("--screenshot=") {
            if !rest.is_empty() {
                screenshot = Some(PathBuf::from(rest));
            }
        } else if a == "--connect" {
            connect = args.next();
        } else if let Some(rest) = a.strip_prefix("--connect=") {
            connect = Some(rest.to_string());
        } else if a == "--password" {
            password = args.next();
        } else if let Some(rest) = a.strip_prefix("--password=") {
            password = Some(rest.to_string());
        }
    }
    Options {
        screenshot,
        connect,
        password,
    }
}

fn main() -> eframe::Result<()> {
    let opts = parse_options();
    let shot_mode = opts.screenshot.is_some();

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([980.0, 640.0])
        .with_min_inner_size([440.0, 340.0])
        .with_title("HKM Display Viewer — HKM DISPLAY CONSOLE")
        .with_app_id("hkm-display-viewer")
        .with_icon(std::sync::Arc::new(theme::hkm_window_icon()));

    if shot_mode {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    let shot_path = opts.screenshot.clone();
    let connect = opts.connect.clone();
    let password = opts.password.clone();
    eframe::run_native(
        "HKM Display Viewer",
        options,
        Box::new(move |cc| {
            Ok(Box::new(ViewerApp::new(
                cc,
                shot_path,
                connect,
                password,
            )))
        }),
    )
}
