// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! MRP command line interface (task T12): one command - convert a
//! `.docx` to a PDF. The whole pipeline lives in the library; this
//! binary only parses the arguments, writes the file and speaks the
//! exit codes: 0 success, 1 conversion failure, 2 usage.

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().collect();
    if arguments.len() != 3 {
        eprintln!("usage: mrp <input.docx> <output.pdf>");
        return ExitCode::from(2);
    }
    match run(&arguments[1], &arguments[2]) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("mrp: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Converts `input` and writes the PDF to `output`.
fn run(input: &str, output: &str) -> Result<(), String> {
    let bytes = cli::convert(Path::new(input)).map_err(|err| err.to_string())?;
    std::fs::write(output, bytes).map_err(|err| format!("{output}: {err}"))
}
