//! Perspective spectrum display for cliamp, inspired by the LCD of a
//! late 1980s hi-fi amplifier.

mod display;

use cliamp_plugin::{Frame, Reply, Value, json, plugin};

fn handle(method: &str, _: &Value) -> Reply {
    Ok(if method == "command.ping" {
        json!("pong")
    } else {
        Value::Null
    })
}

fn draw(f: &Frame) -> Vec<u8> {
    display::render(&f.bands, f.rows, f.cols, f.number).into_bytes()
}

plugin!(handle, draw);
