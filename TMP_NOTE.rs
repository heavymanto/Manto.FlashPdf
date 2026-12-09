// Temporary debug probe (removed before the final commit): compose
// the real L2-047 and print the exit geometry.
use std::path::Path;

fn main() {
    let path = Path::new(
        r"D:\SVILUPPO\MantoConvertPdf\SAMPLES\DOCX-G3-CORPUS\docx\
L2-047-scientifico-supplementary-table-3.docx",
    );
    // engine internals are pub(crate); go through the public convert
    // and inspect... instead: run the public API and dump via the
    // composed document? Simplest: call engine::convert and then
    // re-open? We need the TableFlow. Use the test-support approach:
    // the engine exposes nothing; so we replicate the helper here by
    // linking the crates directly.
    println!("see the test instead");
}
