//! O ajudante que lê a temperatura do processador. O porquê está em `src/system/heat.rs`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    std::process::exit(infinity::system::heat::helper());
}
