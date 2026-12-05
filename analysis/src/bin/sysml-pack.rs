//! The language package's pack tool, compiled in this crate's dependency
//! graph so the pack it builds loads in the analysis command.
fn main() -> std::process::ExitCode {
    intersect_sysml_pack::main()
}
