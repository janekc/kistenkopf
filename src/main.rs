use macroquad::prelude::*;

fn window_conf() -> Conf {
    Conf {
        window_title: "Boxhead 2Play".to_owned(),
        window_width: 960,
        window_height: 720,
        window_resizable: true,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    boxhead::app::run().await;
}
