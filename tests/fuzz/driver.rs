//! Compare the two public compiler entry points without running the input.
#![forbid(unsafe_code)]

use std::io::{self, Read};
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut source = String::new();
    io::stdin().read_to_string(&mut source).unwrap();
    match (gownc::check(&source), gownc::emit_llvm(&source)) {
        (Ok(()), Ok(ir)) => {
            assert!(ir.contains("define i32 @main()"));
            ExitCode::SUCCESS
        }
        (Err(first), Err(second)) => {
            assert_eq!(first, second);
            assert!(first.span.line > 0 && first.span.column > 0);
            assert!(!first.message.is_empty());
            ExitCode::from(2)
        }
        (a, b) => panic!("inconsistent compiler results: {a:?}, {:?}", b.err()),
    }
}
