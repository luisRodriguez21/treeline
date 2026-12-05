// Evita una consola extra en Windows en modo release (no afecta macOS).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    treeline_lib::run()
}
