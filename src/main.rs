use ember::ast::print_stmts;
use ember::compiler::compile;
use ember::parser::parse;
use ember::vm::Vm;
use ember::{needs_more, repl_line};
use std::io::{BufRead, IsTerminal, Read, Write};
use std::process::ExitCode;

// One VM for the whole session, so what one line defines the next can use.
fn repl() -> ExitCode {
    println!("ember: type an expression or a statement; an empty line cancels an unfinished one");
    let mut vm = Vm::new();
    vm.echo = true;
    let mut pending = String::new();
    let stdin = std::io::stdin();
    let mut lines = stdin.lock().lines();
    loop {
        print!("{}", if pending.is_empty() { "> " } else { ". " });
        std::io::stdout().flush().ok();
        let Some(Ok(line)) = lines.next() else {
            println!();
            return ExitCode::SUCCESS;
        };
        if !pending.is_empty() && line.trim().is_empty() {
            pending.clear();
            continue;
        }
        pending.push_str(&line);
        pending.push('\n');
        if needs_more(&pending) {
            continue;
        }
        match repl_line(&mut vm, &pending) {
            Ok(Some(shown)) => println!("{shown}"),
            Ok(None) => {}
            Err(e) => eprintln!("{e}"),
        }
        vm.output.clear();
        pending.clear();
    }
}

fn main() -> ExitCode {
    ember::on_a_deep_stack(run)
}

fn run() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // A program piped in (ember < game.em) runs as a script: no banner, prompts or echo.
    let piped = args.is_empty() && !std::io::stdin().is_terminal();
    let path = match args.iter().find(|a| !a.starts_with("--")) {
        Some(path) => path.as_str(),
        None if piped => "<stdin>",
        None if args.is_empty() => return repl(),
        None => {
            eprintln!("usage: ember [FILE.em [--parse | --dis]], or a program on standard input");
            return ExitCode::FAILURE;
        }
    };
    let mut src = String::new();
    let read = if piped {
        std::io::stdin().read_to_string(&mut src).map(|_| ())
    } else {
        std::fs::read_to_string(path).map(|s| src = s)
    };
    if let Err(e) = read {
        eprintln!("ember: cannot read {path}: {e}");
        return ExitCode::FAILURE;
    }
    let fail = |e: &dyn std::fmt::Display| {
        eprintln!("{path}: {e}");
        ExitCode::FAILURE
    };
    let program = match parse(&src) {
        Ok(p) => p,
        Err(e) => return fail(&e),
    };
    if args.iter().any(|a| a == "--parse") {
        println!("{}", print_stmts(&program, 0));
        return ExitCode::SUCCESS;
    }
    let script = match compile(&program) {
        Ok(c) => c,
        Err(e) => return fail(&e),
    };
    if args.iter().any(|a| a == "--dis") {
        print!("{}", script.chunk.disassemble());
        return ExitCode::SUCCESS;
    }
    let mut vm = Vm::new();
    vm.echo = true;
    match vm.run(script) {
        Ok(_) => ExitCode::SUCCESS,
        Err(e) => fail(&e),
    }
}
