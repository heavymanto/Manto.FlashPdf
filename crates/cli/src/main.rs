// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! MantoConvertPdf command line interface (task T14, interface I-12): the
//! whole surface lives in the library - the single-document form
//! (`MantoConvertPdf-CLI in.docx out.pdf`, unchanged since T12) and the
//! batch form (one polymorphic positional plus flags). This binary is one
//! line over [`cli::run`], which owns the exit codes: 0 success,
//! 1 conversion failure, 2 usage.

use std::process::ExitCode;

fn main() -> ExitCode {
    cli::run(std::env::args_os())
}
