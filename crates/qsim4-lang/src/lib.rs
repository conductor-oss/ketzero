//! qsim4 language: lexer, expression evaluator, parser, interpreter (S3).
#![allow(unused)]

pub mod expr;
pub mod interp;
pub mod lexer;
pub mod model;
pub mod parser;

pub use expr::evaluate;
pub use interp::{run, step};
pub use lexer::{tokenize, TokKind, Token};
pub use model::{new_machine, Instruction, Machine, Program, RunResult};
pub use parser::{parse, parse_line};
