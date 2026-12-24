//! Desktop et iOS. Android passe par `entry_point!` dans `lib.rs`.

fn main() {
    nativeui_mobile::launch(carnet::app)
}
