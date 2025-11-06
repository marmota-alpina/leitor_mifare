//! Aplicação de linha de comando para leitura contínua de cartões RFID MIFARE.

use clap::Parser;
use leitor_mifare::{CardUid, ReaderError, RfidReader};
use std::io::{self, Write};

/// Leitor de cartões RFID MIFARE
#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Modo verbose - exibe mensagens detalhadas
    #[arg(short, long)]
    verbose: bool,

    /// Formato de saída do UID
    #[arg(short, long, value_enum, default_value_t = OutputFormat::Raw)]
    format: OutputFormat,
}

/// Formato de saída do UID
#[derive(Debug, Clone, Copy, clap::ValueEnum)]
enum OutputFormat {
    /// Formato hexadecimal (ex: 31:85:BB:3F)
    Raw,
    /// Formato inteiro decimal (ex: 832346943)
    Integer,
}

/// Configuração da aplicação baseada nos argumentos CLI
struct AppConfig {
    verbose: bool,
    format: OutputFormat,
}

impl From<Args> for AppConfig {
    fn from(args: Args) -> Self {
        Self {
            verbose: args.verbose,
            format: args.format,
        }
    }
}

/// Rastreador de último UID detectado para evitar impressões duplicadas.
struct UidTracker {
    last_uid: Option<CardUid>,
}

impl UidTracker {
    fn new() -> Self {
        Self { last_uid: None }
    }

    /// Verifica se o UID é novo (diferente do último).
    fn is_new_uid(&self, uid: &CardUid) -> bool {
        self.last_uid.as_ref() != Some(uid)
    }

    /// Atualiza o último UID detectado.
    fn update(&mut self, uid: CardUid) {
        self.last_uid = Some(uid);
    }

    /// Limpa o último UID (quando cartão é removido).
    fn clear(&mut self) {
        self.last_uid = None;
    }
}

/// Formata o UID de acordo com o formato especificado
fn format_uid(uid: &CardUid, format: OutputFormat) -> String {
    match format {
        OutputFormat::Raw => uid.format_hex(),
        OutputFormat::Integer => uid.to_decimal().to_string(),
    }
}

/// Imprime informações de inicialização (modo verbose)
fn print_startup_info(reader: &RfidReader) {
    println!("=== Leitor RFID Continuo ===\n");
    println!("Usando leitor: {}\n", reader.reader_name());
    println!("Aguardando cartoes... (Ctrl+C para sair)\n");
}

/// Imprime o UID detectado
fn print_uid(uid: &CardUid, config: &AppConfig) {
    let formatted_uid = format_uid(uid, config.format);

    if config.verbose {
        println!("-----------------------------");
        println!("UID detectado: {formatted_uid}");
        println!("-----------------------------\n");
    } else {
        println!("{formatted_uid}");
    }
}

/// Imprime mensagem de remoção de cartão (modo verbose)
fn print_card_removed(config: &AppConfig) {
    if config.verbose {
        println!("Cartao removido. Aguardando proximo...\n");
    }
}

/// Lida com a detecção e leitura de um novo cartão.
fn handle_card_detection(
    reader: &RfidReader,
    tracker: &mut UidTracker,
    config: &AppConfig,
) -> Result<(), ReaderError> {
    if let Some(uid) = reader.wait_for_card()? {
        if tracker.is_new_uid(&uid) {
            print_uid(&uid, config);
            tracker.update(uid);
        }

        reader.wait_for_card_removal()?;
        print_card_removed(config);
        tracker.clear();
    }

    Ok(())
}

/// Loop principal de leitura de cartões.
fn run_reader_loop(reader: &RfidReader, config: &AppConfig) -> Result<(), ReaderError> {
    let mut tracker = UidTracker::new();

    loop {
        if let Err(e) = handle_card_detection(reader, &mut tracker, config) {
            if config.verbose {
                eprintln!("Erro ao processar cartao: {e}");
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
}

/// Ponto de entrada principal da aplicação.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Parse dos argumentos de linha de comando
    let args = Args::parse();
    let config = AppConfig::from(args);

    // Garante que o stdout seja liberado imediatamente para melhor UX
    io::stdout().flush()?;

    // Inicializa o leitor
    let reader = RfidReader::new()?;

    // Imprime informações de inicialização se verbose
    if config.verbose {
        print_startup_info(&reader);
    }

    // Executa o loop principal
    run_reader_loop(&reader, &config)?;

    Ok(())
}
