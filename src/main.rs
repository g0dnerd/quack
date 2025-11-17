use clap::Parser as ClapParser;
use miette::{Context, IntoDiagnostic};
use quack::{error::QuackError, lexer::Lexer, parser::Parser};
use std::fs;

#[derive(ClapParser, Debug)]
#[command(name = "quack")]
#[command(about = "Quack - A diagrams-as-code language", long_about = None)]
struct Args {
    /// Input file to parse
    #[arg(short, long, value_name = "FILE")]
    input: String,

    /// Display the AST after successful parsing
    #[arg(short, long)]
    debug: bool,
}

fn main() -> miette::Result<()> {
    // Install miette's graphical handler for better error display
    miette::set_hook(Box::new(|_| {
        Box::new(
            miette::MietteHandlerOpts::new()
                .terminal_links(true)
                .unicode(true)
                .context_lines(3)
                .build(),
        )
    }))
    .expect("Failed to install miette handler");

    let args = Args::parse();

    // Read input file
    let source = fs::read_to_string(&args.input)
        .into_diagnostic()
        .wrap_err_with(|| format!("Failed to read file '{}'", args.input))?;

    // Lex
    let mut lexer = Lexer::new(args.input.clone(), source.clone());
    let tokens = lexer.tokenize().map_err(QuackError::Lexer)?;

    // Parse
    let mut parser = Parser::new(args.input.clone(), source, tokens);
    let ast = parser.parse().map_err(|e| QuackError::Parser(*e))?;

    // Success
    println!("✓ Successfully parsed {}!", args.input);

    if args.debug {
        println!("\nAST:");
        println!("{:#?}", ast);
    }

    Ok(())
}
