// Release builds are a GUI application without a console; debug keeps it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use anyhow::Context;

fn main() -> anyhow::Result<()> {
    spider::run().context("Spider could not start")
}
