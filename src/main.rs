// Release builds are a GUI application without a console; debug keeps it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if let Err(error) = spider::run() {
        eprintln!("Spider could not start: {error}");
        std::process::exit(1);
    }
}
