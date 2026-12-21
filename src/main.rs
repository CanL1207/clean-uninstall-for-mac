#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
compile_error!("clean uninstall for mac requires Apple silicon (aarch64-apple-darwin).");
mod catalog;
mod controller;
mod mac;
mod operation;
mod receipts;
mod scan;
mod shell;
#[cfg(test)]
mod tests;

fn main() {
    shell::run();
}
