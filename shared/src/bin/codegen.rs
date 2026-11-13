//! Generates the Swift and Kotlin versions of the types that cross the FFI
//! boundary (events, effects, the view model).

use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, ValueEnum};
use crux_core::type_generation::facet::{Config, TypeRegistry};

use shared::Observing;

#[derive(Copy, Clone, PartialEq, Eq, ValueEnum)]
enum Language {
    Swift,
    Kotlin,
}

#[derive(Parser)]
struct Args {
    #[arg(short, long, value_enum)]
    language: Language,
    #[arg(short, long)]
    output_dir: PathBuf,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let app = TypeRegistry::new().register_app::<Observing>()?.build()?;
    match args.language {
        Language::Swift => app.swift(&Config::builder("SharedTypes", &args.output_dir).build())?,
        Language::Kotlin => {
            app.kotlin(&Config::builder("ing.observ.app.types", &args.output_dir).build())?;
        }
    }
    Ok(())
}
