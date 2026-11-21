// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3,
// as published by the Free Software Foundation.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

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
