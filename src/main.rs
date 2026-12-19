#![windows_subsystem = "windows"]

mod apidog;
mod app;
mod backup;
mod bruno;
mod certs;
mod curl;
mod highlight;
mod htmlview;
mod http;
mod insomnia;
mod jsontree;
mod media;
mod model;
mod oauth;
mod postman;
mod settings;
mod storage;
mod suggest;
mod theme;
mod updater;
mod varpaint;
mod vars;
mod view;

use app::Oxide;
use iced::{window, Size};

/// The icon is compiled into the binary, so it works wherever the app is run from.
fn window_icon() -> Option<window::Icon> {
    let bytes = include_bytes!("../assets/oxide.ico");
    let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Ico)
        .map_err(|e| eprintln!("could not decode assets/oxide.ico: {e}"))
        .ok()?
        .to_rgba8();
    let (width, height) = image.dimensions();
    window::icon::from_rgba(image.into_raw(), width, height)
        .map_err(|e| eprintln!("could not create window icon: {e}"))
        .ok()
}

fn main() -> iced::Result {
    iced::application(Oxide::new, Oxide::update, Oxide::view)
        .font(include_bytes!("../assets/icons.ttf").as_slice())
        .font(include_bytes!("../assets/inter-regular.ttf").as_slice())
        .font(include_bytes!("../assets/inter-semibold.ttf").as_slice())
        .font(include_bytes!("../assets/inter-bold.ttf").as_slice())
        .font(include_bytes!("../assets/inter-italic.ttf").as_slice())
        .default_font(iced::Font::with_name("Inter"))
        .title(Oxide::title)
        .theme(Oxide::theme)
        .subscription(Oxide::subscription)
        .window(window::Settings {
            size: Size::new(1280.0, 800.0),
            min_size: Some(Size::new(900.0, 600.0)),
            position: window::Position::Centered,
            icon: window_icon(),
            ..window::Settings::default()
        })
        .run()
}
